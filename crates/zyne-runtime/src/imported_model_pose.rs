//! Matrix-preserving per-instance pose snapshots for imported glTF models.

use std::collections::HashMap;
use std::fmt;

use zyne_assets::{ImportedAnimation, ImportedAsset};
use zyne_math::Transform3d;
use zyne_scene::SceneEntityId;

use crate::{LocalPoseEvaluationError, evaluate_local_pose};

/// A complete source-node-ordered local pose for one imported model instance.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedModelPose {
    local_transforms: Vec<[[f32; 4]; 4]>,
}

/// Errors produced while building or evaluating an imported model pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportedModelPoseError {
    /// Imported node indices do not match their source-order array positions.
    NodeIndexMismatch {
        array_index: usize,
        node_index: usize,
    },
    /// An animation channel references a node outside the imported asset.
    TargetNodeOutOfRange {
        channel_index: usize,
        node_index: usize,
        node_count: usize,
    },
    /// An animated base matrix is not a finite affine transform.
    InvalidBaseMatrix { node_index: usize },
    /// An animated base matrix contains shear and cannot be represented by glTF TRS channels.
    AnimatedShearUnsupported { node_index: usize },
    /// A base transform is singular and cannot be decomposed into TRS.
    SingularBaseTransform { node_index: usize },
    /// Animation channel evaluation failed.
    Animation(LocalPoseEvaluationError),
    /// The blend weight is outside the inclusive zero-to-one range.
    InvalidBlendWeight,
    /// Source and target poses contain different node counts.
    BlendNodeCountMismatch {
        source_count: usize,
        target_count: usize,
    },
}

impl fmt::Display for ImportedModelPoseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "imported model pose evaluation failed: {self:?}")
    }
}

impl std::error::Error for ImportedModelPoseError {}

impl ImportedModelPose {
    /// Creates the exact imported bind pose without decomposing node matrices.
    ///
    /// The resulting snapshot is independent and can be owned by one scene entity.
    ///
    /// # Errors
    ///
    /// Returns [`ImportedModelPoseError::NodeIndexMismatch`] when imported node
    /// indices do not match their source-order array positions.
    pub fn bind_pose(asset: &ImportedAsset) -> Result<Self, ImportedModelPoseError> {
        let mut local_transforms = Vec::with_capacity(asset.nodes.len());
        for (array_index, node) in asset.nodes.iter().enumerate() {
            if node.index != array_index {
                return Err(ImportedModelPoseError::NodeIndexMismatch {
                    array_index,
                    node_index: node.index,
                });
            }
            local_transforms.push(node.local_transform);
        }
        Ok(Self { local_transforms })
    }

    /// Evaluates one imported animation over this instance's current local pose.
    ///
    /// Unanimated nodes retain their exact matrices, including shear. A node
    /// targeted by TRS animation must have a decomposable, shear-free base matrix.
    /// The input snapshot is not mutated when evaluation fails.
    ///
    /// # Errors
    ///
    /// Returns an error when the pose and asset node counts differ, an animation
    /// target is out of range, an animated base matrix cannot be decomposed, or
    /// channel evaluation fails.
    pub fn evaluate(
        &self,
        asset: &ImportedAsset,
        animation: &ImportedAnimation,
        time_seconds: f32,
    ) -> Result<Self, ImportedModelPoseError> {
        if self.local_transforms.len() != asset.nodes.len() {
            return Err(ImportedModelPoseError::NodeIndexMismatch {
                array_index: self.local_transforms.len(),
                node_index: asset.nodes.len(),
            });
        }

        let mut evaluated = self.local_transforms.clone();
        for (node_index, _) in asset.nodes.iter().enumerate() {
            let channels = animation
                .channels
                .iter()
                .filter(|channel| channel.target_node_index == node_index)
                .collect::<Vec<_>>();
            if channels.is_empty() {
                continue;
            }

            let base = matrix_to_transform(evaluated[node_index], node_index)?;
            let remapped = channels
                .into_iter()
                .map(|channel| {
                    let mut channel = channel.clone();
                    channel.target_node_index = 0;
                    channel
                })
                .collect::<Vec<_>>();
            let pose = evaluate_local_pose(&[base], &remapped, time_seconds)
                .map_err(ImportedModelPoseError::Animation)?;
            evaluated[node_index] = pose[0].to_matrix();
        }

        for channel in &animation.channels {
            if channel.target_node_index >= asset.nodes.len() {
                return Err(ImportedModelPoseError::TargetNodeOutOfRange {
                    channel_index: channel.index,
                    node_index: channel.target_node_index,
                    node_count: asset.nodes.len(),
                });
            }
        }

        Ok(Self {
            local_transforms: evaluated,
        })
    }

    /// Evaluates an imported animation from the asset's exact bind pose.
    ///
    /// Unlike the current-pose evaluation method, this does not inherit transforms
    /// from a previously evaluated clip. Untargeted nodes retain their exact
    /// imported matrices, including shear.
    ///
    /// # Errors
    ///
    /// Returns an error when the bind pose is invalid or animation evaluation
    /// fails.
    pub fn evaluate_from_bind_pose(
        asset: &ImportedAsset,
        animation: &ImportedAnimation,
        time_seconds: f32,
    ) -> Result<Self, ImportedModelPoseError> {
        Self::bind_pose(asset)?.evaluate(asset, animation, time_seconds)
    }

    /// Blends this source pose toward a target pose using local-space TRS interpolation.
    ///
    /// Nodes whose matrices are identical are copied exactly, preserving imported
    /// shear on untouched nodes. Nodes that differ must be decomposable into TRS;
    /// translations and scales use linear interpolation and rotations use shortest-
    /// path quaternion spherical interpolation.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid blend weight, mismatched node counts, or
    /// a changed node matrix that cannot be represented as a shear-free TRS pose.
    pub fn blend_toward(&self, target: &Self, weight: f32) -> Result<Self, ImportedModelPoseError> {
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(ImportedModelPoseError::InvalidBlendWeight);
        }
        if self.local_transforms.len() != target.local_transforms.len() {
            return Err(ImportedModelPoseError::BlendNodeCountMismatch {
                source_count: self.local_transforms.len(),
                target_count: target.local_transforms.len(),
            });
        }
        let mut local_transforms = Vec::with_capacity(self.local_transforms.len());
        for (node_index, (source, destination)) in self
            .local_transforms
            .iter()
            .zip(&target.local_transforms)
            .enumerate()
        {
            if source == destination {
                local_transforms.push(*source);
                continue;
            }
            let source = matrix_to_transform(*source, node_index)?;
            let destination = matrix_to_transform(*destination, node_index)?;
            let source_translation = source.translation();
            let target_translation = destination.translation();
            let source_scale = source.scale();
            let target_scale = destination.scale();
            let translation = std::array::from_fn(|axis| {
                source_translation[axis]
                    + (target_translation[axis] - source_translation[axis]) * weight
            });
            let scale = std::array::from_fn(|axis| {
                source_scale[axis] + (target_scale[axis] - source_scale[axis]) * weight
            });
            let rotation = slerp_quaternion(source.rotation(), destination.rotation(), weight);
            let blended = Transform3d::new(translation, rotation, scale)
                .map_err(|_| ImportedModelPoseError::InvalidBaseMatrix { node_index })?;
            local_transforms.push(blended.to_matrix());
        }
        Ok(Self { local_transforms })
    }

    /// Returns all local matrices in imported source-node order.
    #[must_use]
    pub fn local_transforms(&self) -> &[[[f32; 4]; 4]] {
        &self.local_transforms
    }
}

/// Registry of independent imported-model pose snapshots keyed by scene entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedModelPoseRegistry {
    by_entity: HashMap<SceneEntityId, ImportedModelPose>,
}

/// Errors produced while managing per-entity imported model poses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportedModelPoseRegistryError {
    /// The entity already owns a pose snapshot.
    EntityAlreadyRegistered { entity_id: SceneEntityId },
    /// The entity has no pose snapshot to evaluate.
    EntityNotRegistered { entity_id: SceneEntityId },
    /// Creating or evaluating a pose failed.
    Pose(ImportedModelPoseError),
}

impl fmt::Display for ImportedModelPoseRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "imported model pose registry failed: {self:?}")
    }
}

impl std::error::Error for ImportedModelPoseRegistryError {}

impl ImportedModelPoseRegistry {
    /// Creates an empty per-entity pose registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an entity with an exact copy of the imported bind pose.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity is already registered or the imported
    /// node indices are not in source order.
    pub fn register_bind_pose(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
    ) -> Result<(), ImportedModelPoseRegistryError> {
        if self.by_entity.contains_key(&entity_id) {
            return Err(ImportedModelPoseRegistryError::EntityAlreadyRegistered { entity_id });
        }
        let pose =
            ImportedModelPose::bind_pose(asset).map_err(ImportedModelPoseRegistryError::Pose)?;
        self.by_entity.insert(entity_id, pose);
        Ok(())
    }

    /// Inserts a prepared pose snapshot for an entity that is not registered.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity already has a pose snapshot.
    pub fn insert(
        &mut self,
        entity_id: SceneEntityId,
        pose: ImportedModelPose,
    ) -> Result<(), ImportedModelPoseRegistryError> {
        if self.by_entity.contains_key(&entity_id) {
            return Err(ImportedModelPoseRegistryError::EntityAlreadyRegistered { entity_id });
        }
        self.by_entity.insert(entity_id, pose);
        Ok(())
    }

    /// Returns an entity's current pose snapshot.
    #[must_use]
    pub fn get(&self, entity_id: SceneEntityId) -> Option<&ImportedModelPose> {
        self.by_entity.get(&entity_id)
    }

    /// Evaluates and commits a new pose only when the complete evaluation succeeds.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity is not registered or animation evaluation
    /// fails. On failure, the entity's previous pose remains unchanged.
    pub fn evaluate(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        animation: &ImportedAnimation,
        time_seconds: f32,
    ) -> Result<(), ImportedModelPoseRegistryError> {
        let current = self
            .by_entity
            .get(&entity_id)
            .ok_or(ImportedModelPoseRegistryError::EntityNotRegistered { entity_id })?;
        let evaluated = current
            .evaluate(asset, animation, time_seconds)
            .map_err(ImportedModelPoseRegistryError::Pose)?;
        self.by_entity.insert(entity_id, evaluated);
        Ok(())
    }

    /// Evaluates and commits an animation from the imported asset's bind pose.
    ///
    /// This is the explicit clip-switching path: properties not targeted by the
    /// new clip return to their imported bind-pose values rather than inheriting
    /// values from the entity's previously evaluated clip.
    ///
    /// # Errors
    ///
    /// Returns an error if the entity is not registered or bind-pose animation
    /// evaluation fails. On failure, the entity's previous pose remains unchanged.
    pub fn evaluate_from_bind_pose(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        animation: &ImportedAnimation,
        time_seconds: f32,
    ) -> Result<(), ImportedModelPoseRegistryError> {
        if !self.by_entity.contains_key(&entity_id) {
            return Err(ImportedModelPoseRegistryError::EntityNotRegistered { entity_id });
        }
        let evaluated = ImportedModelPose::evaluate_from_bind_pose(asset, animation, time_seconds)
            .map_err(ImportedModelPoseRegistryError::Pose)?;
        self.by_entity.insert(entity_id, evaluated);
        Ok(())
    }

    /// Replaces an entity pose with a blend from a captured source toward its current pose.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity has no pose or the poses cannot be blended.
    pub fn blend_from(
        &mut self,
        entity_id: SceneEntityId,
        source: &ImportedModelPose,
        weight: f32,
    ) -> Result<(), ImportedModelPoseRegistryError> {
        let target = self
            .by_entity
            .get(&entity_id)
            .ok_or(ImportedModelPoseRegistryError::EntityNotRegistered { entity_id })?;
        let blended = source
            .blend_toward(target, weight)
            .map_err(ImportedModelPoseRegistryError::Pose)?;
        self.by_entity.insert(entity_id, blended);
        Ok(())
    }

    /// Removes and returns an entity's pose snapshot.
    pub fn remove(&mut self, entity_id: SceneEntityId) -> Option<ImportedModelPose> {
        self.by_entity.remove(&entity_id)
    }

    /// Removes pose snapshots for entities that are no longer live in the scene.
    ///
    /// The supplied IDs are normally obtained from `Scene::entity_ids()` after
    /// the engine's variable-update callback has completed.
    pub fn retain_entities(&mut self, live_entities: &[SceneEntityId]) {
        self.by_entity
            .retain(|entity_id, _| live_entities.contains(entity_id));
    }

    /// Returns the number of registered entity poses.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_entity.len()
    }

    /// Returns whether no entity poses are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }
}

fn slerp_quaternion(source: [f32; 4], target: [f32; 4], weight: f32) -> [f32; 4] {
    let mut destination = target;
    let mut dot = source
        .iter()
        .zip(destination.iter())
        .map(|(left, right)| left * right)
        .sum::<f32>();
    if dot < 0.0 {
        destination = destination.map(|component| -component);
        dot = -dot;
    }
    if dot > 0.9995 {
        let blended =
            std::array::from_fn(|axis| source[axis] + (destination[axis] - source[axis]) * weight);
        let length = blended
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt();
        return blended.map(|value| value / length);
    }
    let angle = dot.clamp(-1.0, 1.0).acos();
    let sine = angle.sin();
    let source_weight = ((1.0 - weight) * angle).sin() / sine;
    let target_weight = (weight * angle).sin() / sine;
    std::array::from_fn(|axis| source[axis] * source_weight + destination[axis] * target_weight)
}

fn matrix_to_transform(
    matrix: [[f32; 4]; 4],
    node_index: usize,
) -> Result<Transform3d, ImportedModelPoseError> {
    if matrix.iter().flatten().any(|value| !value.is_finite())
        || matrix[0][3].abs() > 1.0e-5
        || matrix[1][3].abs() > 1.0e-5
        || matrix[2][3].abs() > 1.0e-5
        || (matrix[3][3] - 1.0).abs() > 1.0e-5
    {
        return Err(ImportedModelPoseError::InvalidBaseMatrix { node_index });
    }

    let mut columns = [
        [matrix[0][0], matrix[0][1], matrix[0][2]],
        [matrix[1][0], matrix[1][1], matrix[1][2]],
        [matrix[2][0], matrix[2][1], matrix[2][2]],
    ];
    let mut scales = columns.map(|column| dot(column, column).sqrt());
    if scales
        .iter()
        .any(|scale| !scale.is_finite() || *scale <= 1.0e-7)
    {
        return Err(ImportedModelPoseError::SingularBaseTransform { node_index });
    }
    for axis in 0..3 {
        for component in &mut columns[axis] {
            *component /= scales[axis];
        }
    }

    if dot(columns[0], columns[1]).abs() > 1.0e-4
        || dot(columns[0], columns[2]).abs() > 1.0e-4
        || dot(columns[1], columns[2]).abs() > 1.0e-4
    {
        return Err(ImportedModelPoseError::AnimatedShearUnsupported { node_index });
    }

    let determinant = dot(columns[0], cross(columns[1], columns[2]));
    if determinant.abs() < 1.0e-6 {
        return Err(ImportedModelPoseError::SingularBaseTransform { node_index });
    }
    if determinant < 0.0 {
        scales[0] = -scales[0];
        columns[0] = columns[0].map(|value| -value);
    }

    let rotation = quaternion_from_columns(columns);
    Transform3d::new([matrix[3][0], matrix[3][1], matrix[3][2]], rotation, scales)
        .map_err(|_| ImportedModelPoseError::InvalidBaseMatrix { node_index })
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn quaternion_from_columns(columns: [[f32; 3]; 3]) -> [f32; 4] {
    let m00 = columns[0][0];
    let m01 = columns[1][0];
    let m02 = columns[2][0];
    let m10 = columns[0][1];
    let m11 = columns[1][1];
    let m12 = columns[2][1];
    let m20 = columns[0][2];
    let m21 = columns[1][2];
    let m22 = columns[2][2];

    let trace = m00 + m11 + m22;
    if trace > 0.0 {
        let scale = (trace + 1.0).sqrt() * 2.0;
        [
            (m21 - m12) / scale,
            (m02 - m20) / scale,
            (m10 - m01) / scale,
            0.25 * scale,
        ]
    } else if m00 > m11 && m00 > m22 {
        let scale = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [
            0.25 * scale,
            (m01 + m10) / scale,
            (m02 + m20) / scale,
            (m21 - m12) / scale,
        ]
    } else if m11 > m22 {
        let scale = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [
            (m01 + m10) / scale,
            0.25 * scale,
            (m12 + m21) / scale,
            (m02 - m20) / scale,
        ]
    } else {
        let scale = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [
            (m02 + m20) / scale,
            (m12 + m21) / scale,
            0.25 * scale,
            (m10 - m01) / scale,
        ]
    }
}

#[cfg(test)]
mod tests {
    use zyne_assets::{ImportedAnimation, ImportedAsset, ImportedNode};

    use super::{ImportedModelPose, ImportedModelPoseError};

    fn node(index: usize, matrix: [[f32; 4]; 4]) -> ImportedNode {
        ImportedNode {
            index,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: matrix,
            mesh_index: None,
            skin_index: None,
        }
    }

    fn asset(nodes: Vec<ImportedNode>) -> ImportedAsset {
        ImportedAsset {
            nodes,
            ..ImportedAsset::default()
        }
    }

    #[test]
    fn bind_pose_preserves_imported_affine_matrices_exactly() {
        let shear = [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];
        let imported = asset(vec![node(0, shear)]);
        let pose = ImportedModelPose::bind_pose(&imported).expect("bind pose");
        assert_eq!(pose.local_transforms(), &[shear]);
    }

    #[test]
    fn evaluating_empty_clip_keeps_shear_and_does_not_mutate_source_pose() {
        let shear = [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];
        let imported = asset(vec![node(0, shear)]);
        let pose = ImportedModelPose::bind_pose(&imported).expect("bind pose");
        let evaluated = pose
            .evaluate(
                &imported,
                &ImportedAnimation {
                    index: 0,
                    name: None,
                    channels: Vec::new(),
                },
                0.0,
            )
            .expect("empty clip preserves base");
        assert_eq!(evaluated.local_transforms(), &[shear]);
        assert_eq!(pose.local_transforms(), &[shear]);
    }

    #[test]
    fn registry_keeps_shared_model_instances_on_independent_animation_poses() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };
        use zyne_scene::SceneEntityId;

        fn translation_clip(x: f32) -> ImportedAnimation {
            ImportedAnimation {
                index: 0,
                name: None,
                channels: vec![ImportedAnimationChannel {
                    index: 0,
                    sampler_index: 0,
                    target_node_index: 0,
                    target_path: AnimationTargetPath::Translation,
                    interpolation: AnimationInterpolation::Linear,
                    key_times: vec![0.0],
                    outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                        in_tangent: None,
                        value: [x, 0.0, 0.0],
                        out_tangent: None,
                    }]),
                }],
            }
        }

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let imported = asset(vec![node(0, identity)]);
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut registry = super::ImportedModelPoseRegistry::new();
        registry.register_bind_pose(first, &imported).unwrap();
        registry.register_bind_pose(second, &imported).unwrap();

        registry
            .evaluate(first, &imported, &translation_clip(3.0), 0.0)
            .unwrap();
        registry
            .evaluate(second, &imported, &translation_clip(8.0), 0.0)
            .unwrap();

        assert_eq!(
            registry.get(first).unwrap().local_transforms()[0][3][0],
            3.0
        );
        assert_eq!(
            registry.get(second).unwrap().local_transforms()[0][3][0],
            8.0
        );
    }

    #[test]
    fn registry_keeps_previous_pose_when_animation_evaluation_fails() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };
        use zyne_scene::SceneEntityId;

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let imported = asset(vec![node(0, identity)]);
        let entity = SceneEntityId::new();
        let mut registry = super::ImportedModelPoseRegistry::new();
        registry.register_bind_pose(entity, &imported).unwrap();
        let before = registry.get(entity).unwrap().clone();
        let invalid = ImportedAnimation {
            index: 0,
            name: None,
            channels: vec![ImportedAnimationChannel {
                index: 4,
                sampler_index: 0,
                target_node_index: 9,
                target_path: AnimationTargetPath::Translation,
                interpolation: AnimationInterpolation::Linear,
                key_times: vec![0.0],
                outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [1.0, 0.0, 0.0],
                    out_tangent: None,
                }]),
            }],
        };

        assert!(registry.evaluate(entity, &imported, &invalid, 0.0).is_err());
        assert_eq!(registry.get(entity), Some(&before));
    }

    #[test]
    fn rejects_trs_animation_on_a_sheared_base_matrix() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };
        let shear = [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let imported = asset(vec![node(0, shear)]);
        let pose = ImportedModelPose::bind_pose(&imported).expect("bind pose");
        let clip = ImportedAnimation {
            index: 0,
            name: None,
            channels: vec![ImportedAnimationChannel {
                index: 0,
                sampler_index: 0,
                target_node_index: 0,
                target_path: AnimationTargetPath::Translation,
                interpolation: AnimationInterpolation::Linear,
                key_times: vec![0.0],
                outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [1.0, 0.0, 0.0],
                    out_tangent: None,
                }]),
            }],
        };
        assert_eq!(
            pose.evaluate(&imported, &clip, 0.0),
            Err(ImportedModelPoseError::AnimatedShearUnsupported { node_index: 0 })
        );
    }
    #[test]
    fn bind_pose_animation_preserves_parent_hierarchy_and_untargeted_shear() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };

        let root = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [10.0, 0.0, 0.0, 1.0],
        ];
        let child = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 2.0, 0.0, 1.0],
        ];
        let shear = [
            [1.0, 0.0, 0.0, 0.0],
            [0.25, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [4.0, 5.0, 6.0, 1.0],
        ];
        let mut child_node = node(1, child);
        child_node.parent_index = Some(0);
        let mut root_node = node(0, root);
        root_node.children = vec![1];
        let imported = asset(vec![root_node, child_node, node(2, shear)]);
        let animation = ImportedAnimation {
            index: 0,
            name: Some("Move child".to_owned()),
            channels: vec![ImportedAnimationChannel {
                index: 0,
                sampler_index: 0,
                target_node_index: 1,
                target_path: AnimationTargetPath::Translation,
                interpolation: AnimationInterpolation::Linear,
                key_times: vec![0.0],
                outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [0.0, 5.0, 0.0],
                    out_tangent: None,
                }]),
            }],
        };

        let pose = ImportedModelPose::evaluate_from_bind_pose(&imported, &animation, 0.0)
            .expect("child animation should evaluate");
        let globals =
            crate::evaluate_node_global_transforms(&imported.nodes, pose.local_transforms())
                .expect("hierarchy should evaluate");

        assert_eq!(pose.local_transforms()[0], root);
        assert_eq!(pose.local_transforms()[1][3], [0.0, 5.0, 0.0, 1.0]);
        assert_eq!(pose.local_transforms()[2], shear);
        assert_eq!(globals[1][3], [10.0, 5.0, 0.0, 1.0]);
    }

    #[test]
    fn blends_changed_local_transforms_without_mutating_source_poses() {
        let imported = asset(vec![node(
            0,
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        )]);
        let source = ImportedModelPose::bind_pose(&imported).unwrap();
        let destination = source
            .evaluate(
                &imported,
                &ImportedAnimation {
                    index: 0,
                    name: None,
                    channels: vec![zyne_assets::ImportedAnimationChannel {
                        index: 0,
                        sampler_index: 0,
                        target_node_index: 0,
                        target_path: zyne_assets::AnimationTargetPath::Translation,
                        interpolation: zyne_assets::AnimationInterpolation::Linear,
                        key_times: vec![0.0],
                        outputs: zyne_assets::ImportedAnimationOutputs::Vector3(vec![
                            zyne_assets::ImportedVector3Keyframe {
                                in_tangent: None,
                                value: [4.0, 2.0, 0.0],
                                out_tangent: None,
                            },
                        ]),
                    }],
                },
                0.0,
            )
            .unwrap();

        let halfway = source.blend_toward(&destination, 0.5).unwrap();
        assert_eq!(halfway.local_transforms()[0][3], [2.0, 1.0, 0.0, 1.0]);
        assert_eq!(source.local_transforms()[0][3], [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(destination.local_transforms()[0][3], [4.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn bind_pose_registry_evaluation_is_transactional_and_instance_local() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };
        use zyne_scene::SceneEntityId;

        fn translation_clip(node_index: usize, x: f32) -> ImportedAnimation {
            ImportedAnimation {
                index: 0,
                name: None,
                channels: vec![ImportedAnimationChannel {
                    index: 0,
                    sampler_index: 0,
                    target_node_index: node_index,
                    target_path: AnimationTargetPath::Translation,
                    interpolation: AnimationInterpolation::Linear,
                    key_times: vec![0.0],
                    outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                        in_tangent: None,
                        value: [x, 0.0, 0.0],
                        out_tangent: None,
                    }]),
                }],
            }
        }

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let imported = asset(vec![node(0, identity)]);
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut registry = super::ImportedModelPoseRegistry::new();
        registry.register_bind_pose(first, &imported).unwrap();
        registry.register_bind_pose(second, &imported).unwrap();

        registry
            .evaluate_from_bind_pose(first, &imported, &translation_clip(0, 3.0), 0.0)
            .unwrap();
        let first_before_failure = registry.get(first).unwrap().clone();
        let second_bind_pose = registry.get(second).unwrap().clone();

        assert!(
            registry
                .evaluate_from_bind_pose(first, &imported, &translation_clip(4, 9.0), 0.0)
                .is_err()
        );
        assert_eq!(registry.get(first), Some(&first_before_failure));
        assert_eq!(registry.get(second), Some(&second_bind_pose));

        registry
            .evaluate_from_bind_pose(second, &imported, &translation_clip(0, 8.0), 0.0)
            .unwrap();
        assert_eq!(
            registry.get(first).unwrap().local_transforms()[0][3][0],
            3.0
        );
        assert_eq!(
            registry.get(second).unwrap().local_transforms()[0][3][0],
            8.0
        );
    }

    #[test]
    fn bind_pose_evaluation_prevents_previous_clip_properties_from_leaking() {
        use zyne_assets::{
            AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
            ImportedAnimationOutputs, ImportedVector3Keyframe,
        };
        use zyne_scene::SceneEntityId;

        fn vector_clip(path: AnimationTargetPath, value: [f32; 3]) -> ImportedAnimation {
            ImportedAnimation {
                index: 0,
                name: None,
                channels: vec![ImportedAnimationChannel {
                    index: 0,
                    sampler_index: 0,
                    target_node_index: 0,
                    target_path: path,
                    interpolation: AnimationInterpolation::Linear,
                    key_times: vec![0.0],
                    outputs: ImportedAnimationOutputs::Vector3(vec![ImportedVector3Keyframe {
                        in_tangent: None,
                        value,
                        out_tangent: None,
                    }]),
                }],
            }
        }

        let bind = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0, 1.0],
        ];
        let imported = asset(vec![node(0, bind)]);
        let translation_clip = vector_clip(AnimationTargetPath::Translation, [3.0, 0.0, 0.0]);
        let scale_clip = vector_clip(AnimationTargetPath::Scale, [2.0, 2.0, 2.0]);

        let bind_pose = ImportedModelPose::bind_pose(&imported).unwrap();
        let translated = bind_pose
            .evaluate(&imported, &translation_clip, 0.0)
            .unwrap();
        let cumulative = translated.evaluate(&imported, &scale_clip, 0.0).unwrap();
        assert_eq!(cumulative.local_transforms()[0][3][0], 3.0);

        let switched =
            ImportedModelPose::evaluate_from_bind_pose(&imported, &scale_clip, 0.0).unwrap();
        assert_eq!(switched.local_transforms()[0][3][0], 1.0);
        assert_eq!(switched.local_transforms()[0][0][0], 2.0);

        let entity = SceneEntityId::new();
        let mut registry = super::ImportedModelPoseRegistry::new();
        registry.register_bind_pose(entity, &imported).unwrap();
        registry
            .evaluate(entity, &imported, &translation_clip, 0.0)
            .unwrap();
        registry
            .evaluate_from_bind_pose(entity, &imported, &scale_clip, 0.0)
            .unwrap();
        assert_eq!(
            registry.get(entity).unwrap().local_transforms()[0][3][0],
            1.0
        );
        assert_eq!(
            registry.get(entity).unwrap().local_transforms()[0][0][0],
            2.0
        );
    }
}
