//! Runtime ECS ownership and RON persistence for scenes.

use std::collections::HashMap;

use bevy_ecs::{component::Component, entity::Entity, world::World};
use zyne_core::ResourceId;
use zyne_math::Transform3d;

use crate::{
    AudioEmitter, AudioListener, Collider3d, DirectionalLight, PointLight, SceneDocument,
    SceneEntityDocument, SceneEntityId, SceneError, SceneId, SpotLight,
};

#[derive(Component, Debug, Clone, Copy)]
struct PersistentEntityId(SceneEntityId);

#[derive(Component, Debug, Clone)]
struct EntityName(String);

#[derive(Component, Debug, Clone, Copy)]
struct LocalTransform(Transform3d);

#[derive(Component, Debug, Clone, Copy, Default)]
struct EntityParent(Option<SceneEntityId>);

#[derive(Component, Debug, Clone, Default)]
struct EntityAssetReferences(Vec<ResourceId>);

#[derive(Component, Debug, Clone, Copy, Default)]
struct EntityMaterialReference(Option<ResourceId>);

#[derive(Component, Debug, Clone, Copy)]
struct EntityCollider(Collider3d);

#[derive(Component, Debug, Clone, Copy)]
struct EntityAudioEmitter(AudioEmitter);

#[derive(Component, Debug, Clone, Copy)]
struct EntityAudioListener(AudioListener);

/// ECS-independent collider data extracted in deterministic scene creation order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneColliderSnapshot {
    /// Persistent identity of the entity carrying this collider.
    pub entity_id: SceneEntityId,
    /// Entity-local transform at the time of extraction.
    pub transform: Transform3d,
    /// Collider geometry and interaction kind.
    pub collider: Collider3d,
}

/// An in-memory scene that owns its ECS world.
pub struct Scene {
    id: SceneId,
    name: String,
    world: World,
    entities: HashMap<SceneEntityId, Entity>,
    entity_order: Vec<SceneEntityId>,
}

impl Scene {
    /// Creates an empty scene with a new persistent identity.
    ///
    /// # Errors
    ///
    /// Returns `EmptySceneName` when the name is blank.
    pub fn new(name: impl Into<String>) -> Result<Self, SceneError> {
        let document = SceneDocument::new(name)?;
        Ok(Self::from_validated_document(&document))
    }

    #[must_use]
    pub const fn id(&self) -> SceneId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    #[must_use]
    pub fn contains_entity(&self, id: SceneEntityId) -> bool {
        self.entities.contains_key(&id)
    }

    /// Returns live entity IDs in their scene creation order.
    ///
    /// This order is preserved by scene document serialization and is suitable
    /// for deterministic systems whose behavior depends on entity ordering.
    #[must_use]
    pub fn entity_ids(&self) -> Vec<SceneEntityId> {
        self.entity_order.clone()
    }

    /// Extracts live local transforms in scene creation order.
    ///
    /// The returned data contains no ECS handles or component references.
    #[must_use]
    pub fn entity_transforms(&self) -> Vec<Transform3d> {
        self.entity_ids()
            .into_iter()
            .filter_map(|id| self.entity_transform(id))
            .collect()
    }

    /// Extracts collider definitions in deterministic scene creation order.
    ///
    /// The snapshot contains local-space bounds and the current entity transform;
    /// consumers are responsible for converting bounds to world space.
    #[must_use]
    pub fn collider_snapshots(&self) -> Vec<SceneColliderSnapshot> {
        self.entity_ids()
            .into_iter()
            .filter_map(|entity_id| {
                let handle = *self.entities.get(&entity_id)?;
                let persistent_id = self.world.get::<PersistentEntityId>(handle)?;
                if persistent_id.0 != entity_id {
                    return None;
                }
                let transform = self.world.get::<LocalTransform>(handle)?.0;
                let collider = self.world.get::<EntityCollider>(handle)?.0;
                Some(SceneColliderSnapshot {
                    entity_id,
                    transform,
                    collider,
                })
            })
            .collect()
    }

    /// Spawns an entity with a generated persistent identity.
    ///
    /// # Errors
    ///
    /// Returns `EmptyEntityName` when the name is blank.
    pub fn spawn_entity(
        &mut self,
        name: impl Into<String>,
        transform: Transform3d,
    ) -> Result<SceneEntityId, SceneError> {
        self.spawn_entity_with_id(SceneEntityId::new(), name, transform)
    }

    /// Spawns an entity using a caller-provided persistent identity.
    ///
    /// # Errors
    ///
    /// Returns `EmptyEntityName` for a blank name or `DuplicateEntityId` when
    /// the ID is already present in this scene.
    pub fn spawn_entity_with_id(
        &mut self,
        id: SceneEntityId,
        name: impl Into<String>,
        transform: Transform3d,
    ) -> Result<SceneEntityId, SceneError> {
        let document = SceneEntityDocument::with_id(id, name, transform)?;
        if self.entities.contains_key(&id) {
            return Err(SceneError::DuplicateEntityId { id });
        }
        let handle = self
            .world
            .spawn((
                PersistentEntityId(document.id()),
                EntityName(document.name().to_owned()),
                LocalTransform(*document.transform()),
                EntityParent::default(),
                EntityAssetReferences::default(),
                EntityMaterialReference::default(),
            ))
            .id();
        self.entities.insert(id, handle);
        self.entity_order.push(id);
        Ok(id)
    }

    /// Despawns an entity and every descendant in deterministic creation order.
    /// Removing a parent never leaves orphaned descendants in the scene.
    pub fn despawn_entity(&mut self, id: SceneEntityId) -> bool {
        if !self.entities.contains_key(&id) {
            return false;
        }
        let mut subtree = vec![id];
        let mut included = std::collections::HashSet::from([id]);
        loop {
            let mut added = false;
            for candidate in &self.entity_order {
                if included.contains(candidate) {
                    continue;
                }
                if self
                    .entity_parent(*candidate)
                    .is_some_and(|parent| included.contains(&parent))
                {
                    included.insert(*candidate);
                    subtree.push(*candidate);
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        for entity_id in &subtree {
            if let Some(handle) = self.entities.remove(entity_id) {
                self.world.despawn(handle);
            }
        }
        self.entity_order
            .retain(|entity_id| !included.contains(entity_id));
        true
    }

    /// Returns the persistent parent identity of an entity, or None for a root.
    #[must_use]
    pub fn entity_parent(&self, id: SceneEntityId) -> Option<SceneEntityId> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return None;
        }
        self.world
            .get::<EntityParent>(handle)
            .and_then(|parent| parent.0)
    }

    /// Returns direct children in deterministic scene creation order.
    #[must_use]
    pub fn entity_children(&self, parent_id: SceneEntityId) -> Vec<SceneEntityId> {
        self.entity_order
            .iter()
            .copied()
            .filter(|child_id| self.entity_parent(*child_id) == Some(parent_id))
            .collect()
    }

    /// Assigns or clears an entity parent while preserving its local transform (`KeepLocal`).
    ///
    /// A missing child returns `Ok(false)`; otherwise, a successful update returns `Ok(true)`.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::MissingParentEntity`] if the requested parent does not exist.
    /// Returns [`SceneError::HierarchyCycle`] if assigning the parent would create a cycle.
    pub fn set_entity_parent(
        &mut self,
        entity_id: SceneEntityId,
        parent_id: Option<SceneEntityId>,
    ) -> Result<bool, SceneError> {
        let Some(&handle) = self.entities.get(&entity_id) else {
            return Ok(false);
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != entity_id)
        {
            return Ok(false);
        }
        if let Some(parent_id) = parent_id {
            if !self.entities.contains_key(&parent_id) {
                return Err(SceneError::MissingParentEntity {
                    entity_id,
                    parent_id,
                });
            }
            let mut visited = std::collections::HashSet::new();
            let mut current = Some(parent_id);
            while let Some(current_id) = current {
                if current_id == entity_id || !visited.insert(current_id) {
                    return Err(SceneError::HierarchyCycle { entity_id });
                }
                current = self.entity_parent(current_id);
            }
        }
        let Some(mut parent) = self.world.get_mut::<EntityParent>(handle) else {
            return Ok(false);
        };
        parent.0 = parent_id;
        Ok(true)
    }

    #[must_use]
    pub fn entity_name(&self, id: SceneEntityId) -> Option<&str> {
        let handle = *self.entities.get(&id)?;
        let persistent_id = self.world.get::<PersistentEntityId>(handle)?;
        if persistent_id.0 != id {
            return None;
        }
        self.world
            .get::<EntityName>(handle)
            .map(|name| name.0.as_str())
    }

    #[must_use]
    pub fn entity_transform(&self, id: SceneEntityId) -> Option<Transform3d> {
        let handle = *self.entities.get(&id)?;
        let persistent_id = self.world.get::<PersistentEntityId>(handle)?;
        if persistent_id.0 != id {
            return None;
        }
        self.world
            .get::<LocalTransform>(handle)
            .map(|value| value.0)
    }

    /// Returns the entity's local-to-world matrix, composing every ancestor
    /// from the root toward the entity.
    ///
    /// Matrices use the same column-major convention as `Transform3d::to_matrix`.
    /// The result remains a matrix so composed transforms can preserve shear.
    #[must_use]
    pub fn entity_world_transform(&self, id: SceneEntityId) -> Option<[[f32; 4]; 4]> {
        let mut chain = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let mut current = Some(id);

        while let Some(entity_id) = current {
            if !visited.insert(entity_id) {
                return None;
            }
            let handle = *self.entities.get(&entity_id)?;
            if self
                .world
                .get::<PersistentEntityId>(handle)
                .is_none_or(|persistent_id| persistent_id.0 != entity_id)
            {
                return None;
            }
            chain.push(self.entity_transform(entity_id)?.to_matrix());
            current = self.entity_parent(entity_id);
        }

        let mut world = Transform3d::identity().to_matrix();
        for local in chain.iter().rev() {
            world = multiply_column_major(world, *local);
        }
        Some(world)
    }

    /// Returns persistent asset references attached to an entity.
    #[must_use]
    pub fn entity_asset_references(&self, id: SceneEntityId) -> Option<&[ResourceId]> {
        let handle = *self.entities.get(&id)?;
        let persistent_id = self.world.get::<PersistentEntityId>(handle)?;
        if persistent_id.0 != id {
            return None;
        }
        self.world
            .get::<EntityAssetReferences>(handle)
            .map(|references| references.0.as_slice())
    }

    /// Returns the assigned material asset identity, if present.
    #[must_use]
    pub fn entity_material_reference(&self, id: SceneEntityId) -> Option<ResourceId> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return None;
        }
        self.world
            .get::<EntityMaterialReference>(handle)
            .and_then(|value| value.0)
    }

    /// Assigns or clears an entity's persistent material asset identity.
    ///
    /// Returns false when the entity does not exist.
    pub fn set_entity_material_reference(
        &mut self,
        id: SceneEntityId,
        material: Option<ResourceId>,
    ) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return false;
        }
        let Some(mut reference) = self.world.get_mut::<EntityMaterialReference>(handle) else {
            return false;
        };
        reference.0 = material;
        true
    }

    /// Replaces an entity's persistent asset references.
    ///
    /// # Errors
    ///
    /// Returns `DuplicateAssetReference` when the supplied IDs contain duplicates.
    pub fn set_entity_asset_references(
        &mut self,
        id: SceneEntityId,
        references: &[ResourceId],
    ) -> Result<bool, SceneError> {
        let mut unique = std::collections::HashSet::with_capacity(references.len());
        for resource_id in references {
            if !unique.insert(*resource_id) {
                return Err(SceneError::DuplicateAssetReference {
                    entity_id: id,
                    resource_id: *resource_id,
                });
            }
        }
        let Some(&handle) = self.entities.get(&id) else {
            return Ok(false);
        };
        let Some(persistent_id) = self.world.get::<PersistentEntityId>(handle) else {
            return Ok(false);
        };
        if persistent_id.0 != id {
            return Ok(false);
        }
        let Some(mut asset_references) = self.world.get_mut::<EntityAssetReferences>(handle) else {
            return Ok(false);
        };
        asset_references.0 = references.to_vec();
        Ok(true)
    }

    pub fn set_entity_transform(&mut self, id: SceneEntityId, transform: Transform3d) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        let Some(persistent_id) = self.world.get::<PersistentEntityId>(handle) else {
            return false;
        };
        if persistent_id.0 != id {
            return false;
        }
        let Some(mut local_transform) = self.world.get_mut::<LocalTransform>(handle) else {
            return false;
        };
        local_transform.0 = transform;
        true
    }

    /// Adds, replaces, or removes an entity's collider.
    ///
    /// Returns false when the entity does not exist.
    pub fn set_entity_collider(&mut self, id: SceneEntityId, collider: Option<Collider3d>) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(collider) = collider {
            entity.insert(EntityCollider(collider));
        } else {
            entity.remove::<EntityCollider>();
        }
        true
    }

    /// Returns an entity's collider, if present.
    #[must_use]
    pub fn entity_collider(&self, id: SceneEntityId) -> Option<Collider3d> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return None;
        }
        self.world
            .get::<EntityCollider>(handle)
            .map(|value| value.0)
    }

    /// Returns an entity's audio emitter configuration, if present.
    #[must_use]
    pub fn entity_audio_emitter(&self, id: SceneEntityId) -> Option<AudioEmitter> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return None;
        }
        self.world
            .get::<EntityAudioEmitter>(handle)
            .map(|value| value.0)
    }

    /// Adds, replaces, or removes an entity's audio emitter configuration.
    ///
    /// Returns false when the entity does not exist.
    pub fn set_entity_audio_emitter(
        &mut self,
        id: SceneEntityId,
        emitter: Option<AudioEmitter>,
    ) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(emitter) = emitter {
            entity.insert(EntityAudioEmitter(emitter));
        } else {
            entity.remove::<EntityAudioEmitter>();
        }
        true
    }

    /// Returns an entity's audio listener marker, if present.
    #[must_use]
    pub fn entity_audio_listener(&self, id: SceneEntityId) -> Option<AudioListener> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return None;
        }
        self.world
            .get::<EntityAudioListener>(handle)
            .map(|value| value.0)
    }

    /// Adds, replaces, or removes an entity's audio listener marker.
    ///
    /// Returns false when the entity does not exist.
    pub fn set_entity_audio_listener(
        &mut self,
        id: SceneEntityId,
        listener: Option<AudioListener>,
    ) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|value| value.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(listener) = listener {
            entity.insert(EntityAudioListener(listener));
        } else {
            entity.remove::<EntityAudioListener>();
        }
        true
    }

    /// Adds, replaces, or removes a directional light on an entity.
    pub fn set_entity_directional_light(
        &mut self,
        id: SceneEntityId,
        light: Option<DirectionalLight>,
    ) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(light) = light {
            entity.insert(light);
        } else {
            entity.remove::<DirectionalLight>();
        }
        true
    }

    /// Returns an entity's directional light, if present.
    #[must_use]
    pub fn entity_directional_light(&self, id: SceneEntityId) -> Option<DirectionalLight> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return None;
        }
        self.world.get::<DirectionalLight>(handle).copied()
    }

    /// Adds, replaces, or removes a point light on an entity.
    pub fn set_entity_point_light(&mut self, id: SceneEntityId, light: Option<PointLight>) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(light) = light {
            entity.insert(light);
        } else {
            entity.remove::<PointLight>();
        }
        true
    }

    /// Returns an entity's point light, if present.
    #[must_use]
    pub fn entity_point_light(&self, id: SceneEntityId) -> Option<PointLight> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return None;
        }
        self.world.get::<PointLight>(handle).copied()
    }

    /// Adds, replaces, or removes a spot light on an entity.
    pub fn set_entity_spot_light(&mut self, id: SceneEntityId, light: Option<SpotLight>) -> bool {
        let Some(&handle) = self.entities.get(&id) else {
            return false;
        };
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return false;
        }
        let mut entity = self.world.entity_mut(handle);
        if let Some(light) = light {
            entity.insert(light);
        } else {
            entity.remove::<SpotLight>();
        }
        true
    }

    /// Returns an entity's spot light, if present.
    #[must_use]
    pub fn entity_spot_light(&self, id: SceneEntityId) -> Option<SpotLight> {
        let handle = *self.entities.get(&id)?;
        if self
            .world
            .get::<PersistentEntityId>(handle)
            .is_none_or(|persistent_id| persistent_id.0 != id)
        {
            return None;
        }
        self.world.get::<SpotLight>(handle).copied()
    }

    /// Extracts a validated, ECS-independent scene document.
    ///
    /// # Errors
    ///
    /// Returns an error if the in-memory scene violates document invariants.
    pub fn to_document(&self) -> Result<SceneDocument, SceneError> {
        let mut document = SceneDocument::with_id(self.id, self.name.clone())?;
        for id in self.entity_ids() {
            let name = self
                .entity_name(id)
                .ok_or(SceneError::DuplicateEntityId { id })?;
            let transform = self
                .entity_transform(id)
                .ok_or(SceneError::DuplicateEntityId { id })?;
            let mut entity = SceneEntityDocument::with_id(id, name, transform)?;
            if let Some(references) = self.entity_asset_references(id) {
                for resource_id in references {
                    entity.add_asset_reference(*resource_id)?;
                }
            }
            entity.set_parent(self.entity_parent(id));
            entity.set_material_reference(self.entity_material_reference(id));
            entity.set_directional_light(self.entity_directional_light(id));
            entity.set_point_light(self.entity_point_light(id));
            entity.set_spot_light(self.entity_spot_light(id));
            entity.set_collider(self.entity_collider(id));
            entity.set_audio_emitter(self.entity_audio_emitter(id));
            entity.set_audio_listener(self.entity_audio_listener(id));
            document.add_entity(entity)?;
        }
        document.validate()?;
        Ok(document)
    }

    /// Reconstructs an ECS scene from a validated scene document.
    ///
    /// # Errors
    ///
    /// Returns an error when the document contains invalid names, duplicate
    /// IDs, or an unsupported schema version.
    pub fn from_document(document: &SceneDocument) -> Result<Self, SceneError> {
        document.validate()?;
        let mut scene = Self::from_validated_document(document);
        for entity in document.entities() {
            scene.spawn_entity_with_id(entity.id(), entity.name(), *entity.transform())?;
            let references = entity.asset_references();
            if !references.is_empty() {
                scene.set_entity_asset_references(entity.id(), references)?;
            }
            scene.set_entity_material_reference(entity.id(), entity.material_reference());
            scene.set_entity_directional_light(entity.id(), entity.directional_light());
            scene.set_entity_point_light(entity.id(), entity.point_light());
            scene.set_entity_spot_light(entity.id(), entity.spot_light());
            scene.set_entity_collider(entity.id(), entity.collider());
            scene.set_entity_audio_emitter(entity.id(), entity.audio_emitter());
            scene.set_entity_audio_listener(entity.id(), entity.audio_listener());
        }
        for entity in document.entities() {
            scene.set_entity_parent(entity.id(), entity.parent())?;
        }
        Ok(scene)
    }

    /// Serializes the scene to a pretty-printed RON document.
    ///
    /// # Errors
    ///
    /// Returns a scene validation or RON serialization error.
    pub fn to_ron(&self) -> Result<String, SceneSaveError> {
        let document = self.to_document().map_err(SceneSaveError::Scene)?;
        ron::ser::to_string_pretty(&document, ron::ser::PrettyConfig::default())
            .map_err(SceneSaveError::Ron)
    }

    /// Loads a scene from a RON document.
    ///
    /// # Errors
    ///
    /// Returns a decoding error or a scene validation error.
    pub fn from_ron(source: &str) -> Result<Self, SceneLoadError> {
        let document: SceneDocument = ron::de::from_str(source).map_err(SceneLoadError::Ron)?;
        Self::from_document(&document).map_err(SceneLoadError::Scene)
    }

    fn from_validated_document(document: &SceneDocument) -> Self {
        Self {
            id: document.id(),
            name: document.name().to_owned(),
            world: World::new(),
            entities: HashMap::new(),
            entity_order: Vec::new(),
        }
    }
}

/// Multiplies column-major matrices that transform column vectors.
fn multiply_column_major(left: [[f32; 4]; 4], right: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut result = [[0.0; 4]; 4];
    for (column, result_column) in result.iter_mut().enumerate() {
        for (row, result_value) in result_column.iter_mut().enumerate() {
            for (index, left_column) in left.iter().enumerate() {
                *result_value += left_column[row] * right[column][index];
            }
        }
    }
    result
}

#[derive(Debug)]
pub enum SceneLoadError {
    Ron(ron::error::SpannedError),
    Scene(SceneError),
}

impl std::fmt::Display for SceneLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ron(error) => write!(formatter, "failed to decode RON scene: {error}"),
            Self::Scene(error) => write!(formatter, "invalid scene document: {error}"),
        }
    }
}

impl std::error::Error for SceneLoadError {}

#[derive(Debug)]
pub enum SceneSaveError {
    Scene(SceneError),
    Ron(ron::Error),
}

impl std::fmt::Display for SceneSaveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Scene(error) => write!(formatter, "invalid scene state: {error}"),
            Self::Ron(error) => write!(formatter, "failed to encode RON scene: {error}"),
        }
    }
}

impl std::error::Error for SceneSaveError {}

#[cfg(test)]
mod tests {
    use super::{Scene, SceneLoadError};
    use crate::{
        AudioEmitter, AudioListener, AudioSpatialMode, Collider3d, ColliderKind, SceneEntityId,
        SceneError, SceneId,
    };
    use uuid::Uuid;
    use zyne_core::ResourceId;
    use zyne_math::{Aabb3, Transform3d};

    #[test]
    fn audio_components_survive_scene_world_ron_round_trip() {
        let mut scene = Scene::new("Audio Runtime Scene").unwrap();
        let entity = scene
            .spawn_entity("Speaker", Transform3d::identity())
            .unwrap();
        let emitter = AudioEmitter::with_settings(
            ResourceId::new(),
            true,
            0.4,
            true,
            AudioSpatialMode::ThreeDimensional,
            1.5,
            60.0,
        )
        .unwrap();
        let listener = AudioListener::new(5);
        assert!(scene.set_entity_audio_emitter(entity, Some(emitter)));
        assert!(scene.set_entity_audio_listener(entity, Some(listener)));

        let encoded = scene.to_ron().unwrap();
        let decoded = Scene::from_ron(&encoded).unwrap();

        assert_eq!(decoded.entity_audio_emitter(entity), Some(emitter));
        assert_eq!(decoded.entity_audio_listener(entity), Some(listener));
    }

    #[test]
    fn audio_component_access_rejects_missing_entities_and_supports_removal() {
        let mut scene = Scene::new("Audio Components").unwrap();
        let entity = scene
            .spawn_entity("Speaker", Transform3d::identity())
            .unwrap();
        let missing = SceneEntityId::new();
        assert!(
            !scene.set_entity_audio_emitter(
                missing,
                Some(AudioEmitter::new(ResourceId::new()))
            )
        );
        assert!(!scene.set_entity_audio_listener(missing, Some(AudioListener::new(0))));
        assert!(scene.set_entity_audio_emitter(entity, Some(AudioEmitter::new(ResourceId::new()))));
        assert!(scene.entity_audio_emitter(entity).is_some());
        assert!(scene.set_entity_audio_emitter(entity, None));
        assert_eq!(scene.entity_audio_emitter(entity), None);
    }

    #[test]
    fn creates_scene_and_manages_entity_lifecycle() {
        let mut scene = Scene::new("Main").unwrap();
        let id = scene
            .spawn_entity("Player", Transform3d::identity())
            .unwrap();
        assert_eq!(scene.entity_count(), 1);
        assert!(scene.contains_entity(id));
        assert_eq!(scene.entity_name(id), Some("Player"));
        assert_eq!(scene.entity_transform(id), Some(Transform3d::identity()));

        let updated = Transform3d::new([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], [2.0; 3]).unwrap();
        assert!(scene.set_entity_transform(id, updated));
        assert_eq!(scene.entity_transform(id), Some(updated));
        assert!(scene.despawn_entity(id));
        assert!(!scene.despawn_entity(id));
        assert_eq!(scene.entity_count(), 0);
    }

    #[test]
    fn rejects_duplicate_ids_and_blank_entity_names() {
        let mut scene = Scene::new("Main").unwrap();
        let id = SceneEntityId::new();
        scene
            .spawn_entity_with_id(id, "First", Transform3d::identity())
            .unwrap();
        assert_eq!(
            scene.spawn_entity_with_id(id, "Second", Transform3d::identity()),
            Err(SceneError::DuplicateEntityId { id })
        );
        assert!(matches!(
            scene.spawn_entity("  ", Transform3d::identity()),
            Err(SceneError::EmptyEntityName { .. })
        ));
    }

    #[test]
    fn preserves_entity_creation_order_deterministically() {
        let mut scene = Scene::new("Main").unwrap();
        let second = SceneEntityId::from_uuid(Uuid::from_u128(2));
        let first = SceneEntityId::from_uuid(Uuid::from_u128(1));
        scene
            .spawn_entity_with_id(second, "Second", Transform3d::identity())
            .unwrap();
        scene
            .spawn_entity_with_id(first, "First", Transform3d::identity())
            .unwrap();
        assert_eq!(scene.entity_ids(), vec![second, first]);
    }

    #[test]
    fn preserves_entity_creation_order_through_ron_round_trip() {
        let mut scene = Scene::new("Ordered Scene").unwrap();
        let second = SceneEntityId::from_uuid(Uuid::from_u128(2));
        let first = SceneEntityId::from_uuid(Uuid::from_u128(1));
        scene
            .spawn_entity_with_id(second, "Second", Transform3d::identity())
            .unwrap();
        scene
            .spawn_entity_with_id(first, "First", Transform3d::identity())
            .unwrap();

        let serialized = scene.to_ron().unwrap();
        let loaded = Scene::from_ron(&serialized).unwrap();

        assert_eq!(loaded.entity_ids(), vec![second, first]);
    }

    #[test]
    fn extracts_entity_transforms_in_creation_order() {
        let mut scene = Scene::new("Render Extraction").unwrap();
        let second_id = SceneEntityId::from_uuid(Uuid::from_u128(2));
        let first_id = SceneEntityId::from_uuid(Uuid::from_u128(1));
        let second_transform =
            Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let first_transform =
            Transform3d::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        scene
            .spawn_entity_with_id(second_id, "Second", second_transform)
            .unwrap();
        scene
            .spawn_entity_with_id(first_id, "First", first_transform)
            .unwrap();

        assert_eq!(
            scene.entity_transforms(),
            vec![second_transform, first_transform]
        );
    }

    #[test]
    fn reparents_entities_and_rejects_missing_parents_and_cycles() {
        let mut scene = Scene::new("Runtime Hierarchy").unwrap();
        let root = scene.spawn_entity("Root", Transform3d::identity()).unwrap();
        let child = scene
            .spawn_entity("Child", Transform3d::identity())
            .unwrap();
        let grandchild = scene
            .spawn_entity("Grandchild", Transform3d::identity())
            .unwrap();
        let other = scene
            .spawn_entity("Other", Transform3d::identity())
            .unwrap();
        let missing = SceneEntityId::new();
        assert!(scene.set_entity_parent(child, Some(root)).unwrap());
        assert!(scene.set_entity_parent(grandchild, Some(child)).unwrap());
        assert_eq!(scene.entity_parent(child), Some(root));
        assert_eq!(scene.entity_parent(grandchild), Some(child));
        assert_eq!(
            scene.set_entity_parent(child, Some(missing)),
            Err(SceneError::MissingParentEntity {
                entity_id: child,
                parent_id: missing
            })
        );
        assert_eq!(
            scene.set_entity_parent(root, Some(grandchild)),
            Err(SceneError::HierarchyCycle { entity_id: root })
        );
        assert_eq!(scene.entity_parent(root), None);
        assert!(scene.set_entity_parent(child, Some(other)).unwrap());
        assert_eq!(scene.entity_parent(child), Some(other));
        assert!(scene.set_entity_parent(child, None).unwrap());
        assert_eq!(scene.entity_parent(child), None);
        assert!(
            !scene
                .set_entity_parent(SceneEntityId::new(), Some(root))
                .unwrap()
        );
    }

    #[test]
    fn returns_direct_children_in_creation_order() {
        let mut scene = Scene::new("Ordered Children").unwrap();
        let parent = scene
            .spawn_entity("Parent", Transform3d::identity())
            .unwrap();
        let second = scene
            .spawn_entity("Second", Transform3d::identity())
            .unwrap();
        let first = scene
            .spawn_entity("First", Transform3d::identity())
            .unwrap();
        let nested = scene
            .spawn_entity("Nested", Transform3d::identity())
            .unwrap();
        scene.set_entity_parent(second, Some(parent)).unwrap();
        scene.set_entity_parent(first, Some(parent)).unwrap();
        scene.set_entity_parent(nested, Some(first)).unwrap();
        assert_eq!(scene.entity_children(parent), vec![second, first]);
        assert_eq!(scene.entity_children(first), vec![nested]);
        assert_eq!(scene.entity_children(nested), Vec::<SceneEntityId>::new());
    }

    #[test]
    fn despawning_parent_removes_its_entire_subtree_only() {
        let mut scene = Scene::new("Subtree Despawn").unwrap();
        let root = scene.spawn_entity("Root", Transform3d::identity()).unwrap();
        let child = scene
            .spawn_entity("Child", Transform3d::identity())
            .unwrap();
        let grandchild = scene
            .spawn_entity("Grandchild", Transform3d::identity())
            .unwrap();
        let sibling = scene
            .spawn_entity("Sibling", Transform3d::identity())
            .unwrap();
        let unrelated = scene
            .spawn_entity("Unrelated", Transform3d::identity())
            .unwrap();
        scene.set_entity_parent(child, Some(root)).unwrap();
        scene.set_entity_parent(grandchild, Some(child)).unwrap();
        scene.set_entity_parent(sibling, Some(root)).unwrap();
        assert!(scene.despawn_entity(child));
        assert!(!scene.contains_entity(child));
        assert!(!scene.contains_entity(grandchild));
        assert!(scene.contains_entity(root));
        assert!(scene.contains_entity(sibling));
        assert!(scene.contains_entity(unrelated));
        assert_eq!(scene.entity_ids(), vec![root, sibling, unrelated]);
        assert!(scene.despawn_entity(root));
        assert_eq!(scene.entity_ids(), vec![unrelated]);
        assert!(!scene.despawn_entity(root));
    }

    #[test]
    fn runtime_hierarchy_survives_ron_round_trip() {
        let mut scene = Scene::new("Hierarchy Persistence").unwrap();
        let root = scene.spawn_entity("Root", Transform3d::identity()).unwrap();
        let child = scene
            .spawn_entity("Child", Transform3d::identity())
            .unwrap();
        let grandchild = scene
            .spawn_entity("Grandchild", Transform3d::identity())
            .unwrap();
        scene.set_entity_parent(child, Some(root)).unwrap();
        scene.set_entity_parent(grandchild, Some(child)).unwrap();
        let loaded = Scene::from_ron(&scene.to_ron().unwrap()).unwrap();
        assert_eq!(loaded.entity_parent(root), None);
        assert_eq!(loaded.entity_parent(child), Some(root));
        assert_eq!(loaded.entity_parent(grandchild), Some(child));
        assert_eq!(loaded.entity_children(root), vec![child]);
        assert_eq!(loaded.entity_children(child), vec![grandchild]);
    }

    #[test]
    fn world_transform_propagates_parent_and_grandparent_translation() {
        let mut scene = Scene::new("World Transform Propagation").unwrap();
        let root_transform =
            Transform3d::new([10.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let child_transform =
            Transform3d::new([0.0, 2.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let grandchild_transform =
            Transform3d::new([0.0, 0.0, 3.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let root = scene.spawn_entity("Root", root_transform).unwrap();
        let child = scene.spawn_entity("Child", child_transform).unwrap();
        let grandchild = scene
            .spawn_entity("Grandchild", grandchild_transform)
            .unwrap();
        scene.set_entity_parent(child, Some(root)).unwrap();
        scene.set_entity_parent(grandchild, Some(child)).unwrap();

        let world = scene
            .entity_world_transform(grandchild)
            .expect("live entity should have a world transform");
        assert_eq!(world[3], [10.0, 2.0, 3.0, 1.0]);

        let moved_root =
            Transform3d::new([-4.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(root, moved_root));
        let updated = scene
            .entity_world_transform(grandchild)
            .expect("world transform should reflect updated ancestors");
        assert_eq!(updated[3], [-4.0, 3.0, 3.0, 1.0]);
    }

    #[test]
    fn world_transform_preserves_shear_from_composed_rotation_and_scale() {
        let mut scene = Scene::new("World Transform Shear").unwrap();
        let parent_transform =
            Transform3d::new([0.0; 3], [0.0, 0.0, 0.0, 1.0], [2.0, 1.0, 1.0]).unwrap();
        let half_angle = std::f32::consts::FRAC_PI_8;
        let child_transform = Transform3d::new(
            [0.0; 3],
            [0.0, 0.0, half_angle.sin(), half_angle.cos()],
            [1.0; 3],
        )
        .unwrap();
        let parent = scene
            .spawn_entity("Scaled Parent", parent_transform)
            .unwrap();
        let child = scene
            .spawn_entity("Rotated Child", child_transform)
            .unwrap();
        scene.set_entity_parent(child, Some(parent)).unwrap();

        let world = scene
            .entity_world_transform(child)
            .expect("child should have a world transform");
        let first_column = [world[0][0], world[0][1], world[0][2]];
        let second_column = [world[1][0], world[1][1], world[1][2]];
        let dot = first_column[0] * second_column[0]
            + first_column[1] * second_column[1]
            + first_column[2] * second_column[2];
        assert!(dot.abs() > 0.5, "composed basis should retain shear");
    }

    #[test]
    fn world_transform_returns_none_for_missing_entities() {
        let scene = Scene::new("Missing World Transform").unwrap();
        assert!(scene.entity_world_transform(SceneEntityId::new()).is_none());
    }

    #[test]
    fn entities_manage_directional_point_and_spot_light_components() {
        use crate::{DirectionalLight, PointLight, SpotLight};

        let mut scene = Scene::new("Lights").unwrap();
        let entity = scene
            .spawn_entity("Light Source", Transform3d::identity())
            .unwrap();
        let directional = DirectionalLight::new([0.0, -1.0, 0.0], [1.0; 3], 2.0).unwrap();
        let point = PointLight::new([1.0, 0.5, 0.25], 3.0, 10.0).unwrap();
        let spot = SpotLight::new(
            [0.0, 0.0, -1.0],
            [1.0; 3],
            4.0,
            12.0,
            15.0_f32.to_radians(),
            25.0_f32.to_radians(),
        )
        .unwrap();

        assert!(scene.set_entity_directional_light(entity, Some(directional)));
        assert!(scene.set_entity_point_light(entity, Some(point)));
        assert!(scene.set_entity_spot_light(entity, Some(spot)));
        assert_eq!(scene.entity_directional_light(entity), Some(directional));
        assert_eq!(scene.entity_point_light(entity), Some(point));
        assert_eq!(scene.entity_spot_light(entity), Some(spot));

        assert!(scene.set_entity_point_light(entity, None));
        assert_eq!(scene.entity_point_light(entity), None);
        assert!(scene.despawn_entity(entity));
        assert_eq!(scene.entity_directional_light(entity), None);
    }

    #[test]
    fn document_conversion_preserves_scene_and_entity_data() {
        let scene_id = SceneId::from_uuid(Uuid::from_u128(10));
        let entity_id = SceneEntityId::from_uuid(Uuid::from_u128(20));
        let document = crate::SceneDocument::with_id(scene_id, "Persistent Scene").unwrap();
        let mut scene = Scene::from_document(&document).unwrap();
        let transform =
            Transform3d::new([3.0, 4.0, 5.0], [0.0, 0.0, 0.0, 1.0], [1.0, 2.0, 3.0]).unwrap();
        scene
            .spawn_entity_with_id(entity_id, "Prop", transform)
            .unwrap();

        let document = scene.to_document().unwrap();
        assert_eq!(document.id(), scene_id);
        assert_eq!(document.entities().len(), 1);
        assert_eq!(document.entities()[0].id(), entity_id);
        assert_eq!(document.entities()[0].name(), "Prop");
        assert_eq!(*document.entities()[0].transform(), transform);
    }

    #[test]
    fn ron_round_trip_preserves_scene_and_entity_identity() {
        let scene_id = SceneId::from_uuid(Uuid::from_u128(100));
        let entity_id = SceneEntityId::from_uuid(Uuid::from_u128(200));
        let mut scene =
            Scene::from_document(&crate::SceneDocument::with_id(scene_id, "RON Scene").unwrap())
                .unwrap();
        let transform =
            Transform3d::new([5.0, 1.0, -2.0], [0.0, 0.0, 0.0, 1.0], [1.5, 1.0, 0.5]).unwrap();
        scene
            .spawn_entity_with_id(entity_id, "Crate", transform)
            .unwrap();

        let encoded = scene.to_ron().unwrap();
        let decoded = Scene::from_ron(&encoded).unwrap();
        assert_eq!(decoded.id(), scene_id);
        assert_eq!(decoded.name(), "RON Scene");
        assert_eq!(decoded.entity_count(), 1);
        assert_eq!(decoded.entity_name(entity_id), Some("Crate"));
        assert_eq!(decoded.entity_transform(entity_id), Some(transform));
    }

    #[test]
    fn scene_preserves_asset_references_through_ron_round_trip() {
        let mut scene = Scene::new("Asset Scene").unwrap();
        let entity_id = scene
            .spawn_entity("Player", Transform3d::identity())
            .unwrap();
        let first = ResourceId::new();
        let second = ResourceId::new();
        assert!(
            scene
                .set_entity_asset_references(entity_id, &[first, second])
                .unwrap()
        );

        let encoded = scene.to_ron().unwrap();
        let decoded = Scene::from_ron(&encoded).unwrap();
        assert_eq!(
            decoded.entity_asset_references(entity_id),
            Some(&[first, second][..])
        );
    }

    #[test]
    fn scene_preserves_material_assignment_through_ron_round_trip() {
        let mut scene = Scene::new("Material Scene").unwrap();
        let entity_id = scene
            .spawn_entity("Crate", Transform3d::identity())
            .unwrap();
        let material_id = ResourceId::new();

        assert!(scene.set_entity_material_reference(entity_id, Some(material_id)));
        let decoded = Scene::from_ron(&scene.to_ron().unwrap()).unwrap();
        assert_eq!(
            decoded.entity_material_reference(entity_id),
            Some(material_id)
        );

        assert!(scene.set_entity_material_reference(entity_id, None));
        assert_eq!(scene.entity_material_reference(entity_id), None);
    }

    #[test]
    fn scene_rejects_duplicate_asset_references() {
        let mut scene = Scene::new("Duplicate References").unwrap();
        let entity_id = scene
            .spawn_entity("Player", Transform3d::identity())
            .unwrap();
        let resource_id = ResourceId::new();

        assert_eq!(
            scene.set_entity_asset_references(entity_id, &[resource_id, resource_id]),
            Err(SceneError::DuplicateAssetReference {
                entity_id,
                resource_id,
            })
        );
        assert_eq!(scene.entity_asset_references(entity_id), Some(&[][..]));
    }

    #[test]
    fn scene_round_trip_preserves_light_components() {
        use crate::{DirectionalLight, PointLight, SpotLight};

        let mut scene = Scene::new("Persistent Lighting").unwrap();
        let entity = scene.spawn_entity("Lamp", Transform3d::identity()).unwrap();
        let directional = DirectionalLight::new([0.0, -1.0, 0.0], [1.0; 3], 1.5).unwrap();
        let point = PointLight::new([1.0, 0.8, 0.6], 2.0, 15.0).unwrap();
        let spot = SpotLight::new(
            [0.0, 0.0, -1.0],
            [1.0; 3],
            3.0,
            20.0,
            10.0_f32.to_radians(),
            25.0_f32.to_radians(),
        )
        .unwrap();
        scene.set_entity_directional_light(entity, Some(directional));
        scene.set_entity_point_light(entity, Some(point));
        scene.set_entity_spot_light(entity, Some(spot));

        let decoded = Scene::from_ron(&scene.to_ron().unwrap()).unwrap();
        assert_eq!(decoded.entity_directional_light(entity), Some(directional));
        assert_eq!(decoded.entity_point_light(entity), Some(point));
        assert_eq!(decoded.entity_spot_light(entity), Some(spot));
    }

    #[test]
    fn loads_empty_scene() {
        let scene = Scene::new("Empty").unwrap();
        let decoded = Scene::from_ron(&scene.to_ron().unwrap()).unwrap();
        assert_eq!(decoded.id(), scene.id());
        assert_eq!(decoded.entity_count(), 0);
    }

    #[test]
    fn rejects_malformed_ron() {
        assert!(matches!(
            Scene::from_ron("not a scene"),
            Err(SceneLoadError::Ron(_))
        ));
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let mut document = crate::SceneDocument::new("Future").unwrap();
        document.schema_version = 999;
        let encoded = ron::ser::to_string(&document).unwrap();
        assert!(matches!(
            Scene::from_ron(&encoded),
            Err(SceneLoadError::Scene(
                SceneError::UnsupportedSchemaVersion {
                    found: 999,
                    expected: 1
                }
            ))
        ));
    }
    #[test]
    fn collider_can_be_added_replaced_removed_and_snapshotted_in_creation_order() {
        let mut scene = Scene::new("Collider Scene").unwrap();
        let first = scene
            .spawn_entity("First", Transform3d::identity())
            .unwrap();
        let second_transform =
            Transform3d::new([3.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [2.0; 3]).unwrap();
        let second = scene.spawn_entity("Second", second_transform).unwrap();
        let collider = Collider3d::new(
            Aabb3::new([-1.0; 3], [1.0; 3]).unwrap(),
            ColliderKind::Trigger,
        );

        assert!(scene.set_entity_collider(first, Some(collider)));
        assert!(scene.set_entity_collider(second, Some(collider)));
        assert_eq!(scene.entity_collider(first), Some(collider));
        let snapshots = scene.collider_snapshots();
        assert_eq!(snapshots.len(), 2);
        assert_eq!(snapshots[0].entity_id, first);
        assert_eq!(snapshots[1].entity_id, second);
        assert_eq!(snapshots[1].transform, second_transform);
        assert_eq!(snapshots[0].collider.kind(), ColliderKind::Trigger);

        assert!(scene.set_entity_collider(first, None));
        assert_eq!(scene.entity_collider(first), None);
        assert_eq!(scene.collider_snapshots().len(), 1);
        assert!(!scene.set_entity_collider(SceneEntityId::new(), Some(collider)));
    }

    #[test]
    fn collider_persists_through_scene_ron_round_trip() {
        let mut scene = Scene::new("Collider Persistence").unwrap();
        let entity = scene
            .spawn_entity("Trigger", Transform3d::identity())
            .unwrap();
        let collider = Collider3d::new(
            Aabb3::new([-0.5, -1.0, -0.5], [0.5, 1.0, 0.5]).unwrap(),
            ColliderKind::Trigger,
        );
        assert!(scene.set_entity_collider(entity, Some(collider)));

        let encoded = scene.to_ron().unwrap();
        let decoded = Scene::from_ron(&encoded).unwrap();
        assert_eq!(decoded.entity_collider(entity), Some(collider));
        assert_eq!(decoded.collider_snapshots().len(), 1);
    }
}
