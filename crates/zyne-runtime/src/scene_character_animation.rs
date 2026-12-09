//! Runtime update integration for caller-owned character movement snapshots.

use std::{collections::HashMap, fmt};

use zyne_assets::{AssetCache, ImportedAsset};
use zyne_scene::{Scene, SceneEntityId};

use crate::{
    CharacterAnimationIntegrationError, CharacterAnimationStateRegistry, CharacterMovementSnapshot,
    ImportedModelAnimationError, ImportedModelAnimationRegistry, ImportedModelBindingRegistry,
    ImportedModelPoseRegistry, apply_character_animation_state,
};

/// Errors returned while updating scene character animation state and playback.
#[derive(Debug)]
pub enum SceneCharacterAnimationError {
    /// A live state-controlled entity has no movement snapshot for this frame.
    MissingMovementSnapshot { entity_id: SceneEntityId },
    /// A state-controlled entity has no imported-model instance binding.
    MissingModelBinding { entity_id: SceneEntityId },
    /// A state-controlled entity's imported asset is not currently loaded.
    ImportedAssetNotLoaded { entity_id: SceneEntityId },
    /// Resolving or applying a state failed.
    CharacterAnimation(CharacterAnimationIntegrationError),
    /// Advancing the scene's animation controllers failed.
    Animation(ImportedModelAnimationError),
}

impl fmt::Display for SceneCharacterAnimationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "scene character animation update failed: {self:?}"
        )
    }
}

impl std::error::Error for SceneCharacterAnimationError {}

/// Borrowed runtime view that applies movement snapshots to scene character animations.
///
/// The movement snapshot map is owned by the game engine. This view only reads
/// it; it never computes movement, gravity, collision, or ground contact.
pub struct SceneCharacterAnimationData<'a> {
    scene: &'a Scene,
    bindings: &'a ImportedModelBindingRegistry,
    imported_asset_cache: &'a AssetCache<ImportedAsset>,
    animations: &'a mut ImportedModelAnimationRegistry,
    poses: &'a mut ImportedModelPoseRegistry,
    states: &'a mut CharacterAnimationStateRegistry,
    movement_snapshots: &'a HashMap<SceneEntityId, CharacterMovementSnapshot>,
}

impl<'a> SceneCharacterAnimationData<'a> {
    /// Creates a character-animation update view from engine-owned scene resources.
    #[must_use]
    pub fn new(
        scene: &'a Scene,
        bindings: &'a ImportedModelBindingRegistry,
        imported_asset_cache: &'a AssetCache<ImportedAsset>,
        animations: &'a mut ImportedModelAnimationRegistry,
        poses: &'a mut ImportedModelPoseRegistry,
        states: &'a mut CharacterAnimationStateRegistry,
        movement_snapshots: &'a HashMap<SceneEntityId, CharacterMovementSnapshot>,
    ) -> Self {
        Self {
            scene,
            bindings,
            imported_asset_cache,
            animations,
            poses,
            states,
            movement_snapshots,
        }
    }

    /// Resolves character states, switches clips, and advances all live controllers.
    ///
    /// State-controlled entities must provide a movement snapshot, an imported
    /// model binding, a loaded imported asset, and a registered animation
    /// controller/pose. Ordinary animated entities without a state entry continue
    /// to use their existing controller unchanged.
    ///
    /// The complete frame update is transactional: controller, pose, and state
    /// registries are staged independently and committed only after every
    /// state transition and playback update succeeds. Stale entries are pruned
    /// as part of that successful commit.
    ///
    /// # Errors
    ///
    /// Returns an error for missing movement/model data, invalid movement values,
    /// unavailable clips/controllers, invalid delta time, or failed pose evaluation.
    pub fn update(&mut self, delta_seconds: f32) -> Result<(), SceneCharacterAnimationError> {
        let live_entities = self.scene.entity_ids();

        // Stage every mutable animation owner so a failure for any entity or
        // during playback advancement cannot leave a partially updated frame.
        let mut staged_animations = self.animations.clone();
        let mut staged_poses = self.poses.clone();
        let mut staged_states = self.states.clone();

        for entity_id in &live_entities {
            if staged_states.get(*entity_id).is_none() {
                continue;
            }

            let movement = self.movement_snapshots.get(entity_id).copied().ok_or(
                SceneCharacterAnimationError::MissingMovementSnapshot {
                    entity_id: *entity_id,
                },
            )?;
            let binding = self.bindings.get(*entity_id).ok_or(
                SceneCharacterAnimationError::MissingModelBinding {
                    entity_id: *entity_id,
                },
            )?;
            let asset = self
                .imported_asset_cache
                .get(binding.model_resource_id())
                .ok_or(SceneCharacterAnimationError::ImportedAssetNotLoaded {
                    entity_id: *entity_id,
                })?;

            apply_character_animation_state(
                &mut staged_states,
                &mut staged_animations,
                &mut staged_poses,
                *entity_id,
                asset,
                movement,
            )
            .map_err(SceneCharacterAnimationError::CharacterAnimation)?;
        }

        let assets_by_entity = live_entities
            .iter()
            .filter_map(|entity_id| {
                staged_animations.get(*entity_id)?;
                let binding = self.bindings.get(*entity_id)?;
                let asset = self.imported_asset_cache.get(binding.model_resource_id())?;
                Some((*entity_id, asset))
            })
            .collect::<Vec<_>>();

        staged_animations
            .update_all(
                &live_entities,
                &assets_by_entity,
                &mut staged_poses,
                delta_seconds,
            )
            .map_err(SceneCharacterAnimationError::Animation)?;

        staged_states.retain_entities(&live_entities);

        *self.animations = staged_animations;
        *self.poses = staged_poses;
        *self.states = staged_states;
        Ok(())
    }
}
