//! Per-entity animation playback controllers for imported glTF models.

use std::collections::{HashMap, HashSet};
use std::fmt;

use zyne_assets::{ImportedAnimation, ImportedAsset};
use zyne_scene::SceneEntityId;

use crate::{
    AnimationPlayback, AnimationPlaybackError, ImportedModelPoseRegistry,
    ImportedModelPoseRegistryError,
};

/// Errors returned while controlling imported-model animation instances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportedModelAnimationError {
    /// The requested clip index is not present in the imported asset.
    AnimationNotFound { animation_index: usize },
    /// The entity has no registered bind-pose snapshot.
    PoseNotRegistered { entity_id: SceneEntityId },
    /// The entity has no animation controller.
    ControllerNotRegistered { entity_id: SceneEntityId },
    /// The entity already has an animation controller.
    ControllerAlreadyRegistered { entity_id: SceneEntityId },
    /// No imported asset was supplied for a live entity with an animation controller.
    AnimationAssetNotProvided { entity_id: SceneEntityId },
    /// Playback timing rejected an operation.
    Playback(AnimationPlaybackError),
    /// A transition duration is negative or non-finite.
    InvalidTransitionDuration,
    /// Pose evaluation failed. Playback state is not committed on failure.
    Pose(ImportedModelPoseRegistryError),
}

impl fmt::Display for ImportedModelAnimationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "imported model animation failed: {self:?}")
    }
}

impl std::error::Error for ImportedModelAnimationError {}

/// One entity's selected clip and independent playback clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImportedModelAnimationController {
    animation_index: usize,
    playback: AnimationPlayback,
}

impl ImportedModelAnimationController {
    /// Returns the selected source animation index.
    #[must_use]
    pub const fn animation_index(&self) -> usize {
        self.animation_index
    }

    /// Returns the controller's playback state.
    #[must_use]
    pub const fn playback(&self) -> &AnimationPlayback {
        &self.playback
    }
}

/// Independent animation controllers keyed by scene entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedModelAnimationRegistry {
    by_entity: HashMap<SceneEntityId, ImportedModelAnimationController>,
    transitions: HashMap<SceneEntityId, AnimationPoseTransition>,
}

#[derive(Clone, Debug, PartialEq)]
struct AnimationPoseTransition {
    source_pose: crate::ImportedModelPose,
    elapsed_seconds: f32,
    duration_seconds: f32,
}

impl ImportedModelAnimationRegistry {
    /// Creates an empty animation-controller registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an entity on a clip and evaluates its initial bind-pose sample.
    ///
    /// The entity must already have a pose registered in `poses`. Registration
    /// is transactional: neither registry changes if clip lookup or pose
    /// evaluation fails.
    ///
    /// # Errors
    ///
    /// Returns an error for duplicate controllers, missing pose registration,
    /// unknown clips, or failed initial pose evaluation.
    pub fn register(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        animation_index: usize,
        poses: &mut ImportedModelPoseRegistry,
    ) -> Result<(), ImportedModelAnimationError> {
        if self.by_entity.contains_key(&entity_id) {
            return Err(ImportedModelAnimationError::ControllerAlreadyRegistered { entity_id });
        }
        if poses.get(entity_id).is_none() {
            return Err(ImportedModelAnimationError::PoseNotRegistered { entity_id });
        }
        let animation = find_animation(asset, animation_index)?;
        let playback = AnimationPlayback::new(animation_duration(animation))
            .map_err(ImportedModelAnimationError::Playback)?;
        poses
            .evaluate_from_bind_pose(entity_id, asset, animation, 0.0)
            .map_err(ImportedModelAnimationError::Pose)?;
        self.by_entity.insert(
            entity_id,
            ImportedModelAnimationController {
                animation_index,
                playback,
            },
        );
        self.transitions.remove(&entity_id);
        Ok(())
    }

    /// Returns an entity's animation controller.
    #[must_use]
    pub fn get(&self, entity_id: SceneEntityId) -> Option<&ImportedModelAnimationController> {
        self.by_entity.get(&entity_id)
    }

    /// Starts or resumes the selected clip.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity has no controller.
    pub fn play(&mut self, entity_id: SceneEntityId) -> Result<(), ImportedModelAnimationError> {
        self.controller_mut(entity_id)?.playback.play();
        Ok(())
    }

    /// Pauses the selected clip without changing its playback time.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity has no controller.
    pub fn pause(&mut self, entity_id: SceneEntityId) -> Result<(), ImportedModelAnimationError> {
        self.controller_mut(entity_id)?.playback.pause();
        Ok(())
    }

    /// Changes the selected clip's playback speed.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity is unregistered or the speed is invalid.
    pub fn set_speed(
        &mut self,
        entity_id: SceneEntityId,
        speed: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        self.controller_mut(entity_id)?
            .playback
            .set_speed(speed)
            .map_err(ImportedModelAnimationError::Playback)
    }

    /// Enables or disables looping for the selected clip.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity has no controller.
    pub fn set_looping(
        &mut self,
        entity_id: SceneEntityId,
        looping: bool,
    ) -> Result<(), ImportedModelAnimationError> {
        self.controller_mut(entity_id)?
            .playback
            .set_looping(looping);
        Ok(())
    }

    /// Seeks and immediately evaluates the selected clip.
    ///
    /// Playback and pose are committed together only when evaluation succeeds.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity/controller/clip is missing, the seek
    /// time is invalid, or pose evaluation fails.
    pub fn seek(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        poses: &mut ImportedModelPoseRegistry,
        time_seconds: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        let mut staged = *self.controller(entity_id)?;
        let time = staged
            .playback
            .seek(time_seconds)
            .map_err(ImportedModelAnimationError::Playback)?;
        let animation = find_animation(asset, staged.animation_index)?;
        poses
            .evaluate_from_bind_pose(entity_id, asset, animation, time)
            .map_err(ImportedModelAnimationError::Pose)?;
        self.by_entity.insert(entity_id, staged);
        Ok(())
    }

    /// Switches clips and evaluates the new clip from the exact bind pose at time zero.
    ///
    /// The new clip starts paused with default speed and non-looping playback.
    /// Existing controller and pose remain unchanged if the switch fails.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity/controller/pose is missing, the clip is
    /// unknown, or the initial pose cannot be evaluated.
    pub fn switch_clip(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        poses: &mut ImportedModelPoseRegistry,
        animation_index: usize,
    ) -> Result<(), ImportedModelAnimationError> {
        self.controller(entity_id)?;
        let animation = find_animation(asset, animation_index)?;
        let playback = AnimationPlayback::new(animation_duration(animation))
            .map_err(ImportedModelAnimationError::Playback)?;
        poses
            .evaluate_from_bind_pose(entity_id, asset, animation, 0.0)
            .map_err(ImportedModelAnimationError::Pose)?;
        self.transitions.remove(&entity_id);
        self.by_entity.insert(
            entity_id,
            ImportedModelAnimationController {
                animation_index,
                playback,
            },
        );
        Ok(())
    }

    /// Switches clips while blending from the entity's current evaluated pose.
    ///
    /// The new clip starts paused at time zero. A zero duration performs an
    /// immediate switch; positive durations blend on subsequent update calls.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid duration, missing controller/pose, an
    /// unknown clip, or failed initial pose evaluation.
    pub fn switch_clip_with_transition(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        poses: &mut ImportedModelPoseRegistry,
        animation_index: usize,
        duration_seconds: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        if !duration_seconds.is_finite() || duration_seconds < 0.0 {
            return Err(ImportedModelAnimationError::InvalidTransitionDuration);
        }
        let source_pose = poses
            .get(entity_id)
            .cloned()
            .ok_or(ImportedModelAnimationError::PoseNotRegistered { entity_id })?;
        self.switch_clip(entity_id, asset, poses, animation_index)?;
        if duration_seconds > 0.0 {
            self.transitions.insert(
                entity_id,
                AnimationPoseTransition {
                    source_pose,
                    elapsed_seconds: 0.0,
                    duration_seconds,
                },
            );
        }
        Ok(())
    }

    /// Advances one entity by frame delta and evaluates its selected clip.
    ///
    /// Call from the owning engine's variable-update callback, passing its
    /// frame delta. Playback and pose are committed together only on success.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity/controller/clip is missing, delta time
    /// is invalid, or pose evaluation fails.
    pub fn update(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        poses: &mut ImportedModelPoseRegistry,
        delta_seconds: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        let mut staged = *self.controller(entity_id)?;
        let time = staged
            .playback
            .advance(delta_seconds)
            .map_err(ImportedModelAnimationError::Playback)?;
        let animation = find_animation(asset, staged.animation_index)?;
        let mut staged_poses = poses.clone();
        staged_poses
            .evaluate_from_bind_pose(entity_id, asset, animation, time)
            .map_err(ImportedModelAnimationError::Pose)?;
        let mut staged_transition = self.transitions.get(&entity_id).cloned();
        if let Some(transition) = &mut staged_transition {
            transition.elapsed_seconds =
                (transition.elapsed_seconds + delta_seconds).min(transition.duration_seconds);
            let weight = transition.elapsed_seconds / transition.duration_seconds;
            staged_poses
                .blend_from(entity_id, &transition.source_pose, weight)
                .map_err(ImportedModelAnimationError::Pose)?;
            if weight >= 1.0 {
                staged_transition = None;
            }
        }
        *poses = staged_poses;
        self.by_entity.insert(entity_id, staged);
        if let Some(transition) = staged_transition {
            self.transitions.insert(entity_id, transition);
        } else {
            self.transitions.remove(&entity_id);
        }
        Ok(())
    }

    /// Advances every registered controller in scene creation order.
    ///
    /// Controllers and pose snapshots belonging to despawned entities are
    /// removed before updates begin. The `assets_by_entity` slice supplies the
    /// imported model asset for each animated entity; shared assets may be
    /// referenced by multiple entities. Each entity update remains transactional,
    /// although earlier entities in the same batch stay committed if a later
    /// update fails.
    ///
    /// # Errors
    ///
    /// Returns an error when a live animated entity has no supplied asset, its
    /// selected clip is missing, the frame delta is invalid, or pose evaluation
    /// fails.
    pub fn update_all(
        &mut self,
        live_entities: &[SceneEntityId],
        assets_by_entity: &[(SceneEntityId, &ImportedAsset)],
        poses: &mut ImportedModelPoseRegistry,
        delta_seconds: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        let live: HashSet<_> = live_entities.iter().copied().collect();
        self.by_entity
            .retain(|entity_id, _| live.contains(entity_id));
        self.transitions
            .retain(|entity_id, _| live.contains(entity_id));
        poses.retain_entities(live_entities);

        let assets: HashMap<_, _> = assets_by_entity.iter().copied().collect();
        for entity_id in live_entities {
            if !self.by_entity.contains_key(entity_id) {
                continue;
            }
            let asset = assets.get(entity_id).copied().ok_or(
                ImportedModelAnimationError::AnimationAssetNotProvided {
                    entity_id: *entity_id,
                },
            )?;
            self.update(*entity_id, asset, poses, delta_seconds)?;
        }
        Ok(())
    }

    /// Removes and returns an entity's controller.
    pub fn remove(&mut self, entity_id: SceneEntityId) -> Option<ImportedModelAnimationController> {
        self.transitions.remove(&entity_id);
        self.by_entity.remove(&entity_id)
    }

    /// Returns the number of registered controllers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_entity.len()
    }

    /// Returns whether no controllers are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }

    fn controller(
        &self,
        entity_id: SceneEntityId,
    ) -> Result<&ImportedModelAnimationController, ImportedModelAnimationError> {
        self.by_entity
            .get(&entity_id)
            .ok_or(ImportedModelAnimationError::ControllerNotRegistered { entity_id })
    }

    fn controller_mut(
        &mut self,
        entity_id: SceneEntityId,
    ) -> Result<&mut ImportedModelAnimationController, ImportedModelAnimationError> {
        self.by_entity
            .get_mut(&entity_id)
            .ok_or(ImportedModelAnimationError::ControllerNotRegistered { entity_id })
    }
}

fn find_animation(
    asset: &ImportedAsset,
    animation_index: usize,
) -> Result<&ImportedAnimation, ImportedModelAnimationError> {
    asset
        .animations
        .iter()
        .find(|animation| animation.index == animation_index)
        .ok_or(ImportedModelAnimationError::AnimationNotFound { animation_index })
}

fn animation_duration(animation: &ImportedAnimation) -> f32 {
    animation
        .channels
        .iter()
        .flat_map(|channel| channel.key_times.iter().copied())
        .fold(0.0_f32, f32::max)
}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AnimationInterpolation, AnimationTargetPath, ImportedAnimation, ImportedAnimationChannel,
        ImportedAnimationOutputs, ImportedAsset, ImportedNode, ImportedVector3Keyframe,
    };
    use zyne_scene::SceneEntityId;

    use super::{ImportedModelAnimationError, ImportedModelAnimationRegistry};
    use crate::ImportedModelPoseRegistry;

    fn identity_node() -> ImportedNode {
        ImportedNode {
            index: 0,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            mesh_index: None,
            skin_index: None,
        }
    }

    fn asset() -> ImportedAsset {
        let channel = ImportedAnimationChannel {
            index: 0,
            sampler_index: 0,
            target_node_index: 0,
            target_path: AnimationTargetPath::Translation,
            interpolation: AnimationInterpolation::Linear,
            key_times: vec![0.0, 1.0],
            outputs: ImportedAnimationOutputs::Vector3(vec![
                ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [0.0, 0.0, 0.0],
                    out_tangent: None,
                },
                ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [10.0, 0.0, 0.0],
                    out_tangent: None,
                },
            ]),
        };
        ImportedAsset {
            nodes: vec![identity_node()],
            animations: vec![
                ImportedAnimation {
                    index: 0,
                    name: Some("Move".to_owned()),
                    channels: vec![channel.clone()],
                },
                ImportedAnimation {
                    index: 1,
                    name: Some("Empty".to_owned()),
                    channels: Vec::new(),
                },
            ],
            ..ImportedAsset::default()
        }
    }

    fn register_pose(
        poses: &mut ImportedModelPoseRegistry,
        entity: SceneEntityId,
        asset: &ImportedAsset,
    ) {
        poses
            .register_bind_pose(entity, asset)
            .expect("bind pose registration");
    }

    #[test]
    fn advances_and_pauses_independent_entity_playback() {
        let asset = asset();
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, first, &asset);
        register_pose(&mut poses, second, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(first, &asset, 0, &mut poses).unwrap();
        animations.register(second, &asset, 0, &mut poses).unwrap();
        animations.play(first).unwrap();
        animations.play(second).unwrap();

        animations.update(first, &asset, &mut poses, 0.25).unwrap();
        animations.update(second, &asset, &mut poses, 0.75).unwrap();
        animations.pause(second).unwrap();
        animations.update(first, &asset, &mut poses, 0.25).unwrap();
        animations.update(second, &asset, &mut poses, 0.25).unwrap();

        assert_eq!(poses.get(first).unwrap().local_transforms()[0][3][0], 5.0);
        assert_eq!(poses.get(second).unwrap().local_transforms()[0][3][0], 7.5);
        assert_eq!(
            animations.get(first).unwrap().playback().time_seconds(),
            0.5
        );
        assert_eq!(
            animations.get(second).unwrap().playback().time_seconds(),
            0.75
        );
    }

    #[test]
    fn looping_seek_and_clip_switch_reset_to_bind_pose() {
        let asset = asset();
        let entity = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, entity, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(entity, &asset, 0, &mut poses).unwrap();
        animations.set_looping(entity, true).unwrap();
        animations.play(entity).unwrap();
        animations.update(entity, &asset, &mut poses, 1.25).unwrap();
        assert_eq!(
            animations.get(entity).unwrap().playback().time_seconds(),
            0.25
        );
        animations.seek(entity, &asset, &mut poses, 0.5).unwrap();
        assert_eq!(poses.get(entity).unwrap().local_transforms()[0][3][0], 5.0);
        animations
            .switch_clip(entity, &asset, &mut poses, 1)
            .unwrap();
        assert_eq!(animations.get(entity).unwrap().animation_index(), 1);
        assert_eq!(
            animations.get(entity).unwrap().playback().time_seconds(),
            0.0
        );
        assert_eq!(poses.get(entity).unwrap().local_transforms()[0][3][0], 0.0);
    }

    #[test]
    fn clip_transition_blends_from_the_previous_pose_over_its_duration() {
        let asset = asset();
        let entity = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, entity, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(entity, &asset, 0, &mut poses).unwrap();
        animations.play(entity).unwrap();
        animations.update(entity, &asset, &mut poses, 0.5).unwrap();
        assert_eq!(poses.get(entity).unwrap().local_transforms()[0][3][0], 5.0);

        animations
            .switch_clip_with_transition(entity, &asset, &mut poses, 1, 0.2)
            .unwrap();
        animations.play(entity).unwrap();
        animations.update(entity, &asset, &mut poses, 0.1).unwrap();
        assert!((poses.get(entity).unwrap().local_transforms()[0][3][0] - 2.5).abs() < 1.0e-5);

        animations.update(entity, &asset, &mut poses, 0.1).unwrap();
        assert_eq!(poses.get(entity).unwrap().local_transforms()[0][3][0], 0.0);
        animations.update(entity, &asset, &mut poses, 0.1).unwrap();
        assert_eq!(poses.get(entity).unwrap().local_transforms()[0][3][0], 0.0);
    }

    #[test]
    fn failed_update_does_not_commit_playback_or_pose() {
        let asset = asset();
        let entity = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, entity, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(entity, &asset, 0, &mut poses).unwrap();
        animations.play(entity).unwrap();
        let before = poses.get(entity).unwrap().clone();

        assert!(matches!(
            animations.update(entity, &asset, &mut poses, f32::NAN),
            Err(ImportedModelAnimationError::Playback(_))
        ));
        assert_eq!(
            animations.get(entity).unwrap().playback().time_seconds(),
            0.0
        );
        assert_eq!(poses.get(entity).unwrap(), &before);
    }

    #[test]
    fn update_all_advances_live_entities_and_prunes_despawned_state() {
        let asset = asset();
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, first, &asset);
        register_pose(&mut poses, second, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(first, &asset, 0, &mut poses).unwrap();
        animations.register(second, &asset, 0, &mut poses).unwrap();
        animations.play(first).unwrap();
        animations.play(second).unwrap();

        animations
            .update_all(
                &[first, second],
                &[(first, &asset), (second, &asset)],
                &mut poses,
                0.25,
            )
            .unwrap();
        animations
            .update_all(&[first], &[(first, &asset)], &mut poses, 0.25)
            .unwrap();

        assert_eq!(
            animations.get(first).unwrap().playback().time_seconds(),
            0.5
        );
        assert_eq!(poses.get(first).unwrap().local_transforms()[0][3][0], 5.0);
        assert!(animations.get(second).is_none());
        assert!(poses.get(second).is_none());
        assert_eq!(animations.len(), 1);
        assert_eq!(poses.len(), 1);
    }

    #[test]
    fn update_all_rejects_missing_asset_for_live_animated_entity() {
        let asset = asset();
        let entity = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        register_pose(&mut poses, entity, &asset);
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(entity, &asset, 0, &mut poses).unwrap();

        assert_eq!(
            animations.update_all(&[entity], &[], &mut poses, 0.1),
            Err(ImportedModelAnimationError::AnimationAssetNotProvided { entity_id: entity })
        );
    }

    #[test]
    fn rejects_missing_clip_and_requires_pose_registration() {
        let asset = asset();
        let entity = SceneEntityId::new();
        let mut poses = ImportedModelPoseRegistry::new();
        let mut animations = ImportedModelAnimationRegistry::new();
        assert!(matches!(
            animations.register(entity, &asset, 99, &mut poses),
            Err(ImportedModelAnimationError::PoseNotRegistered { .. })
        ));
        register_pose(&mut poses, entity, &asset);
        assert!(matches!(
            animations.register(entity, &asset, 99, &mut poses),
            Err(ImportedModelAnimationError::AnimationNotFound { .. })
        ));
    }
}
