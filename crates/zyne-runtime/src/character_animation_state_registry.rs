//! Per-entity configuration and state ownership for character animation.

use std::collections::{HashMap, HashSet};
use std::fmt;

use zyne_assets::ImportedAsset;
use zyne_scene::SceneEntityId;

use crate::{
    CharacterAnimationState, CharacterAnimationStateConfig, CharacterAnimationStateError,
    CharacterMovementSnapshot, resolve_character_animation_state,
};

/// Explicit source animation indices for every supported character state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterAnimationClipSet {
    idle: usize,
    walk: usize,
    run: usize,
    jump: usize,
    fall: usize,
}

impl CharacterAnimationClipSet {
    /// Creates a complete state-to-clip mapping using source animation indices.
    #[must_use]
    pub const fn new(idle: usize, walk: usize, run: usize, jump: usize, fall: usize) -> Self {
        Self {
            idle,
            walk,
            run,
            jump,
            fall,
        }
    }

    /// Returns the source animation index assigned to a state.
    #[must_use]
    pub const fn animation_index(self, state: CharacterAnimationState) -> usize {
        match state {
            CharacterAnimationState::Idle => self.idle,
            CharacterAnimationState::Walk => self.walk,
            CharacterAnimationState::Run => self.run,
            CharacterAnimationState::Jump => self.jump,
            CharacterAnimationState::Fall => self.fall,
        }
    }
}

/// Errors returned while registering or resolving per-entity character states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterAnimationStateRegistryError {
    /// The entity already has a character state entry.
    EntityAlreadyRegistered { entity_id: SceneEntityId },
    /// The entity has no character state entry.
    EntityNotRegistered { entity_id: SceneEntityId },
    /// A configured source animation index is absent from the imported asset.
    AnimationNotFound { animation_index: usize },
    /// Movement input validation failed.
    State(CharacterAnimationStateError),
}

impl fmt::Display for CharacterAnimationStateRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "character animation state registry failed: {self:?}"
        )
    }
}

impl std::error::Error for CharacterAnimationStateRegistryError {}

/// The immutable configuration and last committed state for one entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterAnimationStateEntry {
    config: CharacterAnimationStateConfig,
    clips: CharacterAnimationClipSet,
    active_state: Option<CharacterAnimationState>,
}

impl CharacterAnimationStateEntry {
    /// Returns the validated movement thresholds for this entity.
    #[must_use]
    pub const fn config(&self) -> CharacterAnimationStateConfig {
        self.config
    }

    /// Returns the entity's complete explicit state-to-clip mapping.
    #[must_use]
    pub const fn clips(&self) -> CharacterAnimationClipSet {
        self.clips
    }

    /// Returns the last state committed by the owning animation integration.
    #[must_use]
    pub const fn active_state(&self) -> Option<CharacterAnimationState> {
        self.active_state
    }
}

/// Independent character animation state entries keyed by scene entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterAnimationStateRegistry {
    by_entity: HashMap<SceneEntityId, CharacterAnimationStateEntry>,
}

impl CharacterAnimationStateRegistry {
    /// Creates an empty per-entity character animation state registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an entity after validating every configured source clip.
    ///
    /// All five states must map to an animation present in the supplied asset.
    /// Registration does not create or modify an animation controller or pose.
    ///
    /// # Errors
    ///
    /// Returns an error for duplicate entities or any source clip index absent
    /// from the imported asset. The registry is unchanged on failure.
    pub fn register(
        &mut self,
        entity_id: SceneEntityId,
        asset: &ImportedAsset,
        config: CharacterAnimationStateConfig,
        clips: CharacterAnimationClipSet,
    ) -> Result<(), CharacterAnimationStateRegistryError> {
        if self.by_entity.contains_key(&entity_id) {
            return Err(
                CharacterAnimationStateRegistryError::EntityAlreadyRegistered { entity_id },
            );
        }

        let available: HashSet<_> = asset
            .animations
            .iter()
            .map(|animation| animation.index)
            .collect();
        for state in [
            CharacterAnimationState::Idle,
            CharacterAnimationState::Walk,
            CharacterAnimationState::Run,
            CharacterAnimationState::Jump,
            CharacterAnimationState::Fall,
        ] {
            let animation_index = clips.animation_index(state);
            if !available.contains(&animation_index) {
                return Err(CharacterAnimationStateRegistryError::AnimationNotFound {
                    animation_index,
                });
            }
        }

        self.by_entity.insert(
            entity_id,
            CharacterAnimationStateEntry {
                config,
                clips,
                active_state: None,
            },
        );
        Ok(())
    }

    /// Returns an entity's state entry.
    #[must_use]
    pub fn get(&self, entity_id: SceneEntityId) -> Option<&CharacterAnimationStateEntry> {
        self.by_entity.get(&entity_id)
    }

    /// Resolves a target state without mutating the last committed state.
    ///
    /// The caller can switch the animation controller first, then call
    /// [`commit_state`] only after clip and pose evaluation succeed.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity is not registered or movement input is
    /// invalid. The entry remains unchanged on failure.
    pub fn resolve(
        &self,
        entity_id: SceneEntityId,
        movement: CharacterMovementSnapshot,
    ) -> Result<CharacterAnimationState, CharacterAnimationStateRegistryError> {
        let entry = self
            .by_entity
            .get(&entity_id)
            .ok_or(CharacterAnimationStateRegistryError::EntityNotRegistered { entity_id })?;
        resolve_character_animation_state(movement, entry.config)
            .map_err(CharacterAnimationStateRegistryError::State)
    }

    /// Commits a state after the caller has completed its corresponding clip switch.
    ///
    /// This method does not control playback or evaluate poses.
    ///
    /// # Errors
    ///
    /// Returns an error when the entity is not registered.
    pub fn commit_state(
        &mut self,
        entity_id: SceneEntityId,
        state: CharacterAnimationState,
    ) -> Result<(), CharacterAnimationStateRegistryError> {
        let entry = self
            .by_entity
            .get_mut(&entity_id)
            .ok_or(CharacterAnimationStateRegistryError::EntityNotRegistered { entity_id })?;
        entry.active_state = Some(state);
        Ok(())
    }

    /// Removes and returns an entity's state entry.
    pub fn remove(&mut self, entity_id: SceneEntityId) -> Option<CharacterAnimationStateEntry> {
        self.by_entity.remove(&entity_id)
    }

    /// Removes entries for entities that are no longer live in the scene.
    pub fn retain_entities(&mut self, live_entities: &[SceneEntityId]) {
        let live: HashSet<_> = live_entities.iter().copied().collect();
        self.by_entity
            .retain(|entity_id, _| live.contains(entity_id));
    }

    /// Returns the number of registered character state entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_entity.len()
    }

    /// Returns whether no character state entries are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use zyne_assets::{ImportedAnimation, ImportedAsset};
    use zyne_scene::SceneEntityId;

    use super::{
        CharacterAnimationClipSet, CharacterAnimationStateRegistry,
        CharacterAnimationStateRegistryError,
    };
    use crate::{
        CharacterAnimationState, CharacterAnimationStateConfig, CharacterMovementSnapshot,
    };

    fn asset() -> ImportedAsset {
        ImportedAsset {
            animations: (0..5)
                .map(|index| ImportedAnimation {
                    index,
                    name: Some(format!("Clip {index}")),
                    channels: Vec::new(),
                })
                .collect(),
            ..ImportedAsset::default()
        }
    }

    fn clips() -> CharacterAnimationClipSet {
        CharacterAnimationClipSet::new(0, 1, 2, 3, 4)
    }

    fn movement(horizontal_speed: f32) -> CharacterMovementSnapshot {
        CharacterMovementSnapshot {
            horizontal_speed,
            grounded: true,
            vertical_velocity: 0.0,
            jump_requested: false,
        }
    }

    #[test]
    fn registers_complete_explicit_mapping_and_starts_without_active_state() {
        let entity = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        registry
            .register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips(),
            )
            .unwrap();

        let entry = registry.get(entity).unwrap();
        assert_eq!(entry.active_state(), None);
        assert_eq!(
            entry.clips().animation_index(CharacterAnimationState::Idle),
            0
        );
        assert_eq!(
            entry.clips().animation_index(CharacterAnimationState::Walk),
            1
        );
        assert_eq!(
            entry.clips().animation_index(CharacterAnimationState::Run),
            2
        );
        assert_eq!(
            entry.clips().animation_index(CharacterAnimationState::Jump),
            3
        );
        assert_eq!(
            entry.clips().animation_index(CharacterAnimationState::Fall),
            4
        );
    }

    #[test]
    fn rejects_missing_mapping_without_registering_entity() {
        let entity = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        let incomplete = CharacterAnimationClipSet::new(0, 1, 2, 3, 99);

        assert_eq!(
            registry.register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                incomplete
            ),
            Err(CharacterAnimationStateRegistryError::AnimationNotFound {
                animation_index: 99
            })
        );
        assert!(registry.is_empty());
    }

    #[test]
    fn rejects_duplicate_entity_without_replacing_existing_entry() {
        let entity = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        registry
            .register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips(),
            )
            .unwrap();

        assert_eq!(
            registry.register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips()
            ),
            Err(
                CharacterAnimationStateRegistryError::EntityAlreadyRegistered { entity_id: entity }
            )
        );
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.get(entity).unwrap().clips(), clips());
    }

    #[test]
    fn resolves_without_committing_until_explicitly_requested() {
        let entity = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        registry
            .register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips(),
            )
            .unwrap();

        assert_eq!(
            registry.resolve(entity, movement(4.0)),
            Ok(CharacterAnimationState::Run)
        );
        assert_eq!(registry.get(entity).unwrap().active_state(), None);

        registry
            .commit_state(entity, CharacterAnimationState::Run)
            .unwrap();
        assert_eq!(
            registry.get(entity).unwrap().active_state(),
            Some(CharacterAnimationState::Run)
        );
    }

    #[test]
    fn invalid_movement_preserves_last_committed_state() {
        let entity = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        registry
            .register(
                entity,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips(),
            )
            .unwrap();
        registry
            .commit_state(entity, CharacterAnimationState::Walk)
            .unwrap();

        assert!(matches!(
            registry.resolve(entity, movement(f32::NAN)),
            Err(CharacterAnimationStateRegistryError::State(_))
        ));
        assert_eq!(
            registry.get(entity).unwrap().active_state(),
            Some(CharacterAnimationState::Walk)
        );
    }

    #[test]
    fn entities_keep_independent_configs_mappings_and_active_states() {
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        registry
            .register(
                first,
                &asset(),
                CharacterAnimationStateConfig::default(),
                clips(),
            )
            .unwrap();
        registry
            .register(
                second,
                &asset(),
                CharacterAnimationStateConfig::new(0.5, 5.0).unwrap(),
                CharacterAnimationClipSet::new(4, 3, 2, 1, 0),
            )
            .unwrap();

        registry
            .commit_state(first, CharacterAnimationState::Walk)
            .unwrap();
        registry
            .commit_state(second, CharacterAnimationState::Run)
            .unwrap();

        assert_eq!(
            registry.get(first).unwrap().active_state(),
            Some(CharacterAnimationState::Walk)
        );
        assert_eq!(
            registry.get(second).unwrap().active_state(),
            Some(CharacterAnimationState::Run)
        );
        assert_eq!(
            registry
                .get(second)
                .unwrap()
                .clips()
                .animation_index(CharacterAnimationState::Idle),
            4
        );
    }

    #[test]
    fn removes_and_prunes_only_unregistered_entities() {
        let first = SceneEntityId::new();
        let second = SceneEntityId::new();
        let mut registry = CharacterAnimationStateRegistry::new();
        for entity in [first, second] {
            registry
                .register(
                    entity,
                    &asset(),
                    CharacterAnimationStateConfig::default(),
                    clips(),
                )
                .unwrap();
        }

        registry.retain_entities(&[first]);
        assert!(registry.get(second).is_none());
        assert!(registry.get(first).is_some());
        assert_eq!(registry.remove(first).unwrap().active_state(), None);
        assert!(registry.is_empty());
    }

    #[test]
    fn rejects_operations_for_unregistered_entities() {
        let entity = SceneEntityId::new();
        let registry = CharacterAnimationStateRegistry::new();
        assert_eq!(
            registry.resolve(entity, movement(0.0)),
            Err(CharacterAnimationStateRegistryError::EntityNotRegistered { entity_id: entity })
        );
    }
}
