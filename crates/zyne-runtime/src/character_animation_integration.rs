//! Transactional integration between character state resolution and clip playback.

use std::fmt;

use zyne_assets::ImportedAsset;
use zyne_scene::SceneEntityId;

use crate::{
    CharacterAnimationState, CharacterAnimationStateRegistry, CharacterAnimationStateRegistryError,
    CharacterMovementSnapshot, ImportedModelAnimationError, ImportedModelAnimationRegistry,
    ImportedModelPoseRegistry,
};

/// Errors returned while applying a resolved character animation state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CharacterAnimationIntegrationError {
    /// State resolution or state commitment failed.
    StateRegistry(CharacterAnimationStateRegistryError),
    /// The requested clip switch or initial pose evaluation failed.
    Animation(ImportedModelAnimationError),
}

impl fmt::Display for CharacterAnimationIntegrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "character animation integration failed: {self:?}"
        )
    }
}

impl std::error::Error for CharacterAnimationIntegrationError {}

/// Resolves and applies one entity's character animation state.
///
/// The controller is switched only when the resolved state requires a
/// different source clip. A successful clip switch evaluates from bind pose;
/// the state registry is committed only after that operation succeeds.
/// Repeated updates for the same state preserve the existing playback clock.
///
/// # Errors
///
/// Returns an error when the entity is not registered, movement input is
/// invalid, its controller is missing, the selected clip is unavailable, or
/// pose evaluation fails. Failed resolution or clip switching leaves the
/// previously committed state, controller, and pose unchanged.
pub fn apply_character_animation_state(
    states: &mut CharacterAnimationStateRegistry,
    animations: &mut ImportedModelAnimationRegistry,
    poses: &mut ImportedModelPoseRegistry,
    entity_id: SceneEntityId,
    asset: &ImportedAsset,
    movement: CharacterMovementSnapshot,
) -> Result<CharacterAnimationState, CharacterAnimationIntegrationError> {
    let target_state = states
        .resolve(entity_id, movement)
        .map_err(CharacterAnimationIntegrationError::StateRegistry)?;
    let entry = states
        .get(entity_id)
        .ok_or(CharacterAnimationIntegrationError::StateRegistry(
            CharacterAnimationStateRegistryError::EntityNotRegistered { entity_id },
        ))?;
    let target_animation = entry.clips().animation_index(target_state);

    let state_changed = entry.active_state() != Some(target_state);
    let needs_switch = match animations.get(entity_id) {
        Some(controller) => controller.animation_index() != target_animation,
        None => true,
    };

    if needs_switch {
        animations
            .switch_clip_with_transition(entity_id, asset, poses, target_animation, 0.18)
            .map_err(CharacterAnimationIntegrationError::Animation)?;
    }

    // Character state transitions represent active movement, so the newly
    // selected clip must begin playing. Repeated updates for the same state
    // intentionally preserve an explicit pause from the owning application.
    if state_changed || needs_switch {
        animations
            .set_looping(entity_id, target_state != CharacterAnimationState::Fall)
            .map_err(CharacterAnimationIntegrationError::Animation)?;
        animations
            .play(entity_id)
            .map_err(CharacterAnimationIntegrationError::Animation)?;
    }

    states
        .commit_state(entity_id, target_state)
        .map_err(CharacterAnimationIntegrationError::StateRegistry)?;

    Ok(target_state)
}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AnimationInterpolation, AnimationTargetPath, ImportedAnimation, ImportedAnimationChannel,
        ImportedAnimationOutputs, ImportedAsset, ImportedNode, ImportedVector3Keyframe,
    };
    use zyne_scene::SceneEntityId;

    use super::{CharacterAnimationIntegrationError, apply_character_animation_state};
    use crate::{
        CharacterAnimationClipSet, CharacterAnimationState, CharacterAnimationStateConfig,
        CharacterAnimationStateRegistry, CharacterMovementSnapshot, ImportedModelAnimationRegistry,
        ImportedModelPoseRegistry,
    };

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

    fn translation_channel(target_node_index: usize) -> ImportedAnimationChannel {
        ImportedAnimationChannel {
            index: 0,
            sampler_index: 0,
            target_node_index,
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
                    value: [1.0, 0.0, 0.0],
                    out_tangent: None,
                },
            ]),
        }
    }

    fn asset_with_valid_clips() -> ImportedAsset {
        ImportedAsset {
            nodes: vec![identity_node()],
            animations: (0..5)
                .map(|index| ImportedAnimation {
                    index,
                    name: Some(format!("Clip {index}")),
                    channels: vec![translation_channel(0)],
                })
                .collect(),
            ..ImportedAsset::default()
        }
    }

    fn register(
        entity: SceneEntityId,
        asset: &ImportedAsset,
    ) -> (
        CharacterAnimationStateRegistry,
        ImportedModelAnimationRegistry,
        ImportedModelPoseRegistry,
    ) {
        let mut states = CharacterAnimationStateRegistry::new();
        states
            .register(
                entity,
                asset,
                CharacterAnimationStateConfig::default(),
                CharacterAnimationClipSet::new(0, 1, 2, 3, 4),
            )
            .unwrap();

        let mut poses = ImportedModelPoseRegistry::new();
        poses.register_bind_pose(entity, asset).unwrap();
        let mut animations = ImportedModelAnimationRegistry::new();
        animations.register(entity, asset, 0, &mut poses).unwrap();
        (states, animations, poses)
    }

    fn movement(speed: f32, grounded: bool, vertical_velocity: f32) -> CharacterMovementSnapshot {
        CharacterMovementSnapshot {
            horizontal_speed: speed,
            grounded,
            vertical_velocity,
            jump_requested: false,
        }
    }

    #[test]
    fn state_changes_switch_the_explicit_clip_and_commit_after_success() {
        let asset = asset_with_valid_clips();
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);

        assert_eq!(
            apply_character_animation_state(
                &mut states,
                &mut animations,
                &mut poses,
                entity,
                &asset,
                movement(0.0, true, 0.0),
            ),
            Ok(CharacterAnimationState::Idle)
        );
        assert_eq!(
            states.get(entity).unwrap().active_state(),
            Some(CharacterAnimationState::Idle)
        );
        assert_eq!(animations.get(entity).unwrap().animation_index(), 0);
        assert!(animations.get(entity).unwrap().playback().is_playing());

        assert_eq!(
            apply_character_animation_state(
                &mut states,
                &mut animations,
                &mut poses,
                entity,
                &asset,
                movement(1.0, true, 0.0),
            ),
            Ok(CharacterAnimationState::Walk)
        );
        assert_eq!(
            states.get(entity).unwrap().active_state(),
            Some(CharacterAnimationState::Walk)
        );
        assert_eq!(animations.get(entity).unwrap().animation_index(), 1);
        assert!(animations.get(entity).unwrap().playback().is_playing());
        assert_eq!(
            animations.get(entity).unwrap().playback().time_seconds(),
            0.0
        );
    }

    #[test]
    fn jump_and_locomotion_loop_while_fall_is_a_one_shot() {
        let asset = asset_with_valid_clips();
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);

        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(0.0, true, 0.0),
        )
        .unwrap();
        assert!(animations.get(entity).unwrap().playback().is_looping());

        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(0.0, false, 2.0),
        )
        .unwrap();
        assert!(animations.get(entity).unwrap().playback().is_looping());

        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(0.0, false, -1.0),
        )
        .unwrap();
        assert!(!animations.get(entity).unwrap().playback().is_looping());
    }

    #[test]
    fn repeated_state_preserves_playback_without_restarting_the_clip() {
        let asset = asset_with_valid_clips();
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);

        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(1.0, true, 0.0),
        )
        .unwrap();
        assert!(animations.get(entity).unwrap().playback().is_playing());
        animations.update(entity, &asset, &mut poses, 0.25).unwrap();
        let playback_before = *animations.get(entity).unwrap().playback();

        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(1.5, true, 0.0),
        )
        .unwrap();

        assert_eq!(*animations.get(entity).unwrap().playback(), playback_before);

        // An explicit application pause must survive repeated updates while
        // the resolved character state remains unchanged.
        animations.pause(entity).unwrap();
        let paused_playback = *animations.get(entity).unwrap().playback();
        apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(1.5, true, 0.0),
        )
        .unwrap();

        assert_eq!(*animations.get(entity).unwrap().playback(), paused_playback);
        assert!(!animations.get(entity).unwrap().playback().is_playing());
    }

    #[test]
    fn failed_pose_evaluation_preserves_state_controller_and_pose() {
        let mut asset = asset_with_valid_clips();
        asset.animations[1].channels[0].target_node_index = 9;
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);
        let controller_before = *animations.get(entity).unwrap();
        let pose_before = poses.get(entity).unwrap().clone();

        let result = apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(1.0, true, 0.0),
        );

        assert!(matches!(
            result,
            Err(CharacterAnimationIntegrationError::Animation(_))
        ));
        assert_eq!(states.get(entity).unwrap().active_state(), None);
        assert_eq!(animations.get(entity), Some(&controller_before));
        assert_eq!(poses.get(entity), Some(&pose_before));
    }

    #[test]
    fn invalid_movement_does_not_mutate_any_animation_owner() {
        let asset = asset_with_valid_clips();
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);
        let controller_before = *animations.get(entity).unwrap();
        let pose_before = poses.get(entity).unwrap().clone();

        let result = apply_character_animation_state(
            &mut states,
            &mut animations,
            &mut poses,
            entity,
            &asset,
            movement(f32::NAN, true, 0.0),
        );

        assert!(matches!(
            result,
            Err(CharacterAnimationIntegrationError::StateRegistry(_))
        ));
        assert_eq!(states.get(entity).unwrap().active_state(), None);
        assert_eq!(animations.get(entity), Some(&controller_before));
        assert_eq!(poses.get(entity), Some(&pose_before));
    }

    #[test]
    fn airborne_inputs_select_jump_and_fall_clips() {
        let asset = asset_with_valid_clips();
        let entity = SceneEntityId::new();
        let (mut states, mut animations, mut poses) = register(entity, &asset);

        assert_eq!(
            apply_character_animation_state(
                &mut states,
                &mut animations,
                &mut poses,
                entity,
                &asset,
                movement(6.0, false, 2.0),
            ),
            Ok(CharacterAnimationState::Jump)
        );
        assert_eq!(animations.get(entity).unwrap().animation_index(), 3);

        assert_eq!(
            apply_character_animation_state(
                &mut states,
                &mut animations,
                &mut poses,
                entity,
                &asset,
                movement(6.0, false, -1.0),
            ),
            Ok(CharacterAnimationState::Fall)
        );
        assert_eq!(animations.get(entity).unwrap().animation_index(), 4);
    }
}
