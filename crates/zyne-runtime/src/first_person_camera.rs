//! Renderer-neutral first-person gameplay camera control.

use std::fmt;

use zyne_core::{InputState, MouseButton};
use zyne_math::{Camera3d, CameraError};

const DEFAULT_FOV: f32 = 75.0_f32.to_radians();
// Keep the eye point just in front of the character's head geometry.
const DEFAULT_EYE_FORWARD_OFFSET: f32 = 0.25;

/// Validated settings for a first-person eye camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirstPersonCameraConfig {
    /// Camera position relative to the controlled character's root transform.
    pub eye_offset: [f32; 3],
    /// Initial horizontal look heading in radians.
    pub initial_yaw: f32,
    /// Initial vertical look angle in radians.
    pub initial_pitch: f32,
    /// Mouse sensitivity in radians per cursor unit.
    pub look_sensitivity: f32,
    /// Inclusive vertical look limits in radians.
    pub min_pitch: f32,
    /// Inclusive vertical look limits in radians.
    pub max_pitch: f32,
    /// Vertical perspective field of view in radians.
    pub vertical_fov_radians: f32,
    /// Perspective near clip plane.
    pub near: f32,
    /// Perspective far clip plane.
    pub far: f32,
}

impl Default for FirstPersonCameraConfig {
    fn default() -> Self {
        Self {
            eye_offset: [0.0, 1.58, 0.08],
            initial_yaw: 0.0,
            initial_pitch: 0.0,
            look_sensitivity: 0.004,
            min_pitch: -1.45,
            max_pitch: 1.45,
            vertical_fov_radians: DEFAULT_FOV,
            near: 0.1,
            far: 2_000.0,
        }
    }
}

/// Errors returned by the first-person camera controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FirstPersonCameraError {
    NonFiniteConfig,
    InvalidPitchRange,
    InvalidSensitivity,
    InvalidFieldOfView,
    InvalidClipPlanes,
    InvalidCharacterPosition,
    InvalidAspectRatio,
    Camera(CameraError),
}

impl fmt::Display for FirstPersonCameraError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteConfig => {
                formatter.write_str("first-person camera settings must be finite")
            }
            Self::InvalidPitchRange => formatter
                .write_str("first-person pitch limits must be ordered within (-pi/2, pi/2)"),
            Self::InvalidSensitivity => {
                formatter.write_str("first-person look sensitivity must not be negative")
            }
            Self::InvalidFieldOfView => {
                formatter.write_str("first-person vertical field of view must be inside (0, pi)")
            }
            Self::InvalidClipPlanes => formatter
                .write_str("first-person near/far clip planes must be positive and ordered"),
            Self::InvalidCharacterPosition => {
                formatter.write_str("first-person character position must be finite")
            }
            Self::InvalidAspectRatio => {
                formatter.write_str("first-person camera aspect ratio must be finite and positive")
            }
            Self::Camera(error) => {
                write!(
                    formatter,
                    "first-person camera construction failed: {error}"
                )
            }
        }
    }
}

impl std::error::Error for FirstPersonCameraError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Camera(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CameraError> for FirstPersonCameraError {
    fn from(error: CameraError) -> Self {
        Self::Camera(error)
    }
}

/// Eye-level gameplay camera with independent yaw/pitch look.
///
/// The camera follows the supplied character root position and adds the
/// configured eye anchor. Right-mouse drag adjusts the view; the controller
/// does not rotate the character or decide movement policy. The game owns
/// those decisions and can use the horizontal movement basis before its
/// fixed-update movement step.
#[derive(Debug, Clone)]
pub struct FirstPersonCameraController {
    config: FirstPersonCameraConfig,
    yaw: f32,
    pitch: f32,
    last_cursor_position: Option<(f64, f64)>,
}

impl FirstPersonCameraController {
    /// Creates a first-person camera with default settings.
    ///
    /// # Errors
    /// Returns an error if the initial character position, aspect ratio, or
    /// default camera settings are invalid.
    pub fn new(
        character_position: [f32; 3],
        aspect_ratio: f32,
    ) -> Result<Self, FirstPersonCameraError> {
        Self::with_config(
            character_position,
            aspect_ratio,
            FirstPersonCameraConfig::default(),
        )
    }

    /// Creates a first-person camera with explicit validated settings.
    ///
    /// # Errors
    /// Returns an error if the settings or initial camera pose are invalid.
    pub fn with_config(
        character_position: [f32; 3],
        aspect_ratio: f32,
        config: FirstPersonCameraConfig,
    ) -> Result<Self, FirstPersonCameraError> {
        validate_config(config)?;
        let controller = Self {
            config,
            yaw: config.initial_yaw,
            pitch: config.initial_pitch,
            last_cursor_position: None,
        };
        controller.camera_at(character_position, aspect_ratio)?;
        Ok(controller)
    }

    /// Applies right-mouse look input without changing the character transform.
    ///
    /// Input is staged and committed only after the resulting angles have been
    /// validated, so an invalid cursor delta cannot poison the controller.
    ///
    /// # Errors
    /// Returns an error when input produces non-finite look angles.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn update_input(&mut self, input: &InputState) -> Result<(), FirstPersonCameraError> {
        let mut next_yaw = self.yaw;
        let mut next_pitch = self.pitch;
        let cursor = input.cursor_position();
        let mut next_cursor = None;

        if let Some((x, y)) = cursor.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            if input.is_mouse_pressed(MouseButton::Right)
                && !input.just_mouse_pressed(MouseButton::Right)
            {
                if let Some((last_x, last_y)) = self.last_cursor_position {
                    let delta_x = (x - last_x) as f32;
                    let delta_y = (y - last_y) as f32;
                    next_yaw -= delta_x * self.config.look_sensitivity;
                    next_pitch = (next_pitch + delta_y * self.config.look_sensitivity)
                        .clamp(self.config.min_pitch, self.config.max_pitch);
                }
            }
            next_cursor = Some((x, y));
        }

        if !next_yaw.is_finite() || !next_pitch.is_finite() {
            return Err(FirstPersonCameraError::NonFiniteConfig);
        }

        self.yaw = next_yaw;
        self.pitch = next_pitch;
        self.last_cursor_position = next_cursor;
        Ok(())
    }

    /// Builds the eye-level camera at the supplied character root position.
    ///
    /// The aspect ratio is supplied per render so viewport resizing does not
    /// require mutating controller state.
    ///
    /// # Errors
    /// Returns an error for an invalid character position, aspect ratio, or
    /// resulting camera.
    pub fn camera_at(
        &self,
        character_position: [f32; 3],
        aspect_ratio: f32,
    ) -> Result<Camera3d, FirstPersonCameraError> {
        if !character_position.iter().all(|value| value.is_finite()) {
            return Err(FirstPersonCameraError::InvalidCharacterPosition);
        }
        if !aspect_ratio.is_finite() || aspect_ratio <= 0.0 {
            return Err(FirstPersonCameraError::InvalidAspectRatio);
        }

        let horizontal_forward = self.movement_forward();
        let position = [
            character_position[0]
                + self.config.eye_offset[0]
                + horizontal_forward[0] * DEFAULT_EYE_FORWARD_OFFSET,
            character_position[1] + self.config.eye_offset[1],
            character_position[2]
                + self.config.eye_offset[2]
                + horizontal_forward[2] * DEFAULT_EYE_FORWARD_OFFSET,
        ];
        if !position.iter().all(|value| value.is_finite()) {
            return Err(FirstPersonCameraError::InvalidCharacterPosition);
        }

        let forward = self.look_direction();
        let target = [
            position[0] + forward[0],
            position[1] + forward[1],
            position[2] + forward[2],
        ];

        Ok(Camera3d::new(
            position,
            target,
            [0.0, 1.0, 0.0],
            self.config.vertical_fov_radians,
            aspect_ratio,
            self.config.near,
            self.config.far,
        )?)
    }

    /// Returns the current horizontal heading in radians.
    #[must_use]
    pub const fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Returns the current vertical look angle in radians.
    #[must_use]
    pub const fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Synchronizes the horizontal view heading with an externally controlled
    /// character heading without changing the independent vertical look angle.
    ///
    /// Non-finite values are ignored so invalid game state cannot poison the
    /// camera controller.
    pub fn set_yaw(&mut self, yaw: f32) {
        if yaw.is_finite() {
            self.yaw = yaw.rem_euclid(std::f32::consts::TAU);
        }
    }

    /// Returns the horizontal look direction for character movement.
    #[must_use]
    pub fn movement_forward(&self) -> [f32; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        [-sin_yaw, 0.0, -cos_yaw]
    }

    /// Returns the horizontal right direction for character movement.
    #[must_use]
    pub fn movement_right(&self) -> [f32; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        [cos_yaw, 0.0, -sin_yaw]
    }

    /// Returns the full three-dimensional look direction.
    #[must_use]
    pub fn look_direction(&self) -> [f32; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        [-sin_yaw * cos_pitch, sin_pitch, -cos_yaw * cos_pitch]
    }
}

fn validate_config(config: FirstPersonCameraConfig) -> Result<(), FirstPersonCameraError> {
    if !config
        .eye_offset
        .iter()
        .chain(
            [
                config.initial_yaw,
                config.initial_pitch,
                config.look_sensitivity,
                config.min_pitch,
                config.max_pitch,
                config.vertical_fov_radians,
                config.near,
                config.far,
            ]
            .iter(),
        )
        .all(|value| value.is_finite())
    {
        return Err(FirstPersonCameraError::NonFiniteConfig);
    }
    if config.min_pitch >= config.max_pitch
        || config.min_pitch <= -std::f32::consts::FRAC_PI_2
        || config.max_pitch >= std::f32::consts::FRAC_PI_2
        || config.initial_pitch < config.min_pitch
        || config.initial_pitch > config.max_pitch
    {
        return Err(FirstPersonCameraError::InvalidPitchRange);
    }
    if config.look_sensitivity < 0.0 {
        return Err(FirstPersonCameraError::InvalidSensitivity);
    }
    if config.vertical_fov_radians <= 0.0 || config.vertical_fov_radians >= std::f32::consts::PI {
        return Err(FirstPersonCameraError::InvalidFieldOfView);
    }
    if config.near <= 0.0 || config.far <= config.near {
        return Err(FirstPersonCameraError::InvalidClipPlanes);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FirstPersonCameraConfig, FirstPersonCameraController, FirstPersonCameraError};
    use zyne_core::{ButtonState, InputEvent, InputState, MouseButton};

    #[test]
    fn camera_origin_tracks_the_configured_eye_anchor() {
        let controller = FirstPersonCameraController::new([2.0, 3.0, 4.0], 16.0 / 9.0)
            .expect("controller should be valid");
        let camera = controller
            .camera_at([2.0, 3.0, 4.0], 16.0 / 9.0)
            .expect("camera should be valid");
        assert_eq!(camera.position(), [2.0, 4.58, 3.83]);
    }

    #[test]
    fn camera_eye_anchor_is_offset_in_front_of_the_head_without_pitch_drift() {
        let controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        let camera = controller
            .camera_at([0.0; 3], 1.0)
            .expect("camera should be valid");
        assert!((camera.position()[2] + 0.17).abs() < 1.0e-6);
        assert!((camera.position()[1] - 1.58).abs() < 1.0e-6);
    }

    #[test]
    fn camera_looks_along_the_configured_heading() {
        let config = FirstPersonCameraConfig {
            initial_yaw: std::f32::consts::PI,
            ..FirstPersonCameraConfig::default()
        };
        let controller = FirstPersonCameraController::with_config([0.0; 3], 1.0, config)
            .expect("controller should be valid");
        let camera = controller
            .camera_at([0.0; 3], 1.0)
            .expect("camera should be valid");
        assert!(camera.target()[2] > camera.position()[2]);
        assert!(camera.target()[0].abs() < 1.0e-5);
    }

    #[test]
    fn mouse_look_changes_yaw_and_clamps_pitch() {
        let mut controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        let mut input = InputState::new();
        input.process_event(InputEvent::CursorMoved { x: 10.0, y: 10.0 });
        input.process_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            state: ButtonState::Pressed,
        });
        controller
            .update_input(&input)
            .expect("initial input is valid");
        input.begin_frame();
        input.process_event(InputEvent::CursorMoved {
            x: 110.0,
            y: 10_000.0,
        });
        controller
            .update_input(&input)
            .expect("look input is valid");
        assert!(controller.yaw() < 0.0);
        assert_eq!(controller.pitch(), 1.45);
    }

    #[test]
    fn set_yaw_synchronizes_heading_without_changing_pitch() {
        let mut controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        let mut input = InputState::new();
        input.process_event(InputEvent::CursorMoved { x: 0.0, y: 0.0 });
        input.process_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            state: ButtonState::Pressed,
        });
        controller.update_input(&input).expect("input is valid");
        input.begin_frame();
        input.process_event(InputEvent::CursorMoved { x: 0.0, y: 100.0 });
        controller
            .update_input(&input)
            .expect("look input is valid");
        let pitch = controller.pitch();

        controller.set_yaw(std::f32::consts::PI);

        assert!((controller.yaw() - std::f32::consts::PI).abs() < 1.0e-6);
        assert_eq!(controller.pitch(), pitch);
    }

    #[test]
    fn set_yaw_ignores_non_finite_heading() {
        let mut controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        controller.set_yaw(f32::NAN);
        assert_eq!(controller.yaw(), 0.0);
    }

    #[test]
    fn cursor_motion_without_right_mouse_does_not_change_view() {
        let mut controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        let mut input = InputState::new();
        input.process_event(InputEvent::CursorMoved { x: 0.0, y: 0.0 });
        input.process_event(InputEvent::CursorMoved { x: 100.0, y: 50.0 });
        controller.update_input(&input).expect("input is valid");
        assert_eq!(controller.yaw(), 0.0);
        assert_eq!(controller.pitch(), 0.0);
    }

    #[test]
    fn invalid_configuration_is_rejected() {
        let config = FirstPersonCameraConfig {
            min_pitch: 1.0,
            max_pitch: 0.5,
            ..FirstPersonCameraConfig::default()
        };
        assert!(matches!(
            FirstPersonCameraController::with_config([0.0; 3], 1.0, config),
            Err(FirstPersonCameraError::InvalidPitchRange)
        ));
    }

    #[test]
    fn camera_rejects_invalid_aspect_ratio() {
        let controller =
            FirstPersonCameraController::new([0.0; 3], 1.0).expect("controller should be valid");
        assert!(matches!(
            controller.camera_at([0.0; 3], 0.0),
            Err(FirstPersonCameraError::InvalidAspectRatio)
        ));
    }
}
