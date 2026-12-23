//! Playable five-state character showcase for ZYNE.
//!
//! Prepare the CC0 character asset with:
//! `bash scripts/download_controllable_character_asset.sh`
//!
//! Run from the repository root:
//! `cargo run --locked -p zyne-runtime --example controllable_character_showcase`
//!
//! Controls:
//! - W/A/S/D: move relative to camera yaw
//! - Left Shift: run
//! - Space: jump (edge-triggered)
//! - Mouse movement: look direction in First Person; hold right mouse in third person to orbit / Aim
//! - Mouse wheel: zoom
//! - Aim mode: character smoothly faces the camera's horizontal aim direction
//!
//! The arena meshes are generated in this example. The Vuena Knight GLB contains
//! explicit idle, walk, run, jump, and fall clips; startup fails if any
//! required clip is missing or ambiguous.

use std::{collections::HashMap, path::PathBuf};

use zyne_assets::{
    AssetCache, AssetMetadata, AssetRegistry, BlinnPhongMaterial, ImportedAsset, ImportedMesh,
    ImportedNode, ImportedPrimitive, ImporterSettings, ProjectRelativePath, ResourceKind,
    import_gltf,
};
use zyne_core::{MouseButton, ResourceId};
use zyne_graphics::MeshData;
use zyne_math::Aabb3;
use zyne_physics::PhysicsWorld;
use zyne_runtime::{
    Application, ApplicationConfig, CameraModeConfig, CameraShoulder, CharacterAnimationClipSet,
    CharacterAnimationStateConfig, CharacterAnimationStateRegistry, CharacterMovementController,
    CharacterMovementFrame, CharacterMovementSnapshot, Engine, EngineContext,
    FirstPersonCameraConfig, FirstPersonCameraController, ImportedModelAnimationRegistry,
    ImportedModelBindingRegistry, ImportedModelInstanceBinding, ImportedModelNodeBinding,
    ImportedModelPoseRegistry, InputState, InteractionCandidate, InteractionQuery,
    InteractionTarget, KeyCode, OverShoulderCameraController, OverShoulderCameraError, Scene,
    SceneAnimatedModelEngine, SceneAnimationData, SceneAnimationEngine,
    SceneCharacterAnimationData, SceneCharacterAnimationEngine, SceneEngine, SceneMaterialEngine,
    ScenePhysicsEngine, SceneTextureEngine, ThirdPersonCameraController, ThirdPersonCameraError,
    ThirdPersonCameraMode, Transform3d, ZyneError, ZyneResult, dispatch_interaction,
    imported_primitive_to_mesh_data, select_interaction_target,
};
use zyne_scene::{Collider3d, ColliderKind, DirectionalLight, SceneEntityId};

struct ControllableCharacterShowcase {
    scene: Scene,
    asset_registry: AssetRegistry,
    mesh_cache: AssetCache<MeshData>,
    material_cache: AssetCache<BlinnPhongMaterial>,
    texture_cache: AssetCache<zyne_assets::TextureData>,
    imported_asset_cache: AssetCache<ImportedAsset>,
    imported_assets: HashMap<ResourceId, ImportedAsset>,
    bindings: ImportedModelBindingRegistry,
    animations: ImportedModelAnimationRegistry,
    poses: ImportedModelPoseRegistry,
    character_states: CharacterAnimationStateRegistry,
    movement_snapshots: HashMap<SceneEntityId, CharacterMovementSnapshot>,
    movement: CharacterMovementController,
    facing_yaw: f32,
    quick_turn: Option<QuickTurnState>,
    camera: ThirdPersonCameraController,
    over_shoulder_camera: OverShoulderCameraController,
    first_person_camera: FirstPersonCameraController,
    camera_transition: Option<CameraPerspectiveTransition>,
    use_first_person_camera: bool,
    use_over_shoulder_camera: bool,
    camera_placement_blocked: bool,
    ots_look: OtsFollowLookState,
    character_entity: SceneEntityId,
    obstacle_entities: Vec<SceneEntityId>,
    interaction_target: Option<SceneEntityId>,
}

#[derive(Clone, Copy, Debug, Default)]
struct OtsFollowLookState {
    last_cursor_position: Option<(f64, f64)>,
    camera_look_input_active: bool,
    idle_seconds: f32,
}

#[derive(Clone, Copy, Debug)]
struct QuickTurnState {
    start_yaw: f32,
    target_yaw: f32,
    camera_start_yaw: f32,
    camera_target_yaw: f32,
    elapsed_seconds: f32,
}

const QUICK_TURN_DURATION_SECONDS: f32 = 0.45;
const CAMERA_PERSPECTIVE_TRANSITION_SECONDS: f32 = 0.28;
const OTS_FOLLOW_RECENTER_RESPONSE: f32 = 5.5;
const OTS_FOLLOW_LOOK_IDLE_DELAY_SECONDS: f32 = 0.65;
const CAMERA_TRANSITION_ASPECT_RATIO: f32 = 16.0 / 9.0;
const INTERACTION_MAX_DISTANCE: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
struct CameraPerspectiveTransition {
    from: zyne_runtime::Camera3d,
    elapsed_seconds: f32,
}

impl ControllableCharacterShowcase {
    fn active_camera(&self, aspect_ratio: f32) -> Option<zyne_runtime::Camera3d> {
        if self.use_first_person_camera {
            let position = self
                .scene
                .entity_transform(self.character_entity)?
                .translation();
            self.first_person_camera
                .camera_at(position, aspect_ratio)
                .ok()
        } else if self.use_over_shoulder_camera {
            self.over_shoulder_camera
                .camera_with_aspect_ratio(self.facing_yaw, aspect_ratio)
                .ok()
        } else {
            self.camera.camera_at_follow_target(aspect_ratio).ok()
        }
    }

    fn rendered_camera(&self, aspect_ratio: f32) -> Option<zyne_runtime::Camera3d> {
        let destination = self.active_camera(aspect_ratio)?;
        let Some(transition) = self.camera_transition else {
            return Some(destination);
        };
        let progress =
            (transition.elapsed_seconds / CAMERA_PERSPECTIVE_TRANSITION_SECONDS).clamp(0.0, 1.0);
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let from_position = transition.from.position();
        let from_target = transition.from.target();
        let to_position = destination.position();
        let to_target = destination.target();
        let position = lerp_vec3(from_position, to_position, eased);
        let target = lerp_vec3(from_target, to_target, eased);
        Some(
            destination
                .with_pose(position, target)
                .unwrap_or(destination),
        )
    }
    fn character_target(&self) -> ZyneResult<[f32; 3]> {
        self.scene
            .entity_transform(self.character_entity)
            .map(|transform| transform.translation())
            .ok_or_else(|| subsystem_error("showcase character entity is missing"))
    }

    fn refresh_interaction_target(&mut self, origin: [f32; 3]) -> ZyneResult<()> {
        let query =
            InteractionQuery::new(origin, INTERACTION_MAX_DISTANCE).map_err(subsystem_error)?;
        let candidates = self
            .obstacle_entities
            .iter()
            .copied()
            .map(|entity_id| InteractionCandidate::new(entity_id, true))
            .collect::<Vec<_>>();
        let selected = select_interaction_target(&self.scene, query, &candidates);
        let next_target = selected.map(InteractionTarget::entity_id);
        if next_target != self.interaction_target {
            if let Some(target) = selected {
                tracing::info!(
                    "Interaction target {:?} at {:.2}m — press F to remove",
                    target.entity_id(),
                    target.distance()
                );
            } else if self.interaction_target.is_some() {
                tracing::info!("No interactable target in range");
            }
            self.interaction_target = next_target;
        }
        Ok(())
    }

    fn interact_with_nearest_obstacle(&mut self) -> ZyneResult<()> {
        let origin = self.character_target()?;
        let removed =
            interact_with_nearest_obstacle(&mut self.scene, origin, &mut self.obstacle_entities)?;
        if let Some(entity_id) = removed {
            self.interaction_target = None;
            tracing::info!("Interacted with obstacle {:?}; obstacle removed", entity_id);
        } else {
            tracing::debug!(
                "No interactable obstacle within {:.1}m",
                INTERACTION_MAX_DISTANCE
            );
        }
        Ok(())
    }

    fn update_character(
        &mut self,
        delta_seconds: f32,
        input: &InputState,
        physics: &PhysicsWorld,
    ) -> ZyneResult<()> {
        let neutral_input;
        let movement_input = if self.quick_turn.is_some() {
            neutral_input = InputState::new();
            &neutral_input
        } else {
            input
        };
        let (forward, right) = self.movement_basis();
        let snapshot = self
            .movement
            .update(
                &mut self.scene,
                physics,
                self.character_entity,
                CharacterMovementFrame::new(movement_input, forward, right, delta_seconds),
            )
            .map_err(subsystem_error)?;

        self.movement_snapshots
            .insert(self.character_entity, snapshot);
        Ok(())
    }

    fn movement_basis(&self) -> ([f32; 3], [f32; 3]) {
        if self.use_first_person_camera {
            (
                self.first_person_camera.movement_forward(),
                self.first_person_camera.movement_right(),
            )
        } else if self.use_over_shoulder_camera {
            // OTS Follow and Aim both move relative to the character's
            // current heading. Orbiting or aiming the camera does not add a
            // separate camera offset to the WASD movement basis.
            ots_movement_basis(self.facing_yaw)
        } else {
            (self.camera.movement_forward(), self.camera.movement_right())
        }
    }

    fn update_quick_turn(&mut self, delta_seconds: f32) -> ZyneResult<()> {
        let Some(mut turn) = self.quick_turn else {
            return Ok(());
        };
        turn.elapsed_seconds =
            (turn.elapsed_seconds + delta_seconds).min(QUICK_TURN_DURATION_SECONDS);
        let progress = turn.elapsed_seconds / QUICK_TURN_DURATION_SECONDS;
        self.facing_yaw = quick_turn_yaw(turn, progress);
        self.camera.set_yaw(quick_turn_yaw(
            QuickTurnState {
                start_yaw: turn.camera_start_yaw,
                target_yaw: turn.camera_target_yaw,
                ..turn
            },
            progress,
        ));
        self.apply_character_yaw()?;

        // Keep the free camera following and collision-resolving throughout
        // the turn instead of leaving its target/orbit stale until it ends.
        let target = self.character_target()?;
        match self.camera.update_follow_with_obstruction(
            target,
            delta_seconds,
            &self.scene,
            self.character_entity,
        ) {
            Ok(_) => self.camera_placement_blocked = false,
            Err(ThirdPersonCameraError::NoValidCameraPlacement) => {
                self.camera_placement_blocked = true;
            }
            Err(error) => return Err(subsystem_error(error)),
        }

        if progress >= 1.0 {
            self.facing_yaw = turn.target_yaw;
            self.apply_character_yaw()?;
            self.quick_turn = None;
            tracing::info!("Quick Turn completed");
        } else {
            self.quick_turn = Some(turn);
        }
        Ok(())
    }

    fn apply_character_yaw(&mut self) -> ZyneResult<()> {
        let transform = self
            .scene
            .entity_transform(self.character_entity)
            .ok_or_else(|| subsystem_error("showcase character transform is missing"))?;
        let half_yaw = self.facing_yaw * 0.5;
        let rotation = [0.0, half_yaw.sin(), 0.0, half_yaw.cos()];
        let rotated = Transform3d::new(transform.translation(), rotation, transform.scale())
            .map_err(subsystem_error)?;
        if !self
            .scene
            .set_entity_transform(self.character_entity, rotated)
        {
            return Err(subsystem_error("failed to rotate showcase character"));
        }
        Ok(())
    }

    fn update_facing(&mut self, delta_seconds: f32, input: &InputState) -> ZyneResult<()> {
        if self.quick_turn.is_some() {
            return Ok(());
        }
        let aim_mode = if self.use_over_shoulder_camera {
            self.over_shoulder_camera.mode_state().target_mode() == ThirdPersonCameraMode::Aim
        } else {
            self.camera.mode_state().target_mode() == ThirdPersonCameraMode::Aim
        };
        // OTS Aim still turns the character toward the camera's aim direction,
        // but the WASD movement basis itself remains character-relative.
        let (forward, right) = if self.use_over_shoulder_camera && aim_mode {
            ots_movement_basis(self.facing_yaw + self.over_shoulder_camera.yaw_offset())
        } else {
            self.movement_basis()
        };
        // In OTS Follow, pressing only S is a backpedal action. Keep the
        // character's facing stable so the camera-relative movement basis does
        // not rotate underneath the backward input and create a turning loop.
        if self.use_over_shoulder_camera && !aim_mode && is_ots_follow_backpedal(input) {
            return Ok(());
        }

        // First Person horizontal view heading owns character facing. Pitch
        // remains camera-only, so looking up/down never tilts the body.
        if self.use_first_person_camera {
            // FP yaw is the view direction; the character's local +Z body
            // heading is the opposite angle in this showcase's transform convention.
            self.facing_yaw = third_person_orbit_yaw(self.first_person_camera.yaw());
            return self.apply_character_yaw();
        }

        let previous_yaw = self.facing_yaw;
        let direction = character_facing_direction(input, forward, right, aim_mode);
        let Some(direction) = direction else {
            return Ok(());
        };

        let target_yaw = direction[0].atan2(direction[2]);
        let turn_response = if self.use_over_shoulder_camera {
            OTS_CHARACTER_TURN_RESPONSE
        } else {
            CHARACTER_TURN_RESPONSE
        };
        self.facing_yaw = smooth_angle(self.facing_yaw, target_yaw, delta_seconds, turn_response);
        if self.use_over_shoulder_camera && aim_mode {
            // Keep the camera's world-space aim stable while the character turns.
            let character_turn = self.facing_yaw - previous_yaw;
            self.over_shoulder_camera.offset_yaw(-character_turn);
        }
        self.apply_character_yaw()
    }
}

fn lerp_vec3(from: [f32; 3], to: [f32; 3], progress: f32) -> [f32; 3] {
    [
        from[0] + (to[0] - from[0]) * progress,
        from[1] + (to[1] - from[1]) * progress,
        from[2] + (to[2] - from[2]) * progress,
    ]
}

fn update_camera_perspective_input(
    input: &InputState,
    use_first_person_camera: &mut bool,
    use_over_shoulder_camera: &mut bool,
    facing_yaw: &mut f32,
    first_person_camera: &mut FirstPersonCameraController,
    over_shoulder_camera: &mut OverShoulderCameraController,
    free_camera: &mut ThirdPersonCameraController,
) {
    if input.just_key_pressed(KeyCode::V) {
        if *use_first_person_camera {
            // First-person yaw is the character's forward heading, while the
            // free third-person controller stores the camera's rearward orbit
            // heading. Convert between those conventions at the handoff.
            let yaw = first_person_camera.yaw();
            *facing_yaw = third_person_orbit_yaw(yaw);
            // FP yaw already points along the rearward third-person orbit.
            free_camera.set_yaw(yaw);
            over_shoulder_camera.offset_yaw(-over_shoulder_camera.yaw_offset());
            *use_first_person_camera = false;
        } else {
            let yaw = if *use_over_shoulder_camera {
                third_person_orbit_yaw(*facing_yaw + over_shoulder_camera.yaw_offset())
            } else {
                // In Third Person Free, the character can turn independently
                // while the orbit camera remains still. First Person must inherit
                // the character's actual forward heading, not the camera orbit.
                third_person_orbit_yaw(*facing_yaw)
            };
            first_person_camera.set_yaw(yaw);
            // The FP view heading is opposite the character's body yaw.
            if !*use_over_shoulder_camera {
                *facing_yaw = third_person_orbit_yaw(yaw);
            }
            *use_first_person_camera = true;
        }
        tracing::info!(
            "Camera perspective: {}",
            if *use_first_person_camera {
                "First Person"
            } else if *use_over_shoulder_camera {
                "Fixed OTS"
            } else {
                "Third Person Free"
            }
        );
    }
    if input.just_key_pressed(KeyCode::C) {
        if *use_first_person_camera {
            let yaw = first_person_camera.yaw();
            *facing_yaw = third_person_orbit_yaw(yaw);
            // FP yaw already points along the rearward third-person orbit.
            free_camera.set_yaw(yaw);
            over_shoulder_camera.offset_yaw(-over_shoulder_camera.yaw_offset());
            *use_first_person_camera = false;
        }
        *use_over_shoulder_camera = !*use_over_shoulder_camera;
        tracing::info!(
            "Camera perspective: {}",
            if *use_over_shoulder_camera {
                "Fixed OTS"
            } else {
                "Third Person Free"
            }
        );
    }
}

/// Converts a character's forward heading to the rearward third-person orbit yaw.
fn third_person_orbit_yaw(character_yaw: f32) -> f32 {
    (character_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
}

fn quick_turn_yaw(turn: QuickTurnState, progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    let eased = progress * progress * (3.0 - 2.0 * progress);
    turn.start_yaw + (turn.target_yaw - turn.start_yaw) * eased
}

fn start_quick_turn(
    input: &InputState,
    use_first_person_camera: bool,
    use_over_shoulder_camera: &mut bool,
    camera: &OverShoulderCameraController,
    free_camera: &ThirdPersonCameraController,
    facing_yaw: f32,
    quick_turn: &mut Option<QuickTurnState>,
) {
    if !input.just_key_pressed(KeyCode::X)
        || use_first_person_camera
        || !*use_over_shoulder_camera
        || camera.mode_state().target_mode() != ThirdPersonCameraMode::Follow
        || quick_turn.is_some()
    {
        return;
    }

    *quick_turn = Some(QuickTurnState {
        start_yaw: facing_yaw,
        target_yaw: facing_yaw + std::f32::consts::PI,
        camera_start_yaw: free_camera.yaw(),
        camera_target_yaw: free_camera.yaw() + std::f32::consts::PI,
        elapsed_seconds: 0.0,
    });
    *use_over_shoulder_camera = false;
    tracing::info!("Quick Turn started; camera perspective: Third Person Free");
}

fn update_over_shoulder_input(
    camera: &mut OverShoulderCameraController,
    input: &InputState,
) -> ZyneResult<()> {
    if input.just_key_pressed(KeyCode::E) {
        let next_mode = match camera.mode_state().target_mode() {
            ThirdPersonCameraMode::Follow => ThirdPersonCameraMode::Aim,
            ThirdPersonCameraMode::Aim => ThirdPersonCameraMode::Follow,
        };
        camera
            .request_mode(next_mode, CameraModeConfig::default())
            .map_err(subsystem_error)?;
        tracing::info!("OTS mode: {next_mode:?}");
    }

    if input.just_key_pressed(KeyCode::Q) {
        let next_shoulder = match camera.shoulder() {
            CameraShoulder::Left => CameraShoulder::Right,
            CameraShoulder::Right => CameraShoulder::Left,
        };
        camera.set_shoulder(next_shoulder);
        tracing::info!("OTS shoulder: {next_shoulder:?}");
    }

    Ok(())
}

impl Engine for ControllableCharacterShowcase {
    fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE controllable character showcase started");
        tracing::info!("W/A/S/D move | Left Shift run | Space jump");
        tracing::info!("Mouse look in First Person | Hold right mouse to orbit in third person");
        tracing::info!("Mouse wheel to zoom | E toggle Aim/Follow");
        tracing::info!("X quick turn 180 degrees in OTS Follow");
        tracing::info!(
            "V switch First Person/Third Person | C switch Free/OTS | Q switch OTS shoulder"
        );
        tracing::info!("F interact with the nearest obstacle within 3.0m");
        tracing::info!("Character states: Idle, Walk, Run, Jump, Fall");
        Ok(())
    }

    fn on_update(&mut self, _context: &EngineContext, _delta_seconds: f32) -> ZyneResult<()> {
        Ok(())
    }

    fn on_pre_fixed_update_with_input(
        &mut self,
        _context: &EngineContext,
        input: &InputState,
    ) -> ZyneResult<()> {
        if input.just_key_pressed(KeyCode::F) {
            self.interact_with_nearest_obstacle()?;
        }
        let changes_first_person_perspective = input.just_key_pressed(KeyCode::V)
            || (input.just_key_pressed(KeyCode::C) && self.use_first_person_camera);
        let transition_start = if changes_first_person_perspective {
            self.rendered_camera(CAMERA_TRANSITION_ASPECT_RATIO)
        } else {
            None
        };

        update_camera_perspective_input(
            input,
            &mut self.use_first_person_camera,
            &mut self.use_over_shoulder_camera,
            &mut self.facing_yaw,
            &mut self.first_person_camera,
            &mut self.over_shoulder_camera,
            &mut self.camera,
        );
        if let Some(from) = transition_start {
            self.camera_transition = Some(CameraPerspectiveTransition {
                from,
                elapsed_seconds: 0.0,
            });
        }
        start_quick_turn(
            input,
            self.use_first_person_camera,
            &mut self.use_over_shoulder_camera,
            &self.over_shoulder_camera,
            &self.camera,
            self.facing_yaw,
            &mut self.quick_turn,
        );
        if self.use_first_person_camera {
            self.first_person_camera
                .update_input(input)
                .map_err(subsystem_error)?;
        } else if self.use_over_shoulder_camera {
            update_over_shoulder_input(&mut self.over_shoulder_camera, input)?;
            self.ots_look.camera_look_input_active =
                update_ots_camera_look_activity(input, &mut self.ots_look.last_cursor_position);
        } else {
            self.ots_look.camera_look_input_active = false;
            self.ots_look.last_cursor_position = input.cursor_position();
            if input.just_key_pressed(KeyCode::E) {
                let next_mode = match self.camera.mode_state().target_mode() {
                    ThirdPersonCameraMode::Follow => ThirdPersonCameraMode::Aim,
                    ThirdPersonCameraMode::Aim => ThirdPersonCameraMode::Follow,
                };
                self.camera
                    .request_mode(next_mode, CameraModeConfig::default())
                    .map_err(subsystem_error)?;
            }
            self.camera.update_input(input).map_err(subsystem_error)?;
        }
        Ok(())
    }

    fn on_update_with_input(
        &mut self,
        _context: &EngineContext,
        delta_seconds: f32,
        input: &InputState,
    ) -> ZyneResult<()> {
        if let Some(transition) = &mut self.camera_transition {
            transition.elapsed_seconds = (transition.elapsed_seconds + delta_seconds.max(0.0))
                .min(CAMERA_PERSPECTIVE_TRANSITION_SECONDS);
            if transition.elapsed_seconds >= CAMERA_PERSPECTIVE_TRANSITION_SECONDS {
                self.camera_transition = None;
            }
        }

        let target = self.character_target()?;
        self.refresh_interaction_target(target)?;
        if self.quick_turn.is_some() {
            self.update_quick_turn(delta_seconds)?;
            return Ok(());
        }
        if self.use_first_person_camera {
            self.update_facing(delta_seconds, input)?;
            // Keep both third-person controllers following the live character
            // pose while FP is active. This prevents a stale camera target from
            // being exposed when the player switches back to a third-person view.
            let neutral_input = InputState::new();
            if self.use_over_shoulder_camera {
                match self.over_shoulder_camera.update_with_obstruction(
                    &neutral_input,
                    target,
                    self.facing_yaw,
                    delta_seconds,
                    &self.scene,
                    self.character_entity,
                ) {
                    Ok(_) => self.camera_placement_blocked = false,
                    Err(OverShoulderCameraError::NoValidCameraPlacement) => {
                        self.camera_placement_blocked = true;
                    }
                    Err(error) => return Err(subsystem_error(error)),
                }
            } else {
                match self.camera.update_follow_with_obstruction(
                    target,
                    delta_seconds,
                    &self.scene,
                    self.character_entity,
                ) {
                    Ok(_) => self.camera_placement_blocked = false,
                    Err(ThirdPersonCameraError::NoValidCameraPlacement) => {
                        self.camera_placement_blocked = true;
                    }
                    Err(error) => return Err(subsystem_error(error)),
                }
            }
            return Ok(());
        }
        if self.use_over_shoulder_camera {
            update_ots_follow_recenter(
                &mut self.over_shoulder_camera,
                self.ots_look.camera_look_input_active,
                &mut self.ots_look.idle_seconds,
                delta_seconds,
            );
            match self.over_shoulder_camera.update_with_obstruction(
                input,
                target,
                self.facing_yaw,
                delta_seconds,
                &self.scene,
                self.character_entity,
            ) {
                Ok(_) => self.camera_placement_blocked = false,
                Err(OverShoulderCameraError::NoValidCameraPlacement) => {
                    if !self.camera_placement_blocked {
                        tracing::warn!(
                            "OTS camera boom is obstructed; retaining last safe placement"
                        );
                    }
                    self.camera_placement_blocked = true;
                }
                Err(error) => return Err(subsystem_error(error)),
            }
        } else {
            match self.camera.update_follow_with_obstruction(
                target,
                delta_seconds,
                &self.scene,
                self.character_entity,
            ) {
                Ok(_) => self.camera_placement_blocked = false,
                Err(ThirdPersonCameraError::NoValidCameraPlacement) => {
                    if !self.camera_placement_blocked {
                        tracing::warn!(
                            "camera boom is obstructed; following target with last resolved distance"
                        );
                    }
                    self.camera_placement_blocked = true;
                }
                Err(error) => return Err(subsystem_error(error)),
            }
        }
        self.update_facing(delta_seconds, input)
    }

    fn camera(
        &self,
        _context: &EngineContext,
        aspect_ratio: f32,
    ) -> Option<zyne_runtime::Camera3d> {
        self.rendered_camera(aspect_ratio)
    }

    fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE controllable character showcase stopped");
        Ok(())
    }
}

impl SceneEngine for ControllableCharacterShowcase {
    fn scene(&self) -> &Scene {
        &self.scene
    }

    fn asset_registry(&self) -> &AssetRegistry {
        &self.asset_registry
    }

    fn mesh_cache(&self) -> &AssetCache<MeshData> {
        &self.mesh_cache
    }
}

impl SceneMaterialEngine for ControllableCharacterShowcase {
    fn material_cache(&self) -> &AssetCache<BlinnPhongMaterial> {
        &self.material_cache
    }
}

impl SceneTextureEngine for ControllableCharacterShowcase {
    fn texture_cache(&self) -> &AssetCache<zyne_assets::TextureData> {
        &self.texture_cache
    }
}

impl SceneAnimatedModelEngine for ControllableCharacterShowcase {
    fn is_imported_model_render_visible(&self, entity_id: SceneEntityId) -> bool {
        entity_id != self.character_entity || !self.use_first_person_camera
    }

    fn imported_model_assets(&self) -> &HashMap<ResourceId, ImportedAsset> {
        &self.imported_assets
    }

    fn imported_model_bindings(&self) -> &ImportedModelBindingRegistry {
        &self.bindings
    }

    fn imported_model_poses(&self) -> &ImportedModelPoseRegistry {
        &self.poses
    }
}

impl SceneAnimationEngine for ControllableCharacterShowcase {
    fn scene_animation_data(&mut self) -> SceneAnimationData<'_> {
        SceneAnimationData::new(
            &self.scene,
            &self.bindings,
            &self.imported_asset_cache,
            &mut self.animations,
            &mut self.poses,
        )
    }
}

impl SceneCharacterAnimationEngine for ControllableCharacterShowcase {
    fn scene_character_animation_data(&mut self) -> SceneCharacterAnimationData<'_> {
        SceneCharacterAnimationData::new(
            &self.scene,
            &self.bindings,
            &self.imported_asset_cache,
            &mut self.animations,
            &mut self.poses,
            &mut self.character_states,
            &self.movement_snapshots,
        )
    }
}

impl ScenePhysicsEngine for ControllableCharacterShowcase {
    fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    fn on_fixed_update_with_scene_and_physics(
        &mut self,
        _context: &EngineContext,
        fixed_delta_seconds: f32,
        input: &InputState,
        physics: &PhysicsWorld,
    ) -> ZyneResult<()> {
        self.update_character(fixed_delta_seconds, input, physics)
    }
}

fn main() -> ZyneResult<()> {
    zyne_runtime::diagnostics::init_logging()?;
    Application::new(ApplicationConfig::default())?
        .run_scene_with_controllable_characters(build_engine()?)
}

#[allow(clippy::too_many_lines)] // Keep the runnable scene and resource wiring together for auditability.
fn build_engine() -> ZyneResult<ControllableCharacterShowcase> {
    let character_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/showcase/controllable-character/vuena-knight.glb");
    if !character_path.is_file() {
        return Err(subsystem_error(format!(
            "showcase character asset is missing at {}. Run scripts/download_controllable_character_asset.sh first",
            character_path.display()
        )));
    }

    let character_asset = import_gltf(&character_path).map_err(subsystem_error)?;
    let clips = CharacterAnimationClipSet::new(
        find_clip(&character_asset, &["idle"])?,
        find_clip(&character_asset, &["walk"])?,
        find_clip(&character_asset, &["run"])?,
        find_clip(&character_asset, &["jump"])?,
        find_clip(&character_asset, &["fall"])?,
    );

    let environment_asset = environment_asset();
    let mut asset_registry = AssetRegistry::new();
    let mut imported_asset_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);
    let mut mesh_cache = AssetCache::<MeshData>::new(ResourceKind::Mesh);
    let mut material_cache = AssetCache::<BlinnPhongMaterial>::new_material();
    let texture_cache = AssetCache::<zyne_assets::TextureData>::new(ResourceKind::Texture);

    let character_model_id = ResourceId::new();
    register_imported_model(
        &mut asset_registry,
        &mut imported_asset_cache,
        character_model_id,
        "Vuena Knight — CC0",
        "assets/showcase/controllable-character/vuena-knight.glb",
        character_asset.clone(),
    )?;
    let environment_model_id = ResourceId::new();
    register_imported_model(
        &mut asset_registry,
        &mut imported_asset_cache,
        environment_model_id,
        "Generated Character Showcase Arena",
        "generated/showcase/controllable-character/arena.glb",
        environment_asset.clone(),
    )?;

    let character_mesh_ids = register_imported_meshes(
        &character_asset,
        "character",
        &mut asset_registry,
        &mut mesh_cache,
    )?;
    let environment_mesh_ids = register_imported_meshes(
        &environment_asset,
        "arena",
        &mut asset_registry,
        &mut mesh_cache,
    )?;

    let character_material_id = register_material(
        &mut asset_registry,
        &mut material_cache,
        "Character Matte",
        "generated/showcase/materials/character.ron",
        BlinnPhongMaterial::new(
            [0.10, 0.13, 0.18],
            [0.48, 0.68, 0.88],
            [0.25, 0.25, 0.25],
            24.0,
        )
        .map_err(subsystem_error)?,
    )?;
    let ground_material_id = register_material(
        &mut asset_registry,
        &mut material_cache,
        "Arena Ground",
        "generated/showcase/materials/ground.ron",
        BlinnPhongMaterial::new(
            [0.035, 0.045, 0.035],
            [0.22, 0.28, 0.20],
            [0.04, 0.04, 0.04],
            8.0,
        )
        .map_err(subsystem_error)?,
    )?;
    let obstacle_material_id = register_material(
        &mut asset_registry,
        &mut material_cache,
        "Arena Obstacles",
        "generated/showcase/materials/obstacles.ron",
        BlinnPhongMaterial::new(
            [0.12, 0.045, 0.025],
            [0.72, 0.30, 0.16],
            [0.16, 0.16, 0.16],
            16.0,
        )
        .map_err(subsystem_error)?,
    )?;

    let mut scene = Scene::new("ZYNE Controllable Character Showcase").map_err(subsystem_error)?;
    let character_entity = scene
        .spawn_entity(
            "Controllable Knight",
            Transform3d::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0; 3])
                .map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;
    let character_references =
        entity_asset_references(character_model_id, &character_asset, &character_mesh_ids)?;
    if !scene
        .set_entity_asset_references(character_entity, &character_references)
        .map_err(subsystem_error)?
    {
        return Err(subsystem_error(
            "failed to assign character asset references",
        ));
    }
    if !scene.set_entity_material_reference(character_entity, Some(character_material_id)) {
        return Err(subsystem_error("failed to assign character material"));
    }
    if !scene.set_entity_collider(
        character_entity,
        Some(Collider3d::new(
            Aabb3::new([-0.32, 0.0, -0.32], [0.32, 1.8, 0.32]).map_err(subsystem_error)?,
            ColliderKind::Solid,
        )),
    ) {
        return Err(subsystem_error("failed to assign character collider"));
    }

    let ground_entity = scene
        .spawn_entity("Arena Ground", Transform3d::identity())
        .map_err(subsystem_error)?;
    bind_environment_node(
        &mut scene,
        ground_entity,
        environment_model_id,
        0,
        0,
        &environment_asset,
        &environment_mesh_ids,
        ground_material_id,
    )?;
    if !scene.set_entity_collider(
        ground_entity,
        Some(Collider3d::new(
            Aabb3::new([-8.0, -0.12, -8.0], [8.0, 0.0, 8.0]).map_err(subsystem_error)?,
            ColliderKind::Solid,
        )),
    ) {
        return Err(subsystem_error("failed to assign arena ground collider"));
    }

    let obstacles = [
        ("Obstacle North", [2.5, 0.55, 0.0], [1.0, 1.1, 1.0]),
        ("Obstacle West", [-2.5, 0.65, -1.8], [1.0, 1.3, 1.0]),
        ("Obstacle South", [0.0, 0.8, 3.2], [1.2, 1.6, 1.2]),
    ];
    let mut obstacle_entities = Vec::new();
    for (index, (name, position, scale)) in obstacles.into_iter().enumerate() {
        let entity = scene
            .spawn_entity(
                name,
                Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], scale).map_err(subsystem_error)?,
            )
            .map_err(subsystem_error)?;
        bind_environment_node(
            &mut scene,
            entity,
            environment_model_id,
            index + 1,
            1,
            &environment_asset,
            &environment_mesh_ids,
            obstacle_material_id,
        )?;
        if !scene.set_entity_collider(
            entity,
            Some(Collider3d::new(
                Aabb3::new([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]).map_err(subsystem_error)?,
                ColliderKind::Solid,
            )),
        ) {
            return Err(subsystem_error(format!(
                "failed to assign collider to {name}"
            )));
        }
        obstacle_entities.push(entity);
    }

    let key_light_entity = scene
        .spawn_entity("Directional Key Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    let key_light = DirectionalLight::new([0.35, -0.8, -0.55], [1.0, 0.96, 0.88], 2.2)
        .map_err(subsystem_error)?;
    if !scene.set_entity_directional_light(key_light_entity, Some(key_light)) {
        return Err(subsystem_error(
            "failed to assign showcase directional light",
        ));
    }

    let character_node_bindings = build_node_bindings(&character_asset, &character_mesh_ids)?;
    let mut bindings = ImportedModelBindingRegistry::new();
    bindings
        .register(
            ImportedModelInstanceBinding::new(
                character_entity,
                character_model_id,
                character_node_bindings,
            ),
            &character_asset,
            &asset_registry,
        )
        .map_err(subsystem_error)?;

    let mut poses = ImportedModelPoseRegistry::new();
    poses
        .register_bind_pose(character_entity, &character_asset)
        .map_err(subsystem_error)?;

    for (node_index, entity) in std::iter::once((0, ground_entity)).chain(
        obstacle_entities
            .iter()
            .enumerate()
            .map(|(index, entity)| (index + 1, *entity)),
    ) {
        let node = environment_asset
            .nodes
            .get(node_index)
            .ok_or_else(|| subsystem_error(format!("arena node {node_index} is missing")))?;
        let mesh_index = node
            .mesh_index
            .ok_or_else(|| subsystem_error(format!("arena node {node_index} has no mesh")))?;
        let primitive_mesh_ids = environment_mesh_ids
            .get(&mesh_index)
            .cloned()
            .ok_or_else(|| subsystem_error(format!("arena mesh {mesh_index} is missing")))?;
        let node_binding = ImportedModelNodeBinding::new(
            node_index,
            mesh_index,
            node.skin_index,
            primitive_mesh_ids,
        );
        bindings
            .register(
                ImportedModelInstanceBinding::new(entity, environment_model_id, vec![node_binding]),
                &environment_asset,
                &asset_registry,
            )
            .map_err(subsystem_error)?;
        poses
            .register_bind_pose(entity, &environment_asset)
            .map_err(subsystem_error)?;
    }

    let mut character_states = CharacterAnimationStateRegistry::new();
    character_states
        .register(
            character_entity,
            &character_asset,
            CharacterAnimationStateConfig::default(),
            clips,
        )
        .map_err(subsystem_error)?;

    let mut animations = ImportedModelAnimationRegistry::new();
    animations
        .register(
            character_entity,
            &character_asset,
            clips.animation_index(zyne_runtime::CharacterAnimationState::Idle),
            &mut poses,
        )
        .map_err(subsystem_error)?;
    animations
        .set_looping(character_entity, true)
        .map_err(subsystem_error)?;
    animations.play(character_entity).map_err(subsystem_error)?;

    let imported_assets = HashMap::from([
        (character_model_id, character_asset),
        (environment_model_id, environment_asset),
    ]);
    let camera =
        ThirdPersonCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0).map_err(subsystem_error)?;
    let over_shoulder_camera =
        OverShoulderCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0).map_err(subsystem_error)?;
    let first_person_config = FirstPersonCameraConfig {
        initial_yaw: std::f32::consts::PI,
        ..FirstPersonCameraConfig::default()
    };
    let first_person_camera =
        FirstPersonCameraController::with_config([0.0, 1.0, 0.0], 16.0 / 9.0, first_person_config)
            .map_err(subsystem_error)?;
    let movement_snapshots = HashMap::from([(
        character_entity,
        CharacterMovementSnapshot {
            horizontal_speed: 0.0,
            grounded: true,
            vertical_velocity: 0.0,
            jump_requested: false,
        },
    )]);

    Ok(ControllableCharacterShowcase {
        scene,
        asset_registry,
        mesh_cache,
        material_cache,
        texture_cache,
        imported_asset_cache,
        imported_assets,
        bindings,
        animations,
        poses,
        character_states,
        movement_snapshots,
        movement: CharacterMovementController::new(),
        facing_yaw: std::f32::consts::PI,
        quick_turn: None,
        camera,
        over_shoulder_camera,
        first_person_camera,
        camera_transition: None,
        use_first_person_camera: false,
        use_over_shoulder_camera: false,
        camera_placement_blocked: false,
        ots_look: OtsFollowLookState::default(),
        character_entity,
        obstacle_entities,
        interaction_target: None,
    })
}

fn interact_with_nearest_obstacle(
    scene: &mut Scene,
    origin: [f32; 3],
    obstacle_entities: &mut Vec<SceneEntityId>,
) -> ZyneResult<Option<SceneEntityId>> {
    let query = InteractionQuery::new(origin, INTERACTION_MAX_DISTANCE).map_err(subsystem_error)?;
    let candidates = obstacle_entities
        .iter()
        .copied()
        .map(|entity_id| InteractionCandidate::new(entity_id, scene.contains_entity(entity_id)))
        .collect::<Vec<_>>();
    let Some(target) = select_interaction_target(scene, query, &candidates) else {
        return Ok(None);
    };
    let entity_id = target.entity_id();
    let removed =
        dispatch_interaction(scene, entity_id, Scene::despawn_entity).map_err(subsystem_error)?;
    if removed {
        obstacle_entities.retain(|candidate| *candidate != entity_id);
        Ok(Some(entity_id))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::{interact_with_nearest_obstacle, update_over_shoulder_input};
    use zyne_core::{ButtonState, InputEvent, InputState, KeyCode};
    use zyne_runtime::{
        CameraShoulder, FirstPersonCameraController, OverShoulderCameraController,
        ThirdPersonCameraController, ThirdPersonCameraMode,
    };

    #[test]
    fn f_interaction_removes_nearest_obstacle_and_consumes_its_candidate() {
        use zyne_runtime::Scene;
        use zyne_scene::SceneEntityId;

        let mut scene = Scene::new("Showcase interaction").unwrap();
        let farther = scene
            .spawn_entity(
                "Farther obstacle",
                zyne_runtime::Transform3d::new([2.5, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .unwrap(),
            )
            .unwrap();
        let nearer = scene
            .spawn_entity(
                "Nearer obstacle",
                zyne_runtime::Transform3d::new([1.5, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .unwrap(),
            )
            .unwrap();
        let mut obstacles: Vec<SceneEntityId> = vec![farther, nearer];

        let removed = interact_with_nearest_obstacle(&mut scene, [0.0; 3], &mut obstacles)
            .expect("nearest obstacle interaction should succeed");

        assert_eq!(removed, Some(nearer));
        assert!(!scene.contains_entity(nearer));
        assert!(scene.contains_entity(farther));
        assert_eq!(obstacles, vec![farther]);

        let removed_next = interact_with_nearest_obstacle(&mut scene, [0.0; 3], &mut obstacles)
            .expect("second obstacle interaction should succeed");
        assert_eq!(removed_next, Some(farther));
        assert!(!scene.contains_entity(farther));
        assert!(obstacles.is_empty());
    }

    #[test]
    fn interaction_ignores_stale_and_out_of_range_obstacle_candidates() {
        use zyne_runtime::Scene;
        use zyne_scene::SceneEntityId;

        let mut scene = Scene::new("Stale showcase interaction").unwrap();
        let stale = scene
            .spawn_entity(
                "Stale obstacle",
                zyne_runtime::Transform3d::new([0.5, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .unwrap(),
            )
            .unwrap();
        let distant = scene
            .spawn_entity(
                "Distant obstacle",
                zyne_runtime::Transform3d::new([8.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .unwrap(),
            )
            .unwrap();
        assert!(scene.despawn_entity(stale));
        let mut obstacles: Vec<SceneEntityId> = vec![stale, distant];

        let removed = interact_with_nearest_obstacle(&mut scene, [0.0; 3], &mut obstacles)
            .expect("empty-range interaction should be valid");

        assert_eq!(removed, None);
        assert!(scene.contains_entity(distant));
        assert_eq!(obstacles, vec![stale, distant]);
    }

    #[test]
    fn camera_pose_interpolation_reaches_destination_without_snapping() {
        let from = zyne_runtime::Camera3d::new(
            [0.0, 2.0, 5.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            55.0_f32.to_radians(),
            16.0 / 9.0,
            0.1,
            100.0,
        )
        .unwrap();
        let to = zyne_runtime::Camera3d::new(
            [1.0, 1.7, 0.2],
            [1.0, 1.7, 1.2],
            [0.0, 1.0, 0.0],
            55.0_f32.to_radians(),
            16.0 / 9.0,
            0.1,
            100.0,
        )
        .unwrap();
        let halfway = to
            .with_pose(
                lerp_vec3(from.position(), to.position(), 0.5),
                lerp_vec3(from.target(), to.target(), 0.5),
            )
            .unwrap();
        assert_eq!(halfway.position(), [0.5, 1.85, 2.6]);
        assert_eq!(halfway.target(), [0.5, 1.35, 0.5]);

        let complete = to
            .with_pose(
                lerp_vec3(from.position(), to.position(), 1.0),
                lerp_vec3(from.target(), to.target(), 1.0),
            )
            .unwrap();
        assert_eq!(complete.position(), to.position());
        assert_eq!(complete.target(), to.target());
    }

    #[test]
    fn c_key_toggles_ots_perspective() {
        let mut first_person = FirstPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut ots = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut free = ThirdPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut facing_yaw = 0.0;
        let mut use_first_person = true;
        let mut use_ots = false;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::C,
            state: ButtonState::Pressed,
            repeat: false,
        });

        super::update_camera_perspective_input(
            &input,
            &mut use_first_person,
            &mut use_ots,
            &mut facing_yaw,
            &mut first_person,
            &mut ots,
            &mut free,
        );

        assert!(!use_first_person);
        assert!(use_ots);
    }

    #[test]
    fn entering_first_person_inherits_character_heading_not_free_camera_heading() {
        let mut first_person = FirstPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut ots = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut free = ThirdPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        free.set_yaw(0.8);
        // Simulate the character having turned while the free camera stayed put.
        let mut facing_yaw = 1.7;
        let mut use_first_person = false;
        let mut use_ots = false;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::V,
            state: ButtonState::Pressed,
            repeat: false,
        });

        super::update_camera_perspective_input(
            &input,
            &mut use_first_person,
            &mut use_ots,
            &mut facing_yaw,
            &mut first_person,
            &mut ots,
            &mut free,
        );

        assert!(use_first_person);
        assert!((first_person.yaw() - third_person_orbit_yaw(1.7)).abs() < 1.0e-6);
        assert!((facing_yaw - 1.7).abs() < 1.0e-6);
    }

    #[test]
    fn entering_first_person_inherits_ots_world_heading() {
        let mut first_person = FirstPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut ots = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        ots.offset_yaw(0.35);
        let mut free = ThirdPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut facing_yaw = 1.1;
        let mut use_first_person = false;
        let mut use_ots = true;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::V,
            state: ButtonState::Pressed,
            repeat: false,
        });

        super::update_camera_perspective_input(
            &input,
            &mut use_first_person,
            &mut use_ots,
            &mut facing_yaw,
            &mut first_person,
            &mut ots,
            &mut free,
        );

        assert!(use_first_person);
        assert!((first_person.yaw() - third_person_orbit_yaw(1.45)).abs() < 1.0e-6);
        assert!((facing_yaw - 1.1).abs() < 1.0e-6);
    }

    #[test]
    fn leaving_first_person_transfers_heading_to_free_camera() {
        let mut first_person = FirstPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        first_person.set_yaw(2.2);
        let mut ots = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut free = ThirdPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut facing_yaw = 0.0;
        let mut use_first_person = true;
        let mut use_ots = false;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::V,
            state: ButtonState::Pressed,
            repeat: false,
        });

        super::update_camera_perspective_input(
            &input,
            &mut use_first_person,
            &mut use_ots,
            &mut facing_yaw,
            &mut first_person,
            &mut ots,
            &mut free,
        );

        assert!(!use_first_person);
        assert!((free.yaw() - 2.2).abs() < 1.0e-6);
        assert!((facing_yaw - third_person_orbit_yaw(2.2)).abs() < 1.0e-6);
    }

    #[test]
    fn c_exits_first_person_and_clears_ots_offset_for_continuous_handoff() {
        let mut first_person = FirstPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        first_person.set_yaw(2.4);
        let mut ots = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        ots.offset_yaw(0.4);
        let mut free = ThirdPersonCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut facing_yaw = 0.0;
        let mut use_first_person = true;
        let mut use_ots = false;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::C,
            state: ButtonState::Pressed,
            repeat: false,
        });

        super::update_camera_perspective_input(
            &input,
            &mut use_first_person,
            &mut use_ots,
            &mut facing_yaw,
            &mut first_person,
            &mut ots,
            &mut free,
        );

        assert!(!use_first_person);
        assert!(use_ots);
        assert!((free.yaw() - 2.4).abs() < 1.0e-6);
        assert!((facing_yaw - third_person_orbit_yaw(2.4)).abs() < 1.0e-6);
        assert!(ots.yaw_offset().abs() < 1.0e-6);
    }

    #[test]
    fn x_starts_one_quick_turn_and_exits_ots_follow() {
        let camera = OverShoulderCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("OTS camera should initialize");
        let mut use_ots = true;
        let mut quick_turn = None;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::X,
            state: ButtonState::Pressed,
            repeat: false,
        });

        let free_camera = ThirdPersonCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("free camera should initialize");
        super::start_quick_turn(
            &input,
            false,
            &mut use_ots,
            &camera,
            &free_camera,
            0.75,
            &mut quick_turn,
        );

        let turn = quick_turn.expect("X should start Quick Turn in OTS Follow");
        assert!(!use_ots);
        assert!((turn.target_yaw - turn.start_yaw - std::f32::consts::PI).abs() < 1.0e-6);
        assert_eq!(turn.elapsed_seconds, 0.0);
    }

    #[test]
    fn quick_turn_interpolates_once_and_reaches_exact_180_degree_target() {
        let turn = super::QuickTurnState {
            start_yaw: -0.4,
            target_yaw: -0.4 + std::f32::consts::PI,
            camera_start_yaw: 0.2,
            camera_target_yaw: 0.2 + std::f32::consts::PI,
            elapsed_seconds: 0.0,
        };
        let halfway = super::quick_turn_yaw(turn, 0.5);
        assert!((halfway - (turn.start_yaw + std::f32::consts::FRAC_PI_2)).abs() < 1.0e-6);
        assert!((super::quick_turn_yaw(turn, 1.0) - turn.target_yaw).abs() < 1.0e-6);
        assert_eq!(super::quick_turn_yaw(turn, 2.0), turn.target_yaw);
    }

    #[test]
    fn x_does_not_start_quick_turn_in_ots_aim_mode() {
        let mut camera = OverShoulderCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("OTS camera should initialize");
        camera
            .request_mode(ThirdPersonCameraMode::Aim, Default::default())
            .expect("Aim mode should be accepted");
        let mut use_ots = true;
        let mut quick_turn = None;
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::X,
            state: ButtonState::Pressed,
            repeat: false,
        });

        let free_camera = ThirdPersonCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("free camera should initialize");
        super::start_quick_turn(
            &input,
            false,
            &mut use_ots,
            &camera,
            &free_camera,
            0.0,
            &mut quick_turn,
        );

        assert!(use_ots);
        assert!(quick_turn.is_none());
    }

    #[test]
    fn q_key_switches_the_ots_shoulder() {
        let mut camera = OverShoulderCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("OTS camera should initialize");
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::Q,
            state: ButtonState::Pressed,
            repeat: false,
        });

        update_over_shoulder_input(&mut camera, &input).expect("OTS shortcut should be handled");

        assert_eq!(camera.shoulder(), CameraShoulder::Left);
    }

    #[test]
    fn e_key_toggles_ots_aim_mode() {
        let mut camera = OverShoulderCameraController::new([0.0, 1.0, 0.0], 16.0 / 9.0)
            .expect("OTS camera should initialize");
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::E,
            state: ButtonState::Pressed,
            repeat: false,
        });

        update_over_shoulder_input(&mut camera, &input).expect("OTS shortcut should be handled");

        assert_eq!(
            camera.mode_state().target_mode(),
            ThirdPersonCameraMode::Aim
        );
    }
}

fn find_clip(asset: &ImportedAsset, accepted_names: &[&str]) -> ZyneResult<usize> {
    let accepted = accepted_names
        .iter()
        .map(|name| normalize_clip_name(name))
        .collect::<Vec<_>>();
    let matches = asset
        .animations
        .iter()
        .filter(|animation| {
            animation
                .name
                .as_deref()
                .is_some_and(|name| accepted.contains(&normalize_clip_name(name)))
        })
        .map(|animation| animation.index)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(subsystem_error(format!(
            "required character animation is missing: {accepted_names:?}; available clips: {:?}",
            asset
                .animations
                .iter()
                .map(|clip| clip.name.as_deref().unwrap_or("<unnamed>"))
                .collect::<Vec<_>>()
        ))),
        _ => Err(subsystem_error(format!(
            "character animation mapping is ambiguous for {accepted_names:?}: {matches:?}"
        ))),
    }
}

fn normalize_clip_name(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Builds the horizontal movement basis from the character's heading.
fn ots_movement_basis(character_yaw: f32) -> ([f32; 3], [f32; 3]) {
    let yaw = character_yaw;
    // Camera-right is opposite the character's local-right axis because
    // the camera looks toward the character from behind.
    ([yaw.sin(), 0.0, yaw.cos()], [-yaw.cos(), 0.0, yaw.sin()])
}

fn is_ots_follow_backpedal(input: &InputState) -> bool {
    input.is_key_pressed(KeyCode::S)
        && !input.is_key_pressed(KeyCode::W)
        && !input.is_key_pressed(KeyCode::A)
        && !input.is_key_pressed(KeyCode::D)
}

fn update_ots_follow_recenter(
    camera: &mut OverShoulderCameraController,
    look_input_active: bool,
    idle_seconds: &mut f32,
    delta_seconds: f32,
) {
    if camera.mode_state().target_mode() != ThirdPersonCameraMode::Follow {
        *idle_seconds = 0.0;
        return;
    }

    if look_input_active {
        *idle_seconds = 0.0;
    } else if delta_seconds.is_finite() && delta_seconds > 0.0 {
        *idle_seconds += delta_seconds;
    }

    if *idle_seconds >= OTS_FOLLOW_LOOK_IDLE_DELAY_SECONDS {
        let recenter_delta = ots_follow_recenter_delta(camera.yaw_offset(), delta_seconds);
        camera.offset_yaw(recenter_delta);
    }
}

fn update_ots_camera_look_activity(
    input: &InputState,
    last_cursor_position: &mut Option<(f64, f64)>,
) -> bool {
    let cursor = input.cursor_position();
    let moved = match (cursor, *last_cursor_position) {
        (Some((x, y)), Some((last_x, last_y))) => {
            x.to_bits() != last_x.to_bits() || y.to_bits() != last_y.to_bits()
        }
        _ => false,
    };
    *last_cursor_position = cursor;
    input.is_mouse_pressed(MouseButton::Right)
        && !input.just_mouse_pressed(MouseButton::Right)
        && moved
}

/// Returns a smooth yaw-offset adjustment that recenters OTS Follow behind the character.
fn ots_follow_recenter_delta(yaw_offset: f32, delta_seconds: f32) -> f32 {
    if !yaw_offset.is_finite() || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return 0.0;
    }
    let blend = 1.0 - (-OTS_FOLLOW_RECENTER_RESPONSE * delta_seconds).exp();
    -yaw_offset * blend
}

fn character_facing_direction(
    input: &InputState,
    camera_forward: [f32; 3],
    camera_right: [f32; 3],
    aim_active: bool,
) -> Option<[f32; 3]> {
    if aim_active {
        Some(camera_forward)
    } else {
        requested_direction(input, camera_forward, camera_right)
    }
}

fn requested_direction(input: &InputState, forward: [f32; 3], right: [f32; 3]) -> Option<[f32; 3]> {
    let forward_input = key_axis(input, KeyCode::W, KeyCode::S);
    let right_input = key_axis(input, KeyCode::D, KeyCode::A);
    let mut direction = [
        forward[0] * forward_input + right[0] * right_input,
        0.0,
        forward[2] * forward_input + right[2] * right_input,
    ];
    let length = (direction[0] * direction[0] + direction[2] * direction[2]).sqrt();
    if length <= f32::EPSILON {
        return None;
    }
    direction[0] /= length;
    direction[2] /= length;
    Some(direction)
}

#[allow(clippy::too_many_lines)] // Keep the small generated arena fixture beside its geometry.
fn key_axis(input: &InputState, positive: KeyCode, negative: KeyCode) -> f32 {
    let positive = if input.is_key_pressed(positive) {
        1.0
    } else {
        0.0
    };
    let negative = if input.is_key_pressed(negative) {
        1.0
    } else {
        0.0
    };
    positive - negative
}

const CHARACTER_TURN_RESPONSE: f32 = 12.0;
const OTS_CHARACTER_TURN_RESPONSE: f32 = 3.5;

/// Smoothly turns toward the requested heading using the shortest angular path.
/// A lower response gives OTS Follow/Aim a more deliberate, less twitchy turn.
fn smooth_angle(current: f32, target: f32, delta_seconds: f32, response: f32) -> f32 {
    let delta = (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    let blend = 1.0 - (-response * delta_seconds).exp();
    current + delta * blend
}

#[cfg(test)]
mod facing_tests {
    use super::{
        CHARACTER_TURN_RESPONSE, OTS_CHARACTER_TURN_RESPONSE, character_facing_direction,
        is_ots_follow_backpedal, is_ots_follow_moving, ots_follow_recenter_delta,
        ots_movement_basis, smooth_angle,
    };
    use zyne_core::{ButtonState, InputEvent, InputState, KeyCode};

    #[test]
    fn ots_follow_s_only_is_backpedal_without_turning() {
        let mut input = InputState::new();
        input.process_event(InputEvent::Key {
            code: KeyCode::S,
            state: ButtonState::Pressed,
            repeat: false,
        });

        assert!(is_ots_follow_backpedal(&input));
    }

    #[test]
    fn ots_follow_recenter_moves_camera_yaw_offset_toward_character_heading() {
        let current = 0.8;
        let delta = ots_follow_recenter_delta(current, 1.0 / 60.0);
        let next = current + delta;

        assert!(delta < 0.0);
        assert!(next > 0.0);
        assert!(next < current);
    }

    #[test]
    fn ots_follow_recenter_does_not_overshoot_and_ignores_invalid_delta() {
        let current = -0.8;
        let next = current + ots_follow_recenter_delta(current, 1.0);

        assert!(next < 0.0);
        assert!(next > current);
        assert_eq!(ots_follow_recenter_delta(current, 0.0), 0.0);
        assert_eq!(ots_follow_recenter_delta(current, f32::NAN), 0.0);
    }

    #[test]
    fn ots_follow_recenter_waits_for_mouse_look_to_become_idle() {
        use zyne_core::MouseButton;

        let mut input = InputState::new();
        let mut last_cursor = None;
        input.process_event(InputEvent::CursorMoved { x: 10.0, y: 10.0 });
        assert!(!update_ots_camera_look_activity(&input, &mut last_cursor));

        input.process_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            state: ButtonState::Pressed,
        });
        input.process_event(InputEvent::CursorMoved { x: 14.0, y: 10.0 });
        assert!(!update_ots_camera_look_activity(&input, &mut last_cursor));

        input.begin_frame();
        input.process_event(InputEvent::CursorMoved { x: 18.0, y: 10.0 });
        assert!(update_ots_camera_look_activity(&input, &mut last_cursor));

        input.begin_frame();
        assert!(!update_ots_camera_look_activity(&input, &mut last_cursor));
    }

    #[test]
    fn ots_follow_diagonal_backward_input_is_not_treated_as_pure_backpedal() {
        let mut input = InputState::new();
        for code in [KeyCode::S, KeyCode::A] {
            input.process_event(InputEvent::Key {
                code,
                state: ButtonState::Pressed,
                repeat: false,
            });
        }

        assert!(!is_ots_follow_backpedal(&input));
    }

    #[test]
    fn ots_follow_movement_uses_character_heading_not_camera_orbit() {
        let yaw: f32 = 0.8;
        let (forward, right) = ots_movement_basis(yaw);
        assert!((forward[0] - yaw.sin()).abs() < 1.0e-6);
        assert!((forward[2] - yaw.cos()).abs() < 1.0e-6);
        assert!((right[0] + yaw.cos()).abs() < 1.0e-6);
        assert!((right[2] - yaw.sin()).abs() < 1.0e-6);
    }

    #[test]
    fn ots_aim_movement_uses_character_heading_not_camera_aim_offset() {
        let yaw = std::f32::consts::FRAC_PI_2;
        let (forward, right) = ots_movement_basis(yaw);
        assert!((forward[0] - 1.0).abs() < 1.0e-6);
        assert!(forward[2].abs() < 1.0e-6);
        assert!(right[0].abs() < 1.0e-6);
        assert!((right[2] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn aim_facing_tracks_camera_direction_without_movement_input() {
        let input = InputState::new();
        let camera_forward = [-0.6, 0.0, -0.8];
        let direction = character_facing_direction(&input, camera_forward, [0.8, 0.0, -0.6], true);

        assert_eq!(direction, Some(camera_forward));
    }

    #[test]
    fn follow_facing_does_not_rotate_without_movement_input() {
        let input = InputState::new();
        assert_eq!(
            character_facing_direction(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], false),
            None
        );
    }

    #[test]
    fn character_turning_uses_the_shortest_path_across_angle_wrap() {
        let current = 179.0_f32.to_radians();
        let target = -179.0_f32.to_radians();
        let next = smooth_angle(current, target, 1.0 / 60.0, CHARACTER_TURN_RESPONSE);
        let turned = (next - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;

        assert!(turned > 0.0);
        assert!(turned < 2.0_f32.to_radians());
    }

    #[test]
    fn character_turning_smooths_large_direction_changes_without_overshooting() {
        let current = 0.0;
        let target = std::f32::consts::PI;
        let next = smooth_angle(current, target, 1.0 / 60.0, CHARACTER_TURN_RESPONSE);

        assert!(next > current);
        assert!(next < target);
    }

    #[test]
    fn ots_character_turning_is_deliberately_slower_than_standard_turning() {
        let current = 0.0;
        let target = std::f32::consts::PI;
        let standard = smooth_angle(current, target, 1.0 / 60.0, CHARACTER_TURN_RESPONSE);
        let ots = smooth_angle(current, target, 1.0 / 60.0, OTS_CHARACTER_TURN_RESPONSE);

        assert!(ots > current);
        assert!(ots < standard);
        assert!((ots - current) < 0.1);
    }

    #[test]
    fn character_turning_does_not_change_without_elapsed_time() {
        let current = 0.75;
        assert_eq!(
            smooth_angle(current, -2.0, 0.0, CHARACTER_TURN_RESPONSE),
            current
        );
    }
}

fn environment_asset() -> ImportedAsset {
    const IDENTITY: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let plane = ImportedPrimitive {
        index: 0,
        material_index: None,
        positions: vec![
            [-8.0, 0.0, -8.0],
            [-8.0, 0.0, 8.0],
            [8.0, 0.0, 8.0],
            [8.0, 0.0, -8.0],
        ],
        normals: Some(vec![[0.0, 1.0, 0.0]; 4]),
        tex_coords_0: None,
        joint_indices: None,
        joint_weights: None,
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    let cube = ImportedPrimitive {
        index: 0,
        material_index: None,
        positions: vec![
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [0.5, 0.5, -0.5],
            [-0.5, 0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, 0.5, 0.5],
        ],
        normals: None,
        tex_coords_0: None,
        joint_indices: None,
        joint_weights: None,
        indices: vec![
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 1, 2, 6, 1, 6,
            5, 0, 4, 7, 0, 7, 3,
        ],
    };
    ImportedAsset {
        meshes: vec![
            ImportedMesh {
                index: 0,
                name: Some("Arena Ground".to_owned()),
                primitives: vec![plane],
            },
            ImportedMesh {
                index: 1,
                name: Some("Arena Obstacle".to_owned()),
                primitives: vec![cube],
            },
        ],
        images: Vec::new(),
        nodes: vec![
            ImportedNode {
                index: 0,
                name: Some("Ground".to_owned()),
                parent_index: None,
                children: Vec::new(),
                local_transform: IDENTITY,
                mesh_index: Some(0),
                skin_index: None,
            },
            ImportedNode {
                index: 1,
                name: Some("Obstacle North".to_owned()),
                parent_index: None,
                children: Vec::new(),
                local_transform: IDENTITY,
                mesh_index: Some(1),
                skin_index: None,
            },
            ImportedNode {
                index: 2,
                name: Some("Obstacle West".to_owned()),
                parent_index: None,
                children: Vec::new(),
                local_transform: IDENTITY,
                mesh_index: Some(1),
                skin_index: None,
            },
            ImportedNode {
                index: 3,
                name: Some("Obstacle South".to_owned()),
                parent_index: None,
                children: Vec::new(),
                local_transform: IDENTITY,
                mesh_index: Some(1),
                skin_index: None,
            },
        ],
        skins: Vec::new(),
        animations: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)] // This helper binds one scene instance to one imported arena node.
fn bind_environment_node(
    scene: &mut Scene,
    entity: SceneEntityId,
    model_id: ResourceId,
    node_index: usize,
    mesh_index: usize,
    asset: &ImportedAsset,
    mesh_ids: &HashMap<usize, Vec<ResourceId>>,
    material_id: ResourceId,
) -> ZyneResult<()> {
    let primitive_ids = mesh_ids
        .get(&mesh_index)
        .cloned()
        .ok_or_else(|| subsystem_error(format!("arena mesh {mesh_index} is missing")))?;
    let mut references = vec![model_id];
    references.extend(primitive_ids.iter().copied());
    if !scene
        .set_entity_asset_references(entity, &references)
        .map_err(subsystem_error)?
    {
        return Err(subsystem_error(format!(
            "failed to assign asset references to arena node {node_index}"
        )));
    }
    if !scene.set_entity_material_reference(entity, Some(material_id)) {
        return Err(subsystem_error(format!(
            "failed to assign material to arena node {node_index}"
        )));
    }
    let node = asset
        .nodes
        .get(node_index)
        .ok_or_else(|| subsystem_error(format!("arena node {node_index} is missing")))?;
    if node.mesh_index != Some(mesh_index) {
        return Err(subsystem_error(format!(
            "arena node {node_index} does not reference mesh {mesh_index}"
        )));
    }
    Ok(())
}

fn entity_asset_references(
    model_id: ResourceId,
    asset: &ImportedAsset,
    mesh_ids: &HashMap<usize, Vec<ResourceId>>,
) -> ZyneResult<Vec<ResourceId>> {
    let mut references = vec![model_id];
    for node in &asset.nodes {
        let Some(mesh_index) = node.mesh_index else {
            continue;
        };
        let ids = mesh_ids
            .get(&mesh_index)
            .ok_or_else(|| subsystem_error(format!("missing converted mesh {mesh_index}")))?;
        for id in ids {
            if !references.contains(id) {
                references.push(*id);
            }
        }
    }
    Ok(references)
}

fn build_node_bindings(
    asset: &ImportedAsset,
    mesh_ids: &HashMap<usize, Vec<ResourceId>>,
) -> ZyneResult<Vec<ImportedModelNodeBinding>> {
    let mut bindings = Vec::new();
    for node in &asset.nodes {
        let Some(mesh_index) = node.mesh_index else {
            continue;
        };
        let primitive_mesh_ids = mesh_ids
            .get(&mesh_index)
            .cloned()
            .ok_or_else(|| subsystem_error(format!("missing converted mesh {mesh_index}")))?;
        bindings.push(ImportedModelNodeBinding::new(
            node.index,
            mesh_index,
            node.skin_index,
            primitive_mesh_ids,
        ));
    }
    if bindings.is_empty() {
        return Err(subsystem_error("imported model has no mesh-bearing nodes"));
    }
    Ok(bindings)
}

fn register_imported_model(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<ImportedAsset>,
    id: ResourceId,
    name: &str,
    source_path: &str,
    asset: ImportedAsset,
) -> ZyneResult<()> {
    register_asset(registry, id, name, ResourceKind::Model, source_path)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, asset)
        .map_err(subsystem_error)?;
    Ok(())
}

fn register_imported_meshes(
    asset: &ImportedAsset,
    prefix: &str,
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
) -> ZyneResult<HashMap<usize, Vec<ResourceId>>> {
    let mut ids_by_mesh = HashMap::new();
    for mesh in &asset.meshes {
        let mut primitive_ids = Vec::new();
        for primitive in &mesh.primitives {
            let id = ResourceId::new();
            let data = imported_primitive_to_mesh_data(primitive).map_err(subsystem_error)?;
            let name = format!("{prefix} mesh {} primitive {}", mesh.index, primitive.index);
            let source_path = format!(
                "generated/showcase/{prefix}/mesh_{}_primitive_{}.mesh",
                mesh.index, primitive.index
            );
            register_mesh_data(registry, cache, id, &name, &source_path, data)?;
            primitive_ids.push(id);
        }
        ids_by_mesh.insert(mesh.index, primitive_ids);
    }
    Ok(ids_by_mesh)
}

fn register_mesh_data(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
    id: ResourceId,
    name: &str,
    source_path: &str,
    data: MeshData,
) -> ZyneResult<()> {
    register_asset(registry, id, name, ResourceKind::Mesh, source_path)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, data)
        .map_err(subsystem_error)?;
    Ok(())
}

fn register_material(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<BlinnPhongMaterial>,
    name: &str,
    source_path: &str,
    material: BlinnPhongMaterial,
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    register_asset(registry, id, name, ResourceKind::Material, source_path)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, material)
        .map_err(subsystem_error)?;
    Ok(id)
}

fn register_asset(
    registry: &mut AssetRegistry,
    id: ResourceId,
    name: &str,
    kind: ResourceKind,
    source_path: &str,
) -> ZyneResult<()> {
    let metadata = AssetMetadata::new(
        id,
        name,
        kind,
        ProjectRelativePath::new(source_path).map_err(subsystem_error)?,
        ImporterSettings::new("zyne-controllable-character-showcase", 1)
            .map_err(subsystem_error)?,
    )
    .map_err(subsystem_error)?;
    registry.register(metadata).map_err(subsystem_error)
}

fn subsystem_error(error: impl std::fmt::Display) -> ZyneError {
    ZyneError::Subsystem(error.to_string())
}
