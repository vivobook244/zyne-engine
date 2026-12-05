//! Explicit runtime bindings between scene instances and imported glTF model nodes.
//!
//! The binding keeps source-document indices and converted primitive resource IDs
//! together. It deliberately does not infer model ownership from mesh names or IDs.

use std::collections::HashMap;
use std::fmt;

use zyne_assets::{AssetRegistry, ImportedAsset, ResourceKind};
use zyne_core::ResourceId;
use zyne_scene::SceneEntityId;

use crate::imported_model_pose::ImportedModelPose;
use crate::joint_palette::{
    JointPaletteEvaluationError, evaluate_joint_palette, evaluate_node_global_transforms,
};

/// Converted mesh resources corresponding to one imported glTF node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedModelNodeBinding {
    source_node_index: usize,
    source_mesh_index: usize,
    source_skin_index: Option<usize>,
    primitive_mesh_ids: Vec<ResourceId>,
}

impl ImportedModelNodeBinding {
    /// Creates an explicit source-node to converted-primitive mapping.
    #[must_use]
    pub fn new(
        source_node_index: usize,
        source_mesh_index: usize,
        source_skin_index: Option<usize>,
        primitive_mesh_ids: Vec<ResourceId>,
    ) -> Self {
        Self {
            source_node_index,
            source_mesh_index,
            source_skin_index,
            primitive_mesh_ids,
        }
    }

    #[must_use]
    pub const fn source_node_index(&self) -> usize {
        self.source_node_index
    }

    #[must_use]
    pub const fn source_mesh_index(&self) -> usize {
        self.source_mesh_index
    }

    #[must_use]
    pub const fn source_skin_index(&self) -> Option<usize> {
        self.source_skin_index
    }

    /// Returns converted mesh resource IDs in source primitive order.
    #[must_use]
    pub fn primitive_mesh_ids(&self) -> &[ResourceId] {
        &self.primitive_mesh_ids
    }
}

/// One scene entity's explicit instance of an imported model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedModelInstanceBinding {
    entity_id: SceneEntityId,
    model_resource_id: ResourceId,
    nodes: Vec<ImportedModelNodeBinding>,
}

impl ImportedModelInstanceBinding {
    /// Creates an instance binding. Validate it before inserting it into a registry.
    #[must_use]
    pub fn new(
        entity_id: SceneEntityId,
        model_resource_id: ResourceId,
        nodes: Vec<ImportedModelNodeBinding>,
    ) -> Self {
        Self {
            entity_id,
            model_resource_id,
            nodes,
        }
    }

    #[must_use]
    pub const fn entity_id(&self) -> SceneEntityId {
        self.entity_id
    }

    #[must_use]
    pub const fn model_resource_id(&self) -> ResourceId {
        self.model_resource_id
    }

    #[must_use]
    pub fn nodes(&self) -> &[ImportedModelNodeBinding] {
        &self.nodes
    }

    /// Validates source indices, skin references, primitive counts, and resource kinds.
    ///
    /// # Errors
    ///
    /// Returns a precise binding error when the model or any converted primitive
    /// is missing, has the wrong resource kind, or disagrees with the imported data.
    pub fn validate(
        &self,
        imported: &ImportedAsset,
        assets: &AssetRegistry,
    ) -> Result<(), ImportedModelBindingError> {
        let model = assets.find(self.model_resource_id).ok_or(
            ImportedModelBindingError::UnregisteredModel {
                model_resource_id: self.model_resource_id,
            },
        )?;
        if model.kind() != ResourceKind::Model {
            return Err(ImportedModelBindingError::WrongModelResourceKind {
                model_resource_id: self.model_resource_id,
                actual: model.kind(),
            });
        }

        let mut seen_nodes = std::collections::HashSet::with_capacity(self.nodes.len());
        for binding in &self.nodes {
            if !seen_nodes.insert(binding.source_node_index) {
                return Err(ImportedModelBindingError::DuplicateSourceNode {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                });
            }

            let node = imported
                .nodes
                .iter()
                .find(|node| node.index == binding.source_node_index)
                .ok_or(ImportedModelBindingError::UnknownSourceNode {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                })?;

            let source_mesh_index =
                node.mesh_index
                    .ok_or(ImportedModelBindingError::SourceNodeHasNoMesh {
                        entity_id: self.entity_id,
                        source_node_index: binding.source_node_index,
                    })?;
            if source_mesh_index != binding.source_mesh_index {
                return Err(ImportedModelBindingError::SourceMeshMismatch {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                    expected_mesh_index: source_mesh_index,
                    actual_mesh_index: binding.source_mesh_index,
                });
            }
            if node.skin_index != binding.source_skin_index {
                return Err(ImportedModelBindingError::SourceSkinMismatch {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                    expected_skin_index: node.skin_index,
                    actual_skin_index: binding.source_skin_index,
                });
            }
            if let Some(skin_index) = binding.source_skin_index {
                if !imported.skins.iter().any(|skin| skin.index == skin_index) {
                    return Err(ImportedModelBindingError::UnknownSourceSkin {
                        entity_id: self.entity_id,
                        source_node_index: binding.source_node_index,
                        source_skin_index: skin_index,
                    });
                }
            }

            let mesh = imported
                .meshes
                .iter()
                .find(|mesh| mesh.index == binding.source_mesh_index)
                .ok_or(ImportedModelBindingError::UnknownSourceMesh {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                    source_mesh_index: binding.source_mesh_index,
                })?;
            if binding.primitive_mesh_ids.len() != mesh.primitives.len() {
                return Err(ImportedModelBindingError::PrimitiveCountMismatch {
                    entity_id: self.entity_id,
                    source_node_index: binding.source_node_index,
                    expected: mesh.primitives.len(),
                    actual: binding.primitive_mesh_ids.len(),
                });
            }

            for (primitive_index, mesh_resource_id) in
                binding.primitive_mesh_ids.iter().copied().enumerate()
            {
                let metadata = assets.find(mesh_resource_id).ok_or(
                    ImportedModelBindingError::UnregisteredPrimitiveMesh {
                        entity_id: self.entity_id,
                        source_node_index: binding.source_node_index,
                        primitive_index,
                        mesh_resource_id,
                    },
                )?;
                if metadata.kind() != ResourceKind::Mesh {
                    return Err(ImportedModelBindingError::WrongPrimitiveMeshResourceKind {
                        entity_id: self.entity_id,
                        source_node_index: binding.source_node_index,
                        primitive_index,
                        mesh_resource_id,
                        actual: metadata.kind(),
                    });
                }
            }
        }
        Ok(())
    }
}

/// One resolved primitive draw source for a single imported model instance.
///
/// The node matrix is model-local. A renderer combines it with the scene entity's
/// world matrix exactly once when constructing the final draw transform.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedModelPrimitiveDraw {
    entity_id: SceneEntityId,
    model_resource_id: ResourceId,
    source_node_index: usize,
    source_mesh_index: usize,
    source_skin_index: Option<usize>,
    source_primitive_index: usize,
    primitive_mesh_resource_id: ResourceId,
    node_global_transform: [[f32; 4]; 4],
    joint_palette: Option<Vec<[[f32; 4]; 4]>>,
}

impl ImportedModelPrimitiveDraw {
    #[must_use]
    pub const fn entity_id(&self) -> SceneEntityId {
        self.entity_id
    }
    #[must_use]
    pub const fn model_resource_id(&self) -> ResourceId {
        self.model_resource_id
    }
    #[must_use]
    pub const fn source_node_index(&self) -> usize {
        self.source_node_index
    }
    #[must_use]
    pub const fn source_mesh_index(&self) -> usize {
        self.source_mesh_index
    }
    #[must_use]
    pub const fn source_skin_index(&self) -> Option<usize> {
        self.source_skin_index
    }
    #[must_use]
    pub const fn source_primitive_index(&self) -> usize {
        self.source_primitive_index
    }
    #[must_use]
    pub const fn primitive_mesh_resource_id(&self) -> ResourceId {
        self.primitive_mesh_resource_id
    }
    #[must_use]
    pub const fn node_global_transform(&self) -> &[[f32; 4]; 4] {
        &self.node_global_transform
    }
    #[must_use]
    pub fn joint_palette(&self) -> Option<&[[[f32; 4]; 4]]> {
        self.joint_palette.as_deref()
    }
}

/// Errors while resolving an instance binding into primitive draw records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportedModelDrawResolutionError {
    PoseNodeCountMismatch {
        expected: usize,
        actual: usize,
    },
    NodeTransforms(JointPaletteEvaluationError),
    UnknownSourceNode {
        source_node_index: usize,
    },
    SourceMeshMismatch {
        source_node_index: usize,
        expected_mesh_index: usize,
        actual_mesh_index: usize,
    },
    SourceSkinMismatch {
        source_node_index: usize,
        expected_skin_index: Option<usize>,
        actual_skin_index: Option<usize>,
    },
    UnknownSourceMesh {
        source_node_index: usize,
        source_mesh_index: usize,
    },
    UnknownSourceSkin {
        source_node_index: usize,
        source_skin_index: usize,
    },
    PrimitiveCountMismatch {
        source_node_index: usize,
        expected: usize,
        actual: usize,
    },
    PrimitiveIndexMismatch {
        source_node_index: usize,
        array_index: usize,
        primitive_index: usize,
    },
    JointPalette(JointPaletteEvaluationError),
}

impl fmt::Display for ImportedModelDrawResolutionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "imported model draw resolution failed: {self:?}")
    }
}

impl std::error::Error for ImportedModelDrawResolutionError {}

impl ImportedModelInstanceBinding {
    /// Resolves source node bindings into ordered primitive draw records for this pose.
    ///
    /// Each skinned node receives its own mesh-local joint palette. Unskinned nodes
    /// retain no palette, allowing the renderer to use its ordinary affine matrix path.
    /// This function does not combine the scene entity world transform; the caller
    /// must compose that with the node global transform exactly once.
    ///
    /// # Errors
    ///
    /// Returns an error when the pose does not cover the imported hierarchy, a
    /// source node/mesh/skin mapping is inconsistent, primitive ordering differs,
    /// or hierarchy/palette evaluation fails.
    pub fn resolve_primitive_draws(
        &self,
        imported: &ImportedAsset,
        pose: &ImportedModelPose,
    ) -> Result<Vec<ImportedModelPrimitiveDraw>, ImportedModelDrawResolutionError> {
        use ImportedModelDrawResolutionError as Error;

        if pose.local_transforms().len() != imported.nodes.len() {
            return Err(Error::PoseNodeCountMismatch {
                expected: imported.nodes.len(),
                actual: pose.local_transforms().len(),
            });
        }

        let node_globals =
            evaluate_node_global_transforms(&imported.nodes, pose.local_transforms())
                .map_err(Error::NodeTransforms)?;

        let mut draws = Vec::new();
        for node_binding in &self.nodes {
            let node = imported.nodes.get(node_binding.source_node_index).ok_or(
                Error::UnknownSourceNode {
                    source_node_index: node_binding.source_node_index,
                },
            )?;
            let actual_mesh_index = node.mesh_index.ok_or(Error::SourceMeshMismatch {
                source_node_index: node_binding.source_node_index,
                expected_mesh_index: node_binding.source_mesh_index,
                actual_mesh_index: usize::MAX,
            })?;
            if actual_mesh_index != node_binding.source_mesh_index {
                return Err(Error::SourceMeshMismatch {
                    source_node_index: node_binding.source_node_index,
                    expected_mesh_index: actual_mesh_index,
                    actual_mesh_index: node_binding.source_mesh_index,
                });
            }
            if node.skin_index != node_binding.source_skin_index {
                return Err(Error::SourceSkinMismatch {
                    source_node_index: node_binding.source_node_index,
                    expected_skin_index: node.skin_index,
                    actual_skin_index: node_binding.source_skin_index,
                });
            }

            let mesh = imported
                .meshes
                .iter()
                .find(|mesh| mesh.index == node_binding.source_mesh_index)
                .ok_or(Error::UnknownSourceMesh {
                    source_node_index: node_binding.source_node_index,
                    source_mesh_index: node_binding.source_mesh_index,
                })?;
            if mesh.primitives.len() != node_binding.primitive_mesh_ids.len() {
                return Err(Error::PrimitiveCountMismatch {
                    source_node_index: node_binding.source_node_index,
                    expected: mesh.primitives.len(),
                    actual: node_binding.primitive_mesh_ids.len(),
                });
            }

            let palette = if let Some(skin_index) = node_binding.source_skin_index {
                let skin = imported
                    .skins
                    .iter()
                    .find(|skin| skin.index == skin_index)
                    .ok_or(Error::UnknownSourceSkin {
                        source_node_index: node_binding.source_node_index,
                        source_skin_index: skin_index,
                    })?;
                Some(
                    evaluate_joint_palette(
                        &imported.nodes,
                        pose.local_transforms(),
                        skin,
                        node_binding.source_node_index,
                    )
                    .map_err(Error::JointPalette)?,
                )
            } else {
                None
            };

            for (array_index, (primitive, mesh_resource_id)) in mesh
                .primitives
                .iter()
                .zip(node_binding.primitive_mesh_ids.iter().copied())
                .enumerate()
            {
                if primitive.index != array_index {
                    return Err(Error::PrimitiveIndexMismatch {
                        source_node_index: node_binding.source_node_index,
                        array_index,
                        primitive_index: primitive.index,
                    });
                }
                draws.push(ImportedModelPrimitiveDraw {
                    entity_id: self.entity_id,
                    model_resource_id: self.model_resource_id,
                    source_node_index: node_binding.source_node_index,
                    source_mesh_index: node_binding.source_mesh_index,
                    source_skin_index: node_binding.source_skin_index,
                    source_primitive_index: primitive.index,
                    primitive_mesh_resource_id: mesh_resource_id,
                    node_global_transform: node_globals[node_binding.source_node_index],
                    joint_palette: palette.clone(),
                });
            }
        }
        Ok(draws)
    }
}

/// Runtime index of imported model bindings, keyed by scene entity identity.
#[derive(Debug, Default)]
pub struct ImportedModelBindingRegistry {
    by_entity: HashMap<SceneEntityId, ImportedModelInstanceBinding>,
}

impl ImportedModelBindingRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates and inserts a binding for an entity that has no current binding.
    ///
    /// # Errors
    ///
    /// Returns an error for an existing entity binding or invalid imported/resource data.
    pub fn register(
        &mut self,
        binding: ImportedModelInstanceBinding,
        imported: &ImportedAsset,
        assets: &AssetRegistry,
    ) -> Result<(), ImportedModelBindingError> {
        if self.by_entity.contains_key(&binding.entity_id) {
            return Err(ImportedModelBindingError::EntityAlreadyBound {
                entity_id: binding.entity_id,
            });
        }
        binding.validate(imported, assets)?;
        self.by_entity.insert(binding.entity_id, binding);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, entity_id: SceneEntityId) -> Option<&ImportedModelInstanceBinding> {
        self.by_entity.get(&entity_id)
    }

    pub fn remove(&mut self, entity_id: SceneEntityId) -> Option<ImportedModelInstanceBinding> {
        self.by_entity.remove(&entity_id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.by_entity.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }
}

/// Validation failures for imported model instance bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedModelBindingError {
    EntityAlreadyBound {
        entity_id: SceneEntityId,
    },
    UnregisteredModel {
        model_resource_id: ResourceId,
    },
    WrongModelResourceKind {
        model_resource_id: ResourceId,
        actual: ResourceKind,
    },
    DuplicateSourceNode {
        entity_id: SceneEntityId,
        source_node_index: usize,
    },
    UnknownSourceNode {
        entity_id: SceneEntityId,
        source_node_index: usize,
    },
    SourceNodeHasNoMesh {
        entity_id: SceneEntityId,
        source_node_index: usize,
    },
    SourceMeshMismatch {
        entity_id: SceneEntityId,
        source_node_index: usize,
        expected_mesh_index: usize,
        actual_mesh_index: usize,
    },
    SourceSkinMismatch {
        entity_id: SceneEntityId,
        source_node_index: usize,
        expected_skin_index: Option<usize>,
        actual_skin_index: Option<usize>,
    },
    UnknownSourceSkin {
        entity_id: SceneEntityId,
        source_node_index: usize,
        source_skin_index: usize,
    },
    UnknownSourceMesh {
        entity_id: SceneEntityId,
        source_node_index: usize,
        source_mesh_index: usize,
    },
    PrimitiveCountMismatch {
        entity_id: SceneEntityId,
        source_node_index: usize,
        expected: usize,
        actual: usize,
    },
    UnregisteredPrimitiveMesh {
        entity_id: SceneEntityId,
        source_node_index: usize,
        primitive_index: usize,
        mesh_resource_id: ResourceId,
    },
    WrongPrimitiveMeshResourceKind {
        entity_id: SceneEntityId,
        source_node_index: usize,
        primitive_index: usize,
        mesh_resource_id: ResourceId,
        actual: ResourceKind,
    },
}

impl fmt::Display for ImportedModelBindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "invalid imported model instance binding: {self:?}"
        )
    }
}

impl std::error::Error for ImportedModelBindingError {}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AssetMetadata, AssetRegistry, ImportedAsset, ImportedMesh, ImportedNode, ImportedPrimitive,
        ImportedSkin, ImporterSettings, ProjectRelativePath, ResourceKind,
    };
    use zyne_core::ResourceId;
    use zyne_scene::SceneEntityId;

    use super::{
        ImportedModelBindingError, ImportedModelBindingRegistry, ImportedModelInstanceBinding,
        ImportedModelNodeBinding,
    };

    fn register(registry: &mut AssetRegistry, id: ResourceId, kind: ResourceKind, path: &str) {
        registry
            .register(
                AssetMetadata::new(
                    id,
                    path,
                    kind,
                    ProjectRelativePath::new(path).unwrap(),
                    ImporterSettings::new("test", 1).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
    }

    fn primitive() -> ImportedPrimitive {
        ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0]; 3],
            normals: None,
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: vec![0, 1, 2],
        }
    }

    fn fixture() -> (ImportedAsset, AssetRegistry, ResourceId, ResourceId) {
        let model_id = ResourceId::new();
        let mesh_id = ResourceId::new();
        let mut registry = AssetRegistry::new();
        register(
            &mut registry,
            model_id,
            ResourceKind::Model,
            "models/actor.glb",
        );
        register(
            &mut registry,
            mesh_id,
            ResourceKind::Mesh,
            "meshes/actor-primitive.mesh",
        );
        let imported = ImportedAsset {
            meshes: vec![ImportedMesh {
                index: 3,
                name: Some("body".to_owned()),
                primitives: vec![primitive()],
            }],
            nodes: vec![ImportedNode {
                index: 7,
                name: Some("body-node".to_owned()),
                parent_index: None,
                children: Vec::new(),
                local_transform: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ],
                mesh_index: Some(3),
                skin_index: Some(2),
            }],
            skins: vec![ImportedSkin {
                index: 2,
                name: Some("skin".to_owned()),
                joints: vec![7],
                skeleton_root: Some(7),
                inverse_bind_matrices: vec![[[1.0, 0.0, 0.0, 0.0]; 4]; 1],
            }],
            ..ImportedAsset::default()
        };
        (imported, registry, model_id, mesh_id)
    }

    fn binding(
        entity_id: SceneEntityId,
        model_id: ResourceId,
        mesh_id: ResourceId,
    ) -> ImportedModelInstanceBinding {
        ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(7, 3, Some(2), vec![mesh_id])],
        )
    }

    #[test]
    fn resolves_skinned_primitive_with_model_identity_node_matrix_and_palette() {
        use crate::ImportedModelPose;
        use zyne_assets::{ImportedAsset, ImportedNode};

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];
        let imported = ImportedAsset {
            nodes: vec![ImportedNode {
                index: 0,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: identity,
                mesh_index: Some(0),
                skin_index: Some(0),
            }],
            meshes: vec![ImportedMesh {
                index: 0,
                name: None,
                primitives: vec![primitive()],
            }],
            skins: vec![ImportedSkin {
                index: 0,
                name: None,
                joints: vec![0],
                skeleton_root: Some(0),
                inverse_bind_matrices: vec![[
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ]],
            }],
            ..ImportedAsset::default()
        };
        let pose = ImportedModelPose::bind_pose(&imported).unwrap();
        let entity_id = SceneEntityId::new();
        let model_id = ResourceId::new();
        let mesh_id = ResourceId::new();
        let binding = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(0, 0, Some(0), vec![mesh_id])],
        );

        let draws = binding.resolve_primitive_draws(&imported, &pose).unwrap();

        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].entity_id(), entity_id);
        assert_eq!(draws[0].model_resource_id(), model_id);
        assert_eq!(draws[0].primitive_mesh_resource_id(), mesh_id);
        assert_eq!(draws[0].source_primitive_index(), 0);
        assert_eq!(draws[0].node_global_transform(), &identity);
        let identity_palette = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        assert_eq!(draws[0].joint_palette(), Some(&[identity_palette][..]));
    }

    #[test]
    fn resolves_unskinned_primitives_without_a_joint_palette() {
        use crate::ImportedModelPose;
        use zyne_assets::{ImportedAsset, ImportedNode};

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut second_primitive = primitive();
        second_primitive.index = 1;
        let imported = ImportedAsset {
            nodes: vec![ImportedNode {
                index: 0,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: identity,
                mesh_index: Some(0),
                skin_index: None,
            }],
            meshes: vec![ImportedMesh {
                index: 0,
                name: None,
                primitives: vec![primitive(), second_primitive],
            }],
            ..ImportedAsset::default()
        };
        let pose = ImportedModelPose::bind_pose(&imported).unwrap();
        let entity_id = SceneEntityId::new();
        let model_id = ResourceId::new();
        let first_mesh = ResourceId::new();
        let second_mesh = ResourceId::new();
        let binding = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(
                0,
                0,
                None,
                vec![first_mesh, second_mesh],
            )],
        );

        let draws = binding.resolve_primitive_draws(&imported, &pose).unwrap();

        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].primitive_mesh_resource_id(), first_mesh);
        assert_eq!(draws[1].primitive_mesh_resource_id(), second_mesh);
        assert!(draws.iter().all(|draw| draw.joint_palette().is_none()));
    }

    #[test]
    fn registers_explicit_source_node_mesh_skin_and_primitive_mapping() {
        let (imported, assets, model_id, mesh_id) = fixture();
        let entity_id = SceneEntityId::new();
        let mut bindings = ImportedModelBindingRegistry::new();

        bindings
            .register(binding(entity_id, model_id, mesh_id), &imported, &assets)
            .unwrap();

        let stored = bindings.get(entity_id).unwrap();
        assert_eq!(stored.model_resource_id(), model_id);
        assert_eq!(stored.nodes()[0].source_node_index(), 7);
        assert_eq!(stored.nodes()[0].source_mesh_index(), 3);
        assert_eq!(stored.nodes()[0].source_skin_index(), Some(2));
        assert_eq!(stored.nodes()[0].primitive_mesh_ids(), [mesh_id]);
    }

    #[test]
    fn allows_two_entities_to_reference_the_same_imported_model_independently() {
        let (imported, assets, model_id, mesh_id) = fixture();
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut bindings = ImportedModelBindingRegistry::new();

        bindings
            .register(binding(first, model_id, mesh_id), &imported, &assets)
            .unwrap();
        bindings
            .register(binding(second, model_id, mesh_id), &imported, &assets)
            .unwrap();

        assert_eq!(bindings.len(), 2);
        assert_ne!(
            bindings.get(first).unwrap().entity_id(),
            bindings.get(second).unwrap().entity_id()
        );
    }

    #[test]
    fn rejects_duplicate_entity_binding_without_replacing_existing_binding() {
        let (imported, assets, model_id, mesh_id) = fixture();
        let entity_id = SceneEntityId::new();
        let mut bindings = ImportedModelBindingRegistry::new();
        bindings
            .register(binding(entity_id, model_id, mesh_id), &imported, &assets)
            .unwrap();

        let error = bindings
            .register(binding(entity_id, model_id, mesh_id), &imported, &assets)
            .unwrap_err();

        assert_eq!(
            error,
            ImportedModelBindingError::EntityAlreadyBound { entity_id }
        );
        assert_eq!(bindings.len(), 1);
    }

    #[test]
    fn rejects_mismatched_skin_and_primitive_mapping() {
        let (imported, assets, model_id, mesh_id) = fixture();
        let entity_id = SceneEntityId::new();
        let wrong_skin = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(7, 3, None, vec![mesh_id])],
        );
        assert!(matches!(
            wrong_skin.validate(&imported, &assets),
            Err(ImportedModelBindingError::SourceSkinMismatch { .. })
        ));

        let wrong_primitive_count = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(7, 3, Some(2), Vec::new())],
        );
        assert!(matches!(
            wrong_primitive_count.validate(&imported, &assets),
            Err(ImportedModelBindingError::PrimitiveCountMismatch { .. })
        ));
    }

    #[test]
    fn rejects_unregistered_or_wrong_kind_resource_references() {
        let (imported, mut assets, model_id, mesh_id) = fixture();
        let entity_id = SceneEntityId::new();
        let wrong_kind_id = ResourceId::new();
        register(
            &mut assets,
            wrong_kind_id,
            ResourceKind::Texture,
            "textures/wrong.png",
        );
        let wrong_model = ImportedModelInstanceBinding::new(
            entity_id,
            wrong_kind_id,
            vec![ImportedModelNodeBinding::new(7, 3, Some(2), vec![mesh_id])],
        );
        assert!(matches!(
            wrong_model.validate(&imported, &assets),
            Err(ImportedModelBindingError::WrongModelResourceKind { .. })
        ));

        let unregistered_mesh = ResourceId::new();
        assert!(matches!(
            binding(entity_id, model_id, unregistered_mesh).validate(&imported, &assets),
            Err(ImportedModelBindingError::UnregisteredPrimitiveMesh { .. })
        ));
    }

    #[test]
    fn rejects_unknown_source_node_and_mesh_indices() {
        let (imported, assets, model_id, mesh_id) = fixture();
        let entity_id = SceneEntityId::new();
        let unknown_node = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(99, 3, Some(2), vec![mesh_id])],
        );
        assert!(matches!(
            unknown_node.validate(&imported, &assets),
            Err(ImportedModelBindingError::UnknownSourceNode { .. })
        ));

        let unknown_mesh = ImportedModelInstanceBinding::new(
            entity_id,
            model_id,
            vec![ImportedModelNodeBinding::new(7, 99, Some(2), vec![mesh_id])],
        );
        assert!(matches!(
            unknown_mesh.validate(&imported, &assets),
            Err(ImportedModelBindingError::SourceMeshMismatch { .. })
        ));
    }
}
