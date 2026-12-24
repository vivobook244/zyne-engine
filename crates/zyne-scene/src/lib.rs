//! Scene identity and serializable document contracts for ZYNE.

mod audio;
mod lighting;
mod world;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zyne_core::ResourceId;
use zyne_math::{Aabb3, Transform3d};

pub use audio::{AudioEmitter, AudioEmitterError, AudioListener, AudioSpatialMode};
pub use lighting::{DirectionalLight, LightError, PointLight, SpotLight};
pub use world::{Scene, SceneColliderSnapshot, SceneLoadError, SceneSaveError};

const CURRENT_SCENE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SceneId(Uuid);

impl SceneId {
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    #[must_use]
    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl Default for SceneId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SceneEntityId(Uuid);

impl SceneEntityId {
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    #[must_use]
    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl Default for SceneEntityId {
    fn default() -> Self {
        Self::new()
    }
}

/// Defines whether a collider participates in solid contact or trigger overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColliderKind {
    /// Blocks compatible kinematic movement queries and reports solid contact overlaps.
    /// Rigid-body contact response is not implemented.
    Solid,
    /// Reports overlap transitions and never blocks kinematic movement queries.
    Trigger,
}

/// Defines which collision layers a collider belongs to and which it accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollisionFilter {
    layers: u32,
    mask: u32,
}

impl CollisionFilter {
    /// Creates a filter from a layer-membership bitset and an acceptance mask.
    #[must_use]
    pub const fn new(layers: u32, mask: u32) -> Self {
        Self { layers, mask }
    }

    /// Returns the layer-membership bitset.
    #[must_use]
    pub const fn layers(self) -> u32 {
        self.layers
    }

    /// Returns the acceptance mask.
    #[must_use]
    pub const fn mask(self) -> u32 {
        self.mask
    }

    /// Returns whether this filter accepts the other filter.
    #[must_use]
    pub const fn allows(self, other: Self) -> bool {
        (self.layers & other.mask) != 0
    }

    /// Returns whether both filters mutually accept one another.
    #[must_use]
    pub const fn is_compatible_with(self, other: Self) -> bool {
        self.allows(other) && other.allows(self)
    }
}

impl Default for CollisionFilter {
    fn default() -> Self {
        Self::new(0b0001, u32::MAX)
    }
}

/// A validated local-space axis-aligned collider attached to a scene entity.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Collider3d {
    local_bounds: Aabb3,
    kind: ColliderKind,
    #[serde(default)]
    collision_filter: CollisionFilter,
}

impl Collider3d {
    /// Creates a collider from local-space bounds and its interaction kind.
    ///
    /// The default filter preserves the legacy behavior where all colliders interact.
    #[must_use]
    pub const fn new(local_bounds: Aabb3, kind: ColliderKind) -> Self {
        Self {
            local_bounds,
            kind,
            collision_filter: CollisionFilter {
                layers: 0b0001,
                mask: u32::MAX,
            },
        }
    }

    /// Creates a collider with an explicit collision filter.
    #[must_use]
    pub const fn with_filter(
        local_bounds: Aabb3,
        kind: ColliderKind,
        collision_filter: CollisionFilter,
    ) -> Self {
        Self {
            local_bounds,
            kind,
            collision_filter,
        }
    }

    /// Returns the collider bounds in entity-local coordinates.
    #[must_use]
    pub const fn local_bounds(self) -> Aabb3 {
        self.local_bounds
    }

    /// Returns the collider interaction kind.
    #[must_use]
    pub const fn kind(self) -> ColliderKind {
        self.kind
    }

    /// Returns the collision layer and mask configuration.
    #[must_use]
    pub const fn collision_filter(self) -> CollisionFilter {
        self.collision_filter
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneEntityDocument {
    id: SceneEntityId,
    name: String,
    transform: Transform3d,
    #[serde(default)]
    parent: Option<SceneEntityId>,
    #[serde(default)]
    asset_references: Vec<ResourceId>,
    #[serde(default)]
    material_reference: Option<ResourceId>,
    #[serde(default)]
    directional_light: Option<DirectionalLight>,
    #[serde(default)]
    point_light: Option<PointLight>,
    #[serde(default)]
    spot_light: Option<SpotLight>,
    #[serde(default)]
    collider: Option<Collider3d>,
    #[serde(default)]
    audio_emitter: Option<AudioEmitter>,
    #[serde(default)]
    audio_listener: Option<AudioListener>,
}

impl SceneEntityDocument {
    /// Creates an entity document with a newly generated persistent ID.
    ///
    /// # Errors
    ///
    /// Returns `EmptyEntityName` when the name is blank.
    pub fn new(name: impl Into<String>, transform: Transform3d) -> Result<Self, SceneError> {
        Self::with_id(SceneEntityId::new(), name, transform)
    }

    /// Creates an entity document using an explicit persistent ID.
    ///
    /// # Errors
    ///
    /// Returns `EmptyEntityName` when the name is blank.
    pub fn with_id(
        id: SceneEntityId,
        name: impl Into<String>,
        transform: Transform3d,
    ) -> Result<Self, SceneError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(SceneError::EmptyEntityName { id });
        }
        Ok(Self {
            id,
            name,
            transform,
            parent: None,
            asset_references: Vec::new(),
            material_reference: None,
            directional_light: None,
            point_light: None,
            spot_light: None,
            collider: None,
            audio_emitter: None,
            audio_listener: None,
        })
    }

    #[must_use]
    pub const fn id(&self) -> SceneEntityId {
        self.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn transform(&self) -> &Transform3d {
        &self.transform
    }

    /// Returns the persistent parent identity, or `None` for a root entity.
    #[must_use]
    pub const fn parent(&self) -> Option<SceneEntityId> {
        self.parent
    }

    /// Sets or clears the persistent parent identity.
    ///
    /// Parent existence and hierarchy acyclicity are checked by `SceneDocument::validate`.
    pub fn set_parent(&mut self, parent: Option<SceneEntityId>) {
        self.parent = parent;
    }

    /// Returns stable asset identities referenced by this entity.
    #[must_use]
    pub fn asset_references(&self) -> &[ResourceId] {
        &self.asset_references
    }

    /// Returns the assigned material asset identity, if present.
    #[must_use]
    pub const fn material_reference(&self) -> Option<ResourceId> {
        self.material_reference
    }

    /// Assigns or clears the material asset identity.
    pub fn set_material_reference(&mut self, material: Option<ResourceId>) {
        self.material_reference = material;
    }

    /// Returns the directional light attached to this entity document.
    #[must_use]
    pub const fn directional_light(&self) -> Option<DirectionalLight> {
        self.directional_light
    }

    /// Sets or removes the directional light attached to this entity document.
    pub fn set_directional_light(&mut self, light: Option<DirectionalLight>) {
        self.directional_light = light;
    }

    /// Returns the point light attached to this entity document.
    #[must_use]
    pub const fn point_light(&self) -> Option<PointLight> {
        self.point_light
    }

    /// Sets or removes the point light attached to this entity document.
    pub fn set_point_light(&mut self, light: Option<PointLight>) {
        self.point_light = light;
    }

    /// Returns the spot light attached to this entity document.
    #[must_use]
    pub const fn spot_light(&self) -> Option<SpotLight> {
        self.spot_light
    }

    /// Sets or removes the spot light attached to this entity document.
    pub fn set_spot_light(&mut self, light: Option<SpotLight>) {
        self.spot_light = light;
    }

    /// Returns the collider attached to this entity document, if any.
    #[must_use]
    pub const fn collider(&self) -> Option<Collider3d> {
        self.collider
    }

    /// Sets or removes the collider attached to this entity document.
    pub fn set_collider(&mut self, collider: Option<Collider3d>) {
        self.collider = collider;
    }

    /// Returns the audio emitter configuration attached to this entity.
    #[must_use]
    pub const fn audio_emitter(&self) -> Option<AudioEmitter> {
        self.audio_emitter
    }

    /// Sets or removes the audio emitter configuration.
    pub fn set_audio_emitter(&mut self, emitter: Option<AudioEmitter>) {
        self.audio_emitter = emitter;
    }

    /// Returns the audio listener marker attached to this entity.
    #[must_use]
    pub const fn audio_listener(&self) -> Option<AudioListener> {
        self.audio_listener
    }

    /// Sets or removes the audio listener marker.
    pub fn set_audio_listener(&mut self, listener: Option<AudioListener>) {
        self.audio_listener = listener;
    }

    /// Adds a persistent asset reference while rejecting duplicates.
    ///
    /// # Errors
    ///
    /// Returns `DuplicateAssetReference` when the ID is already attached.
    pub fn add_asset_reference(&mut self, id: ResourceId) -> Result<(), SceneError> {
        if self.asset_references.contains(&id) {
            return Err(SceneError::DuplicateAssetReference {
                entity_id: self.id,
                resource_id: id,
            });
        }
        self.asset_references.push(id);
        Ok(())
    }

    /// Removes a persistent asset reference, returning whether it existed.
    pub fn remove_asset_reference(&mut self, id: ResourceId) -> bool {
        let Some(index) = self
            .asset_references
            .iter()
            .position(|existing| *existing == id)
        else {
            return false;
        };
        self.asset_references.remove(index);
        true
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneDocument {
    schema_version: u32,
    id: SceneId,
    name: String,
    entities: Vec<SceneEntityDocument>,
}

impl SceneDocument {
    /// Creates an empty scene document with a generated persistent ID.
    ///
    /// # Errors
    ///
    /// Returns `EmptySceneName` when the name is blank.
    pub fn new(name: impl Into<String>) -> Result<Self, SceneError> {
        Self::with_id(SceneId::new(), name)
    }

    /// Creates an empty scene document with an explicit persistent ID.
    ///
    /// # Errors
    ///
    /// Returns `EmptySceneName` when the name is blank.
    pub fn with_id(id: SceneId, name: impl Into<String>) -> Result<Self, SceneError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(SceneError::EmptySceneName);
        }
        Ok(Self {
            schema_version: CURRENT_SCENE_SCHEMA_VERSION,
            id,
            name,
            entities: Vec::new(),
        })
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
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    #[must_use]
    pub fn entities(&self) -> &[SceneEntityDocument] {
        &self.entities
    }

    /// Adds an entity document while enforcing persistent-ID uniqueness.
    ///
    /// # Errors
    ///
    /// Returns `DuplicateEntityId` when the document already contains the ID.
    pub fn add_entity(&mut self, entity: SceneEntityDocument) -> Result<(), SceneError> {
        if self
            .entities
            .iter()
            .any(|existing| existing.id == entity.id)
        {
            return Err(SceneError::DuplicateEntityId { id: entity.id });
        }
        self.entities.push(entity);
        Ok(())
    }

    /// Validates schema version, names, and persistent entity and asset identities.
    ///
    /// # Errors
    ///
    /// Returns an error when a name is blank, an entity or asset ID is duplicated,
    /// or the schema version is unsupported.
    pub fn validate(&self) -> Result<(), SceneError> {
        if self.schema_version != CURRENT_SCENE_SCHEMA_VERSION {
            return Err(SceneError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: CURRENT_SCENE_SCHEMA_VERSION,
            });
        }
        if self.name.trim().is_empty() {
            return Err(SceneError::EmptySceneName);
        }
        let mut ids = HashSet::with_capacity(self.entities.len());
        let mut parents = HashMap::with_capacity(self.entities.len());
        for entity in &self.entities {
            if entity.name.trim().is_empty() {
                return Err(SceneError::EmptyEntityName { id: entity.id });
            }
            if !ids.insert(entity.id) {
                return Err(SceneError::DuplicateEntityId { id: entity.id });
            }
            if entity
                .audio_emitter
                .is_some_and(|emitter| !emitter.is_valid())
            {
                return Err(SceneError::InvalidAudioEmitter {
                    entity_id: entity.id,
                });
            }
            parents.insert(entity.id, entity.parent);
            let mut resource_ids = HashSet::with_capacity(entity.asset_references.len());
            for resource_id in &entity.asset_references {
                if !resource_ids.insert(*resource_id) {
                    return Err(SceneError::DuplicateAssetReference {
                        entity_id: entity.id,
                        resource_id: *resource_id,
                    });
                }
            }
        }
        for (&entity_id, &parent_id) in &parents {
            if let Some(parent_id) = parent_id {
                if !parents.contains_key(&parent_id) {
                    return Err(SceneError::MissingParentEntity {
                        entity_id,
                        parent_id,
                    });
                }
                if parent_id == entity_id {
                    return Err(SceneError::HierarchyCycle { entity_id });
                }
                let mut visited = HashSet::new();
                let mut current = Some(entity_id);
                while let Some(current_id) = current {
                    if !visited.insert(current_id) {
                        return Err(SceneError::HierarchyCycle { entity_id });
                    }
                    current = parents.get(&current_id).copied().flatten();
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneError {
    EmptySceneName,
    EmptyEntityName {
        id: SceneEntityId,
    },
    DuplicateEntityId {
        id: SceneEntityId,
    },
    MissingParentEntity {
        entity_id: SceneEntityId,
        parent_id: SceneEntityId,
    },
    HierarchyCycle {
        entity_id: SceneEntityId,
    },
    DuplicateAssetReference {
        entity_id: SceneEntityId,
        resource_id: ResourceId,
    },
    InvalidAudioEmitter {
        entity_id: SceneEntityId,
    },
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySceneName => formatter.write_str("scene name must not be empty"),
            Self::EmptyEntityName { id } => {
                write!(formatter, "scene entity {id:?} name must not be empty")
            }
            Self::DuplicateEntityId { id } => {
                write!(formatter, "duplicate scene entity identity {id:?}")
            }
            Self::MissingParentEntity {
                entity_id,
                parent_id,
            } => write!(
                formatter,
                "scene entity {entity_id:?} references missing parent {parent_id:?}"
            ),
            Self::HierarchyCycle { entity_id } => {
                write!(
                    formatter,
                    "scene hierarchy contains a cycle involving {entity_id:?}"
                )
            }
            Self::DuplicateAssetReference {
                entity_id,
                resource_id,
            } => write!(
                formatter,
                "scene entity {entity_id:?} contains duplicate asset reference {resource_id}"
            ),
            Self::InvalidAudioEmitter { entity_id } => {
                write!(
                    formatter,
                    "scene entity {entity_id:?} has invalid audio emitter settings"
                )
            }
            Self::UnsupportedSchemaVersion { found, expected } => write!(
                formatter,
                "unsupported scene schema version {found}; expected {expected}"
            ),
        }
    }
}

impl std::error::Error for SceneError {}

#[cfg(test)]
mod tests {
    use super::{
        AudioEmitter, AudioListener, AudioSpatialMode, Collider3d, ColliderKind, CollisionFilter,
        DirectionalLight, PointLight, SceneDocument, SceneEntityDocument, SceneEntityId,
        SceneError, SceneId, SpotLight,
    };
    use serde::Serialize;
    use uuid::Uuid;
    use zyne_core::ResourceId;
    use zyne_math::{Aabb3, Transform3d};

    #[test]
    fn creates_empty_scene_with_stable_identity_and_schema_version() {
        let scene = SceneDocument::new("Main Level").expect("scene name should be valid");
        assert_eq!(scene.name(), "Main Level");
        assert_eq!(scene.schema_version(), 1);
        assert_eq!(scene.entities(), []);
        assert_eq!(scene.validate(), Ok(()));
    }

    #[test]
    fn accepts_multiple_entities_with_distinct_ids_and_transforms() {
        let mut scene = SceneDocument::new("Main Level").expect("scene should be valid");
        let first = SceneEntityDocument::new("Player", Transform3d::identity()).unwrap();
        let second = SceneEntityDocument::new(
            "Prop",
            Transform3d::new([2.0, 0.0, 4.0], [0.0, 0.0, 0.0, 1.0], [2.0; 3]).unwrap(),
        )
        .unwrap();
        scene.add_entity(first).unwrap();
        scene.add_entity(second).unwrap();
        assert_eq!(scene.entities().len(), 2);
        assert_ne!(scene.entities()[0].id(), scene.entities()[1].id());
        assert_eq!(scene.validate(), Ok(()));
    }

    #[test]
    fn audio_components_round_trip_through_ron() {
        let mut entity = SceneEntityDocument::new("Audio Entity", Transform3d::identity()).unwrap();
        let emitter = AudioEmitter::with_settings(
            ResourceId::new(),
            true,
            0.65,
            true,
            AudioSpatialMode::ThreeDimensional,
            2.0,
            80.0,
        )
        .unwrap();
        let listener = AudioListener::new(10);
        entity.set_audio_emitter(Some(emitter));
        entity.set_audio_listener(Some(listener));

        let encoded = ron::ser::to_string(&entity).unwrap();
        let decoded: SceneEntityDocument = ron::de::from_str(&encoded).unwrap();

        assert_eq!(decoded.audio_emitter(), Some(emitter));
        assert_eq!(decoded.audio_listener(), Some(listener));
    }

    #[test]
    fn legacy_scene_entity_ron_without_audio_fields_remains_loadable() {
        #[derive(Serialize)]
        struct LegacyEntity {
            id: SceneEntityId,
            name: String,
            transform: Transform3d,
        }

        let legacy = LegacyEntity {
            id: SceneEntityId::from_uuid(Uuid::from_u128(7)),
            name: "Legacy Entity".to_owned(),
            transform: Transform3d::identity(),
        };
        let encoded = ron::ser::to_string(&legacy).unwrap();
        let decoded: SceneEntityDocument = ron::de::from_str(&encoded).unwrap();

        assert_eq!(decoded.audio_emitter(), None);
        assert_eq!(decoded.audio_listener(), None);
    }

    #[test]
    fn scene_document_rejects_invalid_audio_emitter_settings() {
        let mut scene = SceneDocument::new("Invalid Audio").unwrap();
        let mut entity = SceneEntityDocument::new("Emitter", Transform3d::identity()).unwrap();
        entity.audio_emitter = Some(AudioEmitter {
            clip: ResourceId::new(),
            enabled: true,
            gain: f32::NAN,
            looping: false,
            spatial_mode: AudioSpatialMode::ThreeDimensional,
            reference_distance: 1.0,
            max_distance: 10.0,
        });
        scene.add_entity(entity).unwrap();

        assert!(matches!(
            scene.validate(),
            Err(SceneError::InvalidAudioEmitter { .. })
        ));
    }

    #[test]
    fn entity_document_preserves_all_light_components_in_ron() {
        let mut entity = SceneEntityDocument::new("Light Entity", Transform3d::identity()).unwrap();
        let directional = DirectionalLight::new([0.0, -1.0, 0.0], [1.0; 3], 2.0).unwrap();
        let point = PointLight::new([1.0, 0.5, 0.25], 3.0, 12.0).unwrap();
        let spot = SpotLight::new(
            [0.0, 0.0, -1.0],
            [1.0; 3],
            4.0,
            20.0,
            15.0_f32.to_radians(),
            30.0_f32.to_radians(),
        )
        .unwrap();
        let material_id = ResourceId::new();
        entity.set_material_reference(Some(material_id));
        entity.set_directional_light(Some(directional));
        entity.set_point_light(Some(point));
        entity.set_spot_light(Some(spot));
        let collider = Collider3d::with_filter(
            Aabb3::new([-0.5; 3], [0.5; 3]).unwrap(),
            ColliderKind::Trigger,
            CollisionFilter::new(0b0100, 0b0010),
        );
        entity.set_collider(Some(collider));

        let encoded = ron::ser::to_string(&entity).unwrap();
        let decoded: SceneEntityDocument = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded.material_reference(), Some(material_id));
        assert_eq!(decoded.directional_light(), Some(directional));
        assert_eq!(decoded.point_light(), Some(point));
        assert_eq!(decoded.spot_light(), Some(spot));
        assert_eq!(decoded.collider(), Some(collider));
    }

    #[test]
    fn collision_filter_defaults_preserve_legacy_all_to_all_behavior() {
        let filter = CollisionFilter::default();
        assert_eq!(filter.layers(), 0b0001);
        assert_eq!(filter.mask(), u32::MAX);
        assert!(filter.is_compatible_with(CollisionFilter::new(0b1000, 0b0001)));
        let collider = Collider3d::new(
            Aabb3::new([-0.5; 3], [0.5; 3]).unwrap(),
            ColliderKind::Solid,
        );
        assert_eq!(collider.collision_filter(), filter);
    }

    #[test]
    fn legacy_collider_ron_without_filter_uses_compatibility_default() {
        #[derive(Serialize)]
        struct LegacyCollider {
            local_bounds: Aabb3,
            kind: ColliderKind,
        }

        let legacy = LegacyCollider {
            local_bounds: Aabb3::new([-0.5; 3], [0.5; 3]).unwrap(),
            kind: ColliderKind::Trigger,
        };
        let encoded = ron::ser::to_string(&legacy).unwrap();
        let decoded: Collider3d = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded.kind(), ColliderKind::Trigger);
        assert_eq!(decoded.collision_filter(), CollisionFilter::default());
    }

    #[test]
    fn rejects_duplicate_entity_ids() {
        let mut scene = SceneDocument::new("Main Level").unwrap();
        let id = SceneEntityId::new();
        let first = SceneEntityDocument::with_id(id, "First", Transform3d::identity()).unwrap();
        let second = SceneEntityDocument::with_id(id, "Second", Transform3d::identity()).unwrap();
        scene.add_entity(first).unwrap();
        assert_eq!(
            scene.add_entity(second),
            Err(SceneError::DuplicateEntityId { id })
        );
    }

    #[test]
    fn rejects_blank_scene_and_entity_names() {
        assert_eq!(SceneDocument::new("   "), Err(SceneError::EmptySceneName));
        let id = SceneEntityId::from_uuid(Uuid::nil());
        assert_eq!(
            SceneEntityDocument::with_id(id, "  ", Transform3d::identity()),
            Err(SceneError::EmptyEntityName { id })
        );
    }

    #[test]
    fn validates_parent_references_and_rejects_missing_parents() {
        let mut scene = SceneDocument::new("Hierarchy").unwrap();
        let child_id = SceneEntityId::from_uuid(Uuid::from_u128(2));
        let missing_id = SceneEntityId::from_uuid(Uuid::from_u128(99));
        let mut child =
            SceneEntityDocument::with_id(child_id, "Child", Transform3d::identity()).unwrap();
        child.set_parent(Some(missing_id));
        scene.add_entity(child).unwrap();
        assert_eq!(
            scene.validate(),
            Err(SceneError::MissingParentEntity {
                entity_id: child_id,
                parent_id: missing_id,
            })
        );
    }

    #[test]
    fn rejects_self_parenting_and_hierarchy_cycles() {
        let first_id = SceneEntityId::from_uuid(Uuid::from_u128(1));
        let second_id = SceneEntityId::from_uuid(Uuid::from_u128(2));
        let mut self_parent = SceneDocument::new("Self Parent").unwrap();
        let mut entity =
            SceneEntityDocument::with_id(first_id, "Self", Transform3d::identity()).unwrap();
        entity.set_parent(Some(first_id));
        self_parent.add_entity(entity).unwrap();
        assert_eq!(
            self_parent.validate(),
            Err(SceneError::HierarchyCycle {
                entity_id: first_id
            })
        );

        let mut cyclic = SceneDocument::new("Cycle").unwrap();
        let mut first =
            SceneEntityDocument::with_id(first_id, "First", Transform3d::identity()).unwrap();
        first.set_parent(Some(second_id));
        let mut second =
            SceneEntityDocument::with_id(second_id, "Second", Transform3d::identity()).unwrap();
        second.set_parent(Some(first_id));
        cyclic.add_entity(first).unwrap();
        cyclic.add_entity(second).unwrap();
        assert!(matches!(
            cyclic.validate(),
            Err(SceneError::HierarchyCycle { .. })
        ));
    }

    #[test]
    fn preserves_parent_identity_through_ron_round_trip() {
        let parent_id = SceneEntityId::from_uuid(Uuid::from_u128(10));
        let child_id = SceneEntityId::from_uuid(Uuid::from_u128(20));
        let mut scene = SceneDocument::new("Hierarchy Round Trip").unwrap();
        let parent =
            SceneEntityDocument::with_id(parent_id, "Parent", Transform3d::identity()).unwrap();
        let mut child =
            SceneEntityDocument::with_id(child_id, "Child", Transform3d::identity()).unwrap();
        child.set_parent(Some(parent_id));
        scene.add_entity(parent).unwrap();
        scene.add_entity(child).unwrap();
        let encoded = ron::ser::to_string(&scene).unwrap();
        let decoded: SceneDocument = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded.entities()[1].parent(), Some(parent_id));
        assert_eq!(decoded.validate(), Ok(()));
    }

    #[test]
    fn entity_asset_references_are_unique_and_removable() {
        let mut entity = SceneEntityDocument::new("Player", Transform3d::identity()).unwrap();
        let resource_id = ResourceId::new();
        entity.add_asset_reference(resource_id).unwrap();
        assert_eq!(entity.asset_references(), &[resource_id]);
        assert_eq!(
            entity.add_asset_reference(resource_id),
            Err(SceneError::DuplicateAssetReference {
                entity_id: entity.id(),
                resource_id,
            })
        );
        assert!(entity.remove_asset_reference(resource_id));
        assert!(!entity.remove_asset_reference(resource_id));
        assert_eq!(entity.asset_references(), []);
    }

    #[test]
    fn scene_document_round_trips_persistent_asset_references() {
        let mut scene = SceneDocument::new("Asset References").unwrap();
        let mut entity = SceneEntityDocument::new("Player", Transform3d::identity()).unwrap();
        let resource_id = ResourceId::new();
        entity.add_asset_reference(resource_id).unwrap();
        entity.add_asset_reference(ResourceId::new()).unwrap();
        scene.add_entity(entity).unwrap();

        let encoded = ron::ser::to_string(&scene).unwrap();
        let decoded: SceneDocument = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded, scene);
        assert_eq!(decoded.entities()[0].asset_references().len(), 2);
        assert_eq!(decoded.validate(), Ok(()));
    }

    #[test]
    fn legacy_scene_documents_without_asset_references_remain_loadable() {
        #[derive(Serialize)]
        struct LegacySceneDocument {
            schema_version: u32,
            id: SceneId,
            name: String,
            entities: Vec<LegacySceneEntityDocument>,
        }

        #[derive(Serialize)]
        struct LegacySceneEntityDocument {
            id: SceneEntityId,
            name: String,
            transform: Transform3d,
        }

        let source = LegacySceneDocument {
            schema_version: 1,
            id: SceneId::from_uuid(Uuid::from_u128(1)),
            name: "Legacy".to_owned(),
            entities: vec![LegacySceneEntityDocument {
                id: SceneEntityId::from_uuid(Uuid::from_u128(2)),
                name: "Player".to_owned(),
                transform: Transform3d::identity(),
            }],
        };
        let encoded = ron::ser::to_string(&source).unwrap();
        let decoded: SceneDocument = ron::de::from_str(&encoded).unwrap();
        assert_eq!(decoded.entities()[0].asset_references(), []);
        assert_eq!(decoded.validate(), Ok(()));
    }

    #[test]
    fn document_round_trips_through_serde_format_for_contract_testing() {
        let mut scene = SceneDocument::new("Round Trip").unwrap();
        scene
            .add_entity(SceneEntityDocument::new("Camera Marker", Transform3d::identity()).unwrap())
            .unwrap();
        let encoded = toml::to_string(&scene).unwrap();
        let decoded: SceneDocument = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, scene);
        assert_eq!(decoded.validate(), Ok(()));
    }

    #[test]
    fn deserialization_rejects_invalid_transform_rotation() {
        let mut scene = SceneDocument::new("Invalid Transform").unwrap();
        scene
            .add_entity(SceneEntityDocument::new("Object", Transform3d::identity()).unwrap())
            .unwrap();
        let encoded = toml::to_string(&scene).unwrap();
        let invalid = encoded.replace(
            "rotation = [0.0, 0.0, 0.0, 1.0]",
            "rotation = [0.0, 0.0, 0.0, 0.0]",
        );
        assert_ne!(invalid, encoded);
        assert!(toml::from_str::<SceneDocument>(&invalid).is_err());
    }
}
