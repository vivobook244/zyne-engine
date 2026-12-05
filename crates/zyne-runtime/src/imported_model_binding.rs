//! Explicit runtime bindings between scene instances and imported glTF model nodes.
//!
//! The binding keeps source-document indices and converted primitive resource IDs
//! together. It deliberately does not infer model ownership from mesh names or IDs.

use std::collections::HashMap;
use std::fmt;

use zyne_assets::{AssetRegistry, ImportedAsset, ResourceKind};
use zyne_core::ResourceId;
use zyne_scene::SceneEntityId;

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
        let mut bindings = ImportedModelBindingRegistry::new();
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
