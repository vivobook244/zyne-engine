//! Fixed-tick, renderer-neutral character movement.

use std::fmt;

use zyne_core::{InputState, KeyCode};
use zyne_math::Transform3d;
use zyne_physics::{KinematicMoveError, PhysicsWorld};
use zyne_scene::{Scene, SceneEntityId};

use crate::CharacterMovementSnapshot;

/// Validated movement parameters for a kinematic character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterMovementConfig {
    walk_speed: f32,
    run_speed: f32,
    jump_impulse: f32,
    gravity: f32,
    fall_gravity_multiplier: f32,
    ground_probe_distance: f32,
}

impl CharacterMovementConfig {
    /// Creates movement settings after validating every parameter.
    ///
    /// # Errors
    ///
    /// Returns an error for non-finite or non-positive values, or when run
    /// speed is lower than walk speed.
    pub fn new(
        walk_speed: f32,
        run_speed: f32,
        jump_impulse: f32,
        gravity: f32,
        ground_probe_distance: f32,
    ) -> Result<Self, CharacterMovementError> {
        let values = [
            walk_speed,
            run_speed,
            jump_impulse,
            gravity,
            ground_probe_distance,
        ];
        if !values.iter().all(|value| value.is_finite())
            || walk_speed <= 0.0
            || run_speed < walk_speed
            || jump_impulse <= 0.0
            || gravity <= 0.0
            || ground_probe_distance <= 0.0
        {
            return Err(CharacterMovementError::InvalidConfiguration);
        }
        Ok(Self {
            walk_speed,
            run_speed,
            jump_impulse,
            gravity,
            fall_gravity_multiplier: 2.0,
            ground_probe_distance,
        })
    }

    #[must_use]
    pub const fn walk_speed(self) -> f32 {
        self.walk_speed
    }

    #[must_use]
    pub const fn run_speed(self) -> f32 {
        self.run_speed
    }

    #[must_use]
    pub const fn jump_impulse(self) -> f32 {
        self.jump_impulse
    }

    #[must_use]
    pub const fn gravity(self) -> f32 {
        self.gravity
    }

    /// Returns the multiplier applied while the character is descending.
    #[must_use]
    pub const fn fall_gravity_multiplier(self) -> f32 {
        self.fall_gravity_multiplier
    }

    /// Sets a stronger gravity multiplier for the descending portion of a jump.
    ///
    /// # Errors
    ///
    /// Returns an error when the multiplier is non-finite or non-positive.
    pub fn with_fall_gravity_multiplier(
        mut self,
        multiplier: f32,
    ) -> Result<Self, CharacterMovementError> {
        if !multiplier.is_finite() || multiplier <= 0.0 {
            return Err(CharacterMovementError::InvalidConfiguration);
        }
        self.fall_gravity_multiplier = multiplier;
        Ok(self)
    }

    #[must_use]
    pub const fn ground_probe_distance(self) -> f32 {
        self.ground_probe_distance
    }
}

impl Default for CharacterMovementConfig {
    fn default() -> Self {
        Self {
            walk_speed: 2.0,
            run_speed: 5.0,
            jump_impulse: 5.0,
            gravity: 9.81,
            fall_gravity_multiplier: 2.0,
            ground_probe_distance: 0.025,
        }
    }
}

/// Per-tick input and camera basis supplied to a character movement update.
#[derive(Clone, Copy, Debug)]
pub struct CharacterMovementFrame<'a> {
    input: &'a InputState,
    forward: [f32; 3],
    right: [f32; 3],
    delta_seconds: f32,
}

impl<'a> CharacterMovementFrame<'a> {
    #[must_use]
    pub const fn new(
        input: &'a InputState,
        forward: [f32; 3],
        right: [f32; 3],
        delta_seconds: f32,
    ) -> Self {
        Self {
            input,
            forward,
            right,
            delta_seconds,
        }
    }
}

/// Errors returned by the character movement controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CharacterMovementError {
    InvalidConfiguration,
    InvalidDeltaTime,
    InvalidMovementBasis,
    MissingEntityOrCollider(SceneEntityId),
    ControllerEntityMismatch {
        expected: SceneEntityId,
        actual: SceneEntityId,
    },
    Physics(KinematicMoveError),
    InvalidTransform,
}

impl fmt::Display for CharacterMovementError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "character movement failed: {self:?}")
    }
}

impl std::error::Error for CharacterMovementError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Physics(error) => Some(error),
            Self::InvalidConfiguration
            | Self::InvalidDeltaTime
            | Self::InvalidMovementBasis
            | Self::MissingEntityOrCollider(_)
            | Self::ControllerEntityMismatch { .. }
            | Self::InvalidTransform => None,
        }
    }
}

/// Stateful character locomotion and vertical movement, advanced on fixed ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterMovementController {
    config: CharacterMovementConfig,
    entity_id: Option<SceneEntityId>,
    vertical_velocity: f32,
    grounded: bool,
}

impl CharacterMovementController {
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(CharacterMovementConfig::default())
    }

    #[must_use]
    pub const fn with_config(config: CharacterMovementConfig) -> Self {
        Self {
            config,
            entity_id: None,
            vertical_velocity: 0.0,
            grounded: false,
        }
    }

    #[must_use]
    pub const fn vertical_velocity(&self) -> f32 {
        self.vertical_velocity
    }

    #[must_use]
    pub const fn is_grounded(&self) -> bool {
        self.grounded
    }

    #[must_use]
    pub const fn config(&self) -> CharacterMovementConfig {
        self.config
    }

    /// Advances one character using input and caller-provided world-space camera basis.
    ///
    /// Forward/right are projected onto XZ; combined input is normalized.
    /// The entity must have a collider. A successful downward ground probe
    /// snaps a descending or stationary character down to the contact skin.
    /// Controller state and scene transform are committed only after movement
    /// and ground probing succeed.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input, a missing collider, or a physics
    /// failure. On failure, the controller and entity transform are unchanged.
    pub fn update(
        &mut self,
        scene: &mut Scene,
        physics: &PhysicsWorld,
        entity_id: SceneEntityId,
        frame: CharacterMovementFrame<'_>,
    ) -> Result<CharacterMovementSnapshot, CharacterMovementError> {
        validate_frame(frame)?;
        if let Some(expected) = self.entity_id {
            if expected != entity_id {
                return Err(CharacterMovementError::ControllerEntityMismatch {
                    expected,
                    actual: entity_id,
                });
            }
        }
        let previous_transform = scene
            .entity_transform(entity_id)
            .ok_or(CharacterMovementError::MissingEntityOrCollider(entity_id))?;
        if scene.entity_collider(entity_id).is_none() {
            return Err(CharacterMovementError::MissingEntityOrCollider(entity_id));
        }

        let direction = movement_direction(frame);
        let speed = movement_speed(self.config, frame.input);
        let horizontal = [
            direction[0] * speed * frame.delta_seconds,
            0.0,
            direction[2] * speed * frame.delta_seconds,
        ];
        // A newly created controller has no grounded history yet. Probe before
        // consuming the first jump edge so a jump pressed on the spawn frame
        // is not lost when the character already stands on a solid surface.
        let grounded_for_jump = if self.grounded {
            true
        } else if self.vertical_velocity == 0.0 {
            let probe = physics
                .resolve_kinematic_motion(
                    scene,
                    entity_id,
                    [0.0, -self.config.ground_probe_distance, 0.0],
                )
                .map_err(CharacterMovementError::Physics)?;
            probe[1] > -self.config.ground_probe_distance + 1.0e-6
        } else {
            false
        };
        let jump_requested =
            grounded_for_jump && frame.input.just_fixed_key_pressed(KeyCode::Space);
        let mut next_velocity = vertical_velocity(
            self.config,
            self.vertical_velocity,
            grounded_for_jump,
            jump_requested,
            frame.delta_seconds,
        )?;
        let desired = [
            horizontal[0],
            next_velocity * frame.delta_seconds,
            horizontal[2],
        ];
        let resolved = physics
            .resolve_kinematic_motion(scene, entity_id, desired)
            .map_err(CharacterMovementError::Physics)?;
        let next_transform = moved_transform(previous_transform, resolved)?;
        if (resolved[1] - desired[1]).abs() > 1.0e-6 {
            next_velocity = 0.0;
        }
        if !scene.set_entity_transform(entity_id, next_transform) {
            return Err(CharacterMovementError::MissingEntityOrCollider(entity_id));
        }

        let probe = physics.resolve_kinematic_motion(
            scene,
            entity_id,
            [0.0, -self.config.ground_probe_distance, 0.0],
        );
        let probe = match probe {
            Ok(value) => value,
            Err(error) => {
                let _ = scene.set_entity_transform(entity_id, previous_transform);
                return Err(CharacterMovementError::Physics(error));
            }
        };
        let grounded =
            probe[1] > -self.config.ground_probe_distance + 1.0e-6 && next_velocity <= 0.0;
        if grounded {
            next_velocity = 0.0;
            snap_to_ground(scene, entity_id, previous_transform, next_transform, probe)?;
        }

        self.entity_id = Some(entity_id);
        self.vertical_velocity = next_velocity;
        self.grounded = grounded;
        let horizontal_speed =
            (resolved[0] * resolved[0] + resolved[2] * resolved[2]).sqrt() / frame.delta_seconds;
        Ok(CharacterMovementSnapshot {
            horizontal_speed,
            grounded,
            vertical_velocity: next_velocity,
            jump_requested,
        })
    }
}

impl Default for CharacterMovementController {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_frame(frame: CharacterMovementFrame<'_>) -> Result<(), CharacterMovementError> {
    if !frame.delta_seconds.is_finite() || frame.delta_seconds <= 0.0 {
        return Err(CharacterMovementError::InvalidDeltaTime);
    }
    if !frame
        .forward
        .iter()
        .chain(frame.right.iter())
        .all(|value| value.is_finite())
    {
        return Err(CharacterMovementError::InvalidMovementBasis);
    }
    horizontal_unit(frame.forward).ok_or(CharacterMovementError::InvalidMovementBasis)?;
    horizontal_unit(frame.right).ok_or(CharacterMovementError::InvalidMovementBasis)?;
    Ok(())
}

fn movement_direction(frame: CharacterMovementFrame<'_>) -> [f32; 3] {
    let forward = horizontal_unit(frame.forward).expect("frame basis was validated");
    let right = horizontal_unit(frame.right).expect("frame basis was validated");
    let forward_input = (if frame.input.is_key_pressed(KeyCode::W) {
        1.0
    } else {
        0.0
    }) - (if frame.input.is_key_pressed(KeyCode::S) {
        1.0
    } else {
        0.0
    });
    let right_input = (if frame.input.is_key_pressed(KeyCode::D) {
        1.0
    } else {
        0.0
    }) - (if frame.input.is_key_pressed(KeyCode::A) {
        1.0
    } else {
        0.0
    });
    let mut direction = [
        forward[0] * forward_input + right[0] * right_input,
        0.0,
        forward[2] * forward_input + right[2] * right_input,
    ];
    let length = (direction[0] * direction[0] + direction[2] * direction[2]).sqrt();
    if length > 0.0 {
        direction[0] /= length;
        direction[2] /= length;
    }
    direction
}

fn movement_speed(config: CharacterMovementConfig, input: &InputState) -> f32 {
    if input.is_key_pressed(KeyCode::ShiftLeft) || input.is_key_pressed(KeyCode::ShiftRight) {
        config.run_speed
    } else {
        config.walk_speed
    }
}

fn vertical_velocity(
    config: CharacterMovementConfig,
    current: f32,
    grounded: bool,
    jump_requested: bool,
    delta_seconds: f32,
) -> Result<f32, CharacterMovementError> {
    let velocity = if jump_requested {
        config.jump_impulse
    } else if grounded {
        0.0
    } else {
        let gravity = if current <= 0.0 {
            config.gravity * config.fall_gravity_multiplier
        } else {
            config.gravity
        };
        current - gravity * delta_seconds
    };
    if velocity.is_finite() {
        Ok(velocity)
    } else {
        Err(CharacterMovementError::InvalidDeltaTime)
    }
}

fn moved_transform(
    previous: Transform3d,
    resolved: [f32; 3],
) -> Result<Transform3d, CharacterMovementError> {
    let mut translation = previous.translation();
    for (axis, displacement) in translation.iter_mut().zip(resolved) {
        *axis += displacement;
    }
    Transform3d::new(translation, previous.rotation(), previous.scale())
        .map_err(|_| CharacterMovementError::InvalidTransform)
}

fn snap_to_ground(
    scene: &mut Scene,
    entity_id: SceneEntityId,
    previous_transform: Transform3d,
    next_transform: Transform3d,
    probe: [f32; 3],
) -> Result<(), CharacterMovementError> {
    // Consume the safe downward probe displacement to avoid hovering within
    // the configured ground-probe tolerance.
    if probe[1] < 0.0 {
        let grounded_transform = match moved_transform(next_transform, [0.0, probe[1], 0.0]) {
            Ok(transform) => transform,
            Err(error) => {
                let _ = scene.set_entity_transform(entity_id, previous_transform);
                return Err(error);
            }
        };
        if !scene.set_entity_transform(entity_id, grounded_transform) {
            let _ = scene.set_entity_transform(entity_id, previous_transform);
            return Err(CharacterMovementError::MissingEntityOrCollider(entity_id));
        }
    }
    Ok(())
}

fn horizontal_unit(vector: [f32; 3]) -> Option<[f32; 3]> {
    let length = (vector[0] * vector[0] + vector[2] * vector[2]).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    Some([vector[0] / length, 0.0, vector[2] / length])
}

#[cfg(test)]
mod tests {
    use super::{
        CharacterMovementConfig, CharacterMovementController, CharacterMovementError,
        CharacterMovementFrame, vertical_velocity,
    };
    use zyne_core::{ButtonState, InputEvent, InputState, KeyCode};
    use zyne_math::{Aabb3, Transform3d};
    use zyne_physics::{KinematicMoveError, PhysicsWorld};
    use zyne_scene::{Collider3d, ColliderKind, CollisionFilter, Scene};

    fn setup() -> (Scene, zyne_scene::SceneEntityId) {
        let mut scene = Scene::new("Character movement").unwrap();
        let player = scene
            .spawn_entity(
                "Player",
                Transform3d::new([0.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            player,
            Some(Collider3d::new(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        let floor = scene
            .spawn_entity(
                "Floor",
                Transform3d::new([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            floor,
            Some(Collider3d::new(
                Aabb3::new([-10.0, -0.5, -10.0], [10.0, 0.5, 10.0]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        (scene, player)
    }

    fn press(input: &mut InputState, key: KeyCode) {
        input.process_event(InputEvent::Key {
            code: key,
            state: ButtonState::Pressed,
            repeat: false,
        });
    }

    #[test]
    fn rejects_invalid_config_and_delta_without_mutation() {
        assert_eq!(
            CharacterMovementConfig::new(0.0, 5.0, 5.0, 9.81, 0.025),
            Err(CharacterMovementError::InvalidConfiguration)
        );
        let (mut scene, player) = setup();
        let before = scene.entity_transform(player).unwrap();
        let mut controller = CharacterMovementController::new();
        let result = controller.update(
            &mut scene,
            &PhysicsWorld::new(),
            player,
            CharacterMovementFrame::new(
                &InputState::new(),
                [0.0, 0.0, -1.0],
                [1.0, 0.0, 0.0],
                f32::NAN,
            ),
        );
        assert_eq!(result, Err(CharacterMovementError::InvalidDeltaTime));
        assert_eq!(scene.entity_transform(player), Some(before));
        assert_eq!(controller.vertical_velocity(), 0.0);
    }

    #[test]
    fn diagonal_input_is_normalized() {
        let (mut scene, player) = setup();
        let mut input = InputState::new();
        press(&mut input, KeyCode::W);
        press(&mut input, KeyCode::D);
        let snapshot = CharacterMovementController::new()
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.1),
            )
            .unwrap();
        assert!((snapshot.horizontal_speed - 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn descending_uses_stronger_gravity_than_ascending() {
        let config = CharacterMovementConfig::default()
            .with_fall_gravity_multiplier(2.0)
            .unwrap();

        let ascending = vertical_velocity(config, 5.0, false, false, 0.1).unwrap();
        let descending = vertical_velocity(config, -1.0, false, false, 0.1).unwrap();

        assert!((ascending - 4.019).abs() < 1.0e-4);
        assert!((descending - -2.962).abs() < 1.0e-4);
    }

    #[test]
    fn fall_gravity_multiplier_rejects_invalid_values() {
        let config = CharacterMovementConfig::default();
        assert_eq!(
            config.with_fall_gravity_multiplier(0.0),
            Err(CharacterMovementError::InvalidConfiguration)
        );
        assert_eq!(
            config.with_fall_gravity_multiplier(f32::INFINITY),
            Err(CharacterMovementError::InvalidConfiguration)
        );
    }

    #[test]
    fn jump_on_first_update_works_when_character_spawns_grounded() {
        let (mut scene, player) = setup();
        let mut input = InputState::new();
        press(&mut input, KeyCode::Space);
        let mut controller = CharacterMovementController::new();

        let snapshot = controller
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();

        assert!(snapshot.jump_requested);
        assert!(snapshot.vertical_velocity > 0.0);
        assert!(!snapshot.grounded);
    }

    #[test]
    fn first_update_does_not_allow_jump_when_character_spawns_airborne() {
        let (mut scene, player) = setup();
        let airborne = Transform3d::new([0.0, 1.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(player, airborne));
        let mut input = InputState::new();
        press(&mut input, KeyCode::Space);
        let mut controller = CharacterMovementController::new();

        let snapshot = controller
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();

        assert!(!snapshot.jump_requested);
        assert!(!snapshot.grounded);
        assert!(snapshot.vertical_velocity < 0.0);
    }

    #[test]
    fn airborne_jump_press_is_consumed_before_landing_during_fixed_update_catch_up() {
        let (mut scene, player) = setup();
        let near_floor =
            Transform3d::new([0.0, 0.53, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(player, near_floor));

        let physics = PhysicsWorld::new();
        let mut input = InputState::new();
        press(&mut input, KeyCode::Space);
        let mut controller = CharacterMovementController::new();
        let landing_tick = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(!landing_tick.jump_requested);
        assert!(landing_tick.grounded);
        input.end_fixed_update();

        let catch_up_tick = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(
            !catch_up_tick.jump_requested,
            "an airborne press must not be buffered until a later catch-up tick lands"
        );
    }

    #[test]
    fn grounded_probe_and_edge_triggered_jump_work() {
        let (mut scene, player) = setup();
        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let idle = InputState::new();
        let first = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(first.grounded);

        let mut jump = InputState::new();
        press(&mut jump, KeyCode::Space);
        let launched = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&jump, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(launched.jump_requested);
        assert!(launched.vertical_velocity > 0.0);
        jump.end_fixed_update();
        jump.begin_frame();
        jump.process_event(InputEvent::Key {
            code: KeyCode::Space,
            state: ButtonState::Pressed,
            repeat: true,
        });
        let held = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&jump, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(!held.jump_requested);
    }

    #[test]
    fn jump_edge_only_launches_once_across_fixed_update_catch_up() {
        let (mut scene, player) = setup();
        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let mut input = InputState::new();
        press(&mut input, KeyCode::Space);

        let first = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.01),
            )
            .unwrap();
        assert!(first.jump_requested);
        input.end_fixed_update();

        for tick in 1..8 {
            let snapshot = controller
                .update(
                    &mut scene,
                    &physics,
                    player,
                    CharacterMovementFrame::new(&input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.01),
                )
                .unwrap();
            assert!(
                !snapshot.jump_requested,
                "the same frame edge must not launch another jump on catch-up tick {tick}"
            );
        }
    }

    #[test]
    fn walk_and_run_use_configured_speeds() {
        let (mut scene, player) = setup();
        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let idle = InputState::new();
        let grounded = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(grounded.grounded);

        let mut walk_input = InputState::new();
        press(&mut walk_input, KeyCode::W);
        let before_walk = scene.entity_transform(player).unwrap().translation();
        let walk = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&walk_input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.1),
            )
            .unwrap();
        let after_walk = scene.entity_transform(player).unwrap().translation();
        assert!((walk.horizontal_speed - 2.0).abs() < 1.0e-5);
        assert!((after_walk[2] - before_walk[2] + 0.2).abs() < 1.0e-5);

        let mut run_input = InputState::new();
        press(&mut run_input, KeyCode::W);
        press(&mut run_input, KeyCode::ShiftLeft);
        let before_run = scene.entity_transform(player).unwrap().translation();
        let run = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&run_input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.1),
            )
            .unwrap();
        let after_run = scene.entity_transform(player).unwrap().translation();
        assert!((run.horizontal_speed - 5.0).abs() < 1.0e-5);
        assert!((after_run[2] - before_run[2] + 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn jump_lands_and_can_be_triggered_again_after_key_release() {
        let (mut scene, player) = setup();
        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let mut input = InputState::new();
        let basis_forward = [0.0, 0.0, -1.0];
        let basis_right = [1.0, 0.0, 0.0];

        let grounded = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        assert!(grounded.grounded);

        press(&mut input, KeyCode::Space);
        let launched = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        assert!(launched.jump_requested);
        input.end_fixed_update();

        let mut landed = false;
        for _ in 0..120 {
            input.begin_frame();
            let snapshot = controller
                .update(
                    &mut scene,
                    &physics,
                    player,
                    CharacterMovementFrame::new(&input, basis_forward, basis_right, 0.016),
                )
                .unwrap();
            if snapshot.grounded {
                landed = true;
                break;
            }
        }
        assert!(landed, "the character should return to the floor");
        assert!(controller.is_grounded());
        assert_eq!(controller.vertical_velocity(), 0.0);

        input.begin_frame();
        input.process_event(InputEvent::Key {
            code: KeyCode::Space,
            state: ButtonState::Released,
            repeat: false,
        });
        controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, basis_forward, basis_right, 0.016),
            )
            .unwrap();

        input.begin_frame();
        press(&mut input, KeyCode::Space);
        let relaunched = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&input, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        assert!(relaunched.jump_requested);
        assert!(relaunched.vertical_velocity > 0.0);
    }

    #[test]
    fn controller_resolves_wall_blocking_and_allows_wall_sliding() {
        let (mut scene, player) = setup();
        let wall = scene
            .spawn_entity(
                "Wall",
                Transform3d::new([0.0, 0.0, -1.2], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            wall,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -1.0, -0.5], [2.0, 1.0, 0.5]).unwrap(),
                ColliderKind::Solid,
            )),
        );

        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let idle = InputState::new();
        assert!(
            controller
                .update(
                    &mut scene,
                    &physics,
                    player,
                    CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016,),
                )
                .unwrap()
                .grounded
        );

        let mut forward_input = InputState::new();
        press(&mut forward_input, KeyCode::W);
        let blocked = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&forward_input, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.2),
            )
            .unwrap();
        let blocked_position = scene.entity_transform(player).unwrap().translation();
        assert!(blocked.horizontal_speed < 2.0);
        assert!(blocked_position[2] > -0.31);

        let mut diagonal_input = InputState::new();
        press(&mut diagonal_input, KeyCode::W);
        press(&mut diagonal_input, KeyCode::D);
        let before_slide = scene.entity_transform(player).unwrap().translation();
        let sliding = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(
                    &diagonal_input,
                    [0.0, 0.0, -1.0],
                    [1.0, 0.0, 0.0],
                    0.1,
                ),
            )
            .unwrap();
        let after_slide = scene.entity_transform(player).unwrap().translation();
        assert!(sliding.horizontal_speed > 0.0);
        assert!(after_slide[0] > before_slide[0] + 0.1);
        assert!((after_slide[2] - before_slide[2]).abs() < 1.0e-5);
    }

    #[test]
    fn independent_controllers_keep_their_own_ground_and_jump_state() {
        let (mut scene, first_player) = setup();
        let second_player = scene
            .spawn_entity(
                "Second Player",
                Transform3d::new([3.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            second_player,
            Some(Collider3d::new(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
            )),
        );

        let physics = PhysicsWorld::new();
        let mut first_controller = CharacterMovementController::new();
        let mut second_controller = CharacterMovementController::new();
        let idle = InputState::new();
        let basis_forward = [0.0, 0.0, -1.0];
        let basis_right = [1.0, 0.0, 0.0];

        assert!(
            first_controller
                .update(
                    &mut scene,
                    &physics,
                    first_player,
                    CharacterMovementFrame::new(&idle, basis_forward, basis_right, 0.016,),
                )
                .unwrap()
                .grounded
        );
        assert!(
            second_controller
                .update(
                    &mut scene,
                    &physics,
                    second_player,
                    CharacterMovementFrame::new(&idle, basis_forward, basis_right, 0.016,),
                )
                .unwrap()
                .grounded
        );

        let mut jump_input = InputState::new();
        press(&mut jump_input, KeyCode::Space);
        let first = first_controller
            .update(
                &mut scene,
                &physics,
                first_player,
                CharacterMovementFrame::new(&jump_input, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        let second = second_controller
            .update(
                &mut scene,
                &physics,
                second_player,
                CharacterMovementFrame::new(&idle, basis_forward, basis_right, 0.016),
            )
            .unwrap();

        assert!(first.jump_requested);
        assert!(!first.grounded);
        assert!(second.grounded);
        assert_eq!(second.vertical_velocity, 0.0);
    }

    #[test]
    fn ground_probe_snaps_a_nearby_character_down_to_contact_skin() {
        let (mut scene, player) = setup();
        let near_floor =
            Transform3d::new([0.0, 0.52, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(player, near_floor));

        let mut controller = CharacterMovementController::new();
        let snapshot = controller
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(
                    &InputState::new(),
                    [0.0, 0.0, -1.0],
                    [1.0, 0.0, 0.0],
                    0.016,
                ),
            )
            .unwrap();

        let final_y = scene.entity_transform(player).unwrap().translation()[1];
        assert!(snapshot.grounded);
        assert!(
            (final_y - 0.5001).abs() < 2.0e-4,
            "expected the player to settle at the contact skin, got y={final_y}"
        );
    }

    #[test]
    fn trigger_colliders_do_not_support_the_character() {
        let mut scene = Scene::new("Trigger is not ground").unwrap();
        let player = scene
            .spawn_entity(
                "Player",
                Transform3d::new([0.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            player,
            Some(Collider3d::new(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        let trigger = scene
            .spawn_entity(
                "Trigger floor",
                Transform3d::new([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            trigger,
            Some(Collider3d::new(
                Aabb3::new([-10.0, -0.5, -10.0], [10.0, 0.5, 10.0]).unwrap(),
                ColliderKind::Trigger,
            )),
        );

        let snapshot = CharacterMovementController::new()
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(
                    &InputState::new(),
                    [0.0, 0.0, -1.0],
                    [1.0, 0.0, 0.0],
                    0.016,
                ),
            )
            .unwrap();

        assert!(!snapshot.grounded);
        assert!(snapshot.vertical_velocity < 0.0);
    }

    #[test]
    fn incompatible_collision_filter_does_not_support_the_character() {
        let mut scene = Scene::new("Filtered floor is not ground").unwrap();
        let player = scene
            .spawn_entity(
                "Player",
                Transform3d::new([0.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            player,
            Some(Collider3d::with_filter(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
                CollisionFilter::new(0b0001, 0b0001),
            )),
        );
        let floor = scene
            .spawn_entity(
                "Incompatible floor",
                Transform3d::new([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            floor,
            Some(Collider3d::with_filter(
                Aabb3::new([-10.0, -0.5, -10.0], [10.0, 0.5, 10.0]).unwrap(),
                ColliderKind::Solid,
                CollisionFilter::new(0b0010, 0b0010),
            )),
        );

        let snapshot = CharacterMovementController::new()
            .update(
                &mut scene,
                &PhysicsWorld::new(),
                player,
                CharacterMovementFrame::new(
                    &InputState::new(),
                    [0.0, 0.0, -1.0],
                    [1.0, 0.0, 0.0],
                    0.016,
                ),
            )
            .unwrap();

        assert!(!snapshot.grounded);
        assert!(snapshot.vertical_velocity < 0.0);
    }

    #[test]
    fn walking_fully_off_a_platform_transitions_to_airborne() {
        let mut scene = Scene::new("Platform edge").unwrap();
        let player = scene
            .spawn_entity(
                "Player",
                Transform3d::new([0.9, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            player,
            Some(Collider3d::new(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        let platform = scene
            .spawn_entity(
                "Platform",
                Transform3d::new([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            platform,
            Some(Collider3d::new(
                Aabb3::new([-1.0, -0.5, -1.0], [1.0, 0.5, 1.0]).unwrap(),
                ColliderKind::Solid,
            )),
        );

        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let basis_forward = [0.0, 0.0, -1.0];
        let basis_right = [1.0, 0.0, 0.0];
        let idle = InputState::new();
        let initial = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&idle, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        assert!(
            initial.grounded,
            "partial platform overlap should support the player"
        );

        let mut walk_off = InputState::new();
        press(&mut walk_off, KeyCode::D);
        let left_platform = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&walk_off, basis_forward, basis_right, 0.5),
            )
            .unwrap();
        assert!(!left_platform.grounded);

        let falling = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&idle, basis_forward, basis_right, 0.016),
            )
            .unwrap();
        assert!(!falling.grounded);
        assert!(falling.vertical_velocity < 0.0);
    }

    #[test]
    fn controller_rejects_a_different_entity_without_leaking_movement_state() {
        let (mut scene, first_player) = setup();
        let second_player = scene
            .spawn_entity(
                "Second Player",
                Transform3d::new([3.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            second_player,
            Some(Collider3d::new(
                Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
                ColliderKind::Solid,
            )),
        );

        let physics = PhysicsWorld::new();
        let idle = InputState::new();
        let frame = CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016);
        let mut controller = CharacterMovementController::new();
        controller
            .update(&mut scene, &physics, first_player, frame)
            .unwrap();
        let state_before = controller;
        let second_transform_before = scene.entity_transform(second_player).unwrap();

        let result = controller.update(&mut scene, &physics, second_player, frame);

        assert_eq!(
            result,
            Err(CharacterMovementError::ControllerEntityMismatch {
                expected: first_player,
                actual: second_player,
            })
        );
        assert_eq!(controller, state_before);
        assert_eq!(
            scene.entity_transform(second_player),
            Some(second_transform_before)
        );
    }

    #[test]
    fn character_movement_error_exposes_nested_physics_cause() {
        use std::error::Error;

        let (_, entity) = setup();
        let error = CharacterMovementError::Physics(
            KinematicMoveError::NonFiniteDisplacement(entity),
        );

        assert!(
            Error::source(&error)
                .and_then(|source| source.downcast_ref::<KinematicMoveError>())
                .is_some()
        );
    }

    #[test]
    fn despawned_character_is_rejected_without_mutating_controller_state() {
        let (mut scene, player) = setup();
        let physics = PhysicsWorld::new();
        let mut controller = CharacterMovementController::new();
        let idle = InputState::new();
        let initial = controller
            .update(
                &mut scene,
                &physics,
                player,
                CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
            )
            .unwrap();
        assert!(initial.grounded);
        let state_before = controller;

        assert!(scene.despawn_entity(player));
        let result = controller.update(
            &mut scene,
            &physics,
            player,
            CharacterMovementFrame::new(&idle, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.016),
        );
        assert_eq!(
            result,
            Err(CharacterMovementError::MissingEntityOrCollider(player))
        );
        assert_eq!(controller, state_before);
    }
}
