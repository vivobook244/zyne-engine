//! Renderer-neutral follow/aim camera mode state and transitions.

use std::fmt;

/// Gameplay camera framing mode. Inspection/orbit remains a separate controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThirdPersonCameraMode {
    Follow,
    Aim,
}

/// Camera framing parameters resolved independently from camera input and rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraModeParameters {
    /// Horizontal and vertical shoulder framing offsets in camera-relative world units.
    pub shoulder_offset: [f32; 2],
    /// Multiplier applied to the game's requested zoom distance by the integration layer.
    pub distance_multiplier: f32,
    /// Vertical field of view in radians.
    pub vertical_fov_radians: f32,
}

impl CameraModeParameters {
    /// Neutral follow framing using the standard third-person field of view.
    #[must_use]
    pub const fn follow_default() -> Self {
        Self {
            shoulder_offset: [0.0, 0.0],
            distance_multiplier: 1.0,
            vertical_fov_radians: 55.0_f32.to_radians(),
        }
    }

    /// Closer over-the-shoulder framing with a tighter field of view.
    #[must_use]
    pub const fn aim_default() -> Self {
        Self {
            shoulder_offset: [0.78, 0.08],
            distance_multiplier: 0.68,
            vertical_fov_radians: 42.0_f32.to_radians(),
        }
    }

    fn is_valid(self) -> bool {
        self.shoulder_offset.iter().all(|value| value.is_finite())
            && self.distance_multiplier.is_finite()
            && self.distance_multiplier > 0.0
            && self.vertical_fov_radians.is_finite()
            && self.vertical_fov_radians > 0.0
            && self.vertical_fov_radians < std::f32::consts::PI
    }

    fn lerp(self, destination: Self, amount: f32) -> Self {
        Self {
            shoulder_offset: [
                lerp(
                    self.shoulder_offset[0],
                    destination.shoulder_offset[0],
                    amount,
                ),
                lerp(
                    self.shoulder_offset[1],
                    destination.shoulder_offset[1],
                    amount,
                ),
            ],
            distance_multiplier: lerp(
                self.distance_multiplier,
                destination.distance_multiplier,
                amount,
            ),
            vertical_fov_radians: lerp(
                self.vertical_fov_radians,
                destination.vertical_fov_radians,
                amount,
            ),
        }
    }
}

impl Default for CameraModeParameters {
    fn default() -> Self {
        Self::follow_default()
    }
}

/// Validated settings for the initial Follow and Aim gameplay modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraModeConfig {
    pub follow: CameraModeParameters,
    pub aim: CameraModeParameters,
    /// Linear transition duration in seconds. Zero switches immediately.
    pub transition_seconds: f32,
}

impl Default for CameraModeConfig {
    fn default() -> Self {
        Self {
            follow: CameraModeParameters::follow_default(),
            aim: CameraModeParameters::aim_default(),
            transition_seconds: 0.22,
        }
    }
}

impl CameraModeConfig {
    /// Validates all mode values before they can affect transition state.
    ///
    /// # Errors
    /// Returns [`CameraModeError::InvalidParameters`] for invalid framing values
    /// or [`CameraModeError::InvalidTransitionDuration`] for an invalid duration.
    pub fn validate(self) -> Result<Self, CameraModeError> {
        if !self.follow.is_valid() || !self.aim.is_valid() {
            return Err(CameraModeError::InvalidParameters);
        }
        if !self.transition_seconds.is_finite() || self.transition_seconds < 0.0 {
            return Err(CameraModeError::InvalidTransitionDuration);
        }
        Ok(self)
    }

    fn parameters(self, mode: ThirdPersonCameraMode) -> CameraModeParameters {
        match mode {
            ThirdPersonCameraMode::Follow => self.follow,
            ThirdPersonCameraMode::Aim => self.aim,
        }
    }
}

/// Errors produced by the renderer-neutral camera mode state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraModeError {
    InvalidParameters,
    InvalidTransitionDuration,
    InvalidDeltaSeconds,
}

impl fmt::Display for CameraModeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidParameters => {
                "camera mode parameters must be finite and within valid ranges"
            }
            Self::InvalidTransitionDuration => {
                "camera mode transition duration must be finite and non-negative"
            }
            Self::InvalidDeltaSeconds => "camera mode delta time must be finite and non-negative",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for CameraModeError {}

/// Deterministic, interruptible transition state for Follow and Aim framing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraModeState {
    current_mode: ThirdPersonCameraMode,
    target_mode: ThirdPersonCameraMode,
    start: CameraModeParameters,
    target: CameraModeParameters,
    current: CameraModeParameters,
    elapsed_seconds: f32,
    duration_seconds: f32,
}

impl Default for CameraModeState {
    fn default() -> Self {
        let parameters = CameraModeParameters::follow_default();
        Self {
            current_mode: ThirdPersonCameraMode::Follow,
            target_mode: ThirdPersonCameraMode::Follow,
            start: parameters,
            target: parameters,
            current: parameters,
            elapsed_seconds: 0.0,
            duration_seconds: 0.0,
        }
    }
}

impl CameraModeState {
    /// Creates a Follow state using the supplied validated mode configuration.
    ///
    /// This allows a camera controller with a custom legacy Follow FOV to seed
    /// the transition state without a discontinuity on the first Aim request.
    ///
    /// # Errors
    ///
    /// Returns a mode configuration validation error without creating state.
    pub fn with_config(config: CameraModeConfig) -> Result<Self, CameraModeError> {
        let parameters = config.validate()?.follow;
        Ok(Self {
            current_mode: ThirdPersonCameraMode::Follow,
            target_mode: ThirdPersonCameraMode::Follow,
            start: parameters,
            target: parameters,
            current: parameters,
            elapsed_seconds: 0.0,
            duration_seconds: 0.0,
        })
    }

    /// Returns the last fully reached mode. During a transition this remains the
    /// source mode until the destination has been reached.
    #[must_use]
    pub const fn current_mode(&self) -> ThirdPersonCameraMode {
        self.current_mode
    }

    /// Returns the requested destination mode.
    #[must_use]
    pub const fn target_mode(&self) -> ThirdPersonCameraMode {
        self.target_mode
    }

    /// Returns the currently interpolated framing parameters.
    #[must_use]
    pub const fn parameters(&self) -> CameraModeParameters {
        self.current
    }

    /// Returns whether a mode transition is still in progress.
    #[must_use]
    pub const fn is_transitioning(&self) -> bool {
        self.elapsed_seconds < self.duration_seconds
    }

    /// Requests a mode change. An interrupted transition starts at its current
    /// interpolated value, never at the previous endpoint.
    ///
    /// Invalid settings leave the complete state unchanged.
    ///
    /// # Errors
    /// Returns a [`CameraModeError`] when the configuration contains invalid values.
    pub fn request_mode(
        &mut self,
        mode: ThirdPersonCameraMode,
        config: CameraModeConfig,
    ) -> Result<(), CameraModeError> {
        let config = config.validate()?;
        if mode == self.target_mode {
            return Ok(());
        }

        let destination = config.parameters(mode);
        self.start = self.current;
        self.target = destination;
        self.target_mode = mode;
        self.elapsed_seconds = 0.0;
        self.duration_seconds = config.transition_seconds;
        if self.duration_seconds == 0.0 {
            self.current = destination;
            self.current_mode = mode;
            self.start = destination;
            self.elapsed_seconds = 0.0;
        }
        Ok(())
    }

    /// Advances the transition by elapsed seconds using absolute linear progress.
    /// Invalid delta time leaves state unchanged; zero delta is a no-op.
    ///
    /// # Errors
    /// Returns [`CameraModeError::InvalidDeltaSeconds`] for non-finite or negative delta time.
    pub fn update(&mut self, delta_seconds: f32) -> Result<CameraModeParameters, CameraModeError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(CameraModeError::InvalidDeltaSeconds);
        }
        if delta_seconds == 0.0 || !self.is_transitioning() {
            return Ok(self.current);
        }

        let elapsed = (self.elapsed_seconds + delta_seconds).min(self.duration_seconds);
        let progress = elapsed / self.duration_seconds;
        let next = self.start.lerp(self.target, progress);
        self.elapsed_seconds = elapsed;
        self.current = next;
        if elapsed >= self.duration_seconds {
            self.current_mode = self.target_mode;
            self.current = self.target;
            self.start = self.target;
        }
        Ok(self.current)
    }
}

fn lerp(start: f32, end: f32, amount: f32) -> f32 {
    start + (end - start) * amount
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f32, right: f32) {
        assert!((left - right).abs() <= 1.0e-5, "{left} != {right}");
    }

    #[test]
    fn defaults_to_follow_mode() {
        let state = CameraModeState::default();
        assert_eq!(state.current_mode(), ThirdPersonCameraMode::Follow);
        assert_eq!(state.target_mode(), ThirdPersonCameraMode::Follow);
        assert!(!state.is_transitioning());
        assert_eq!(state.parameters(), CameraModeParameters::follow_default());
    }

    #[test]
    fn aim_default_uses_tighter_over_the_shoulder_framing() {
        let follow = CameraModeParameters::follow_default();
        let aim = CameraModeParameters::aim_default();

        assert!(aim.distance_multiplier < 0.75);
        assert!(aim.distance_multiplier < follow.distance_multiplier);
        assert!(aim.vertical_fov_radians < follow.vertical_fov_radians);
        assert!(aim.shoulder_offset[0] > 0.7);
        assert!(aim.shoulder_offset[1] > 0.0);
    }

    #[test]
    fn configured_follow_state_uses_custom_initial_parameters() {
        let config = CameraModeConfig {
            follow: CameraModeParameters {
                vertical_fov_radians: 1.0,
                ..CameraModeParameters::follow_default()
            },
            ..CameraModeConfig::default()
        };
        let state = CameraModeState::with_config(config).unwrap();
        assert_eq!(state.parameters(), config.follow);
        assert_eq!(state.current_mode(), ThirdPersonCameraMode::Follow);
    }

    #[test]
    fn follow_to_aim_and_back_are_continuous() {
        let config = CameraModeConfig::default();
        let mut state = CameraModeState::default();
        let initial = state.parameters();
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        assert_eq!(state.parameters(), initial);
        let middle = state.update(config.transition_seconds / 2.0).unwrap();
        close(
            middle.shoulder_offset[0],
            config.aim.shoulder_offset[0] / 2.0,
        );
        state.update(config.transition_seconds / 2.0).unwrap();
        assert_eq!(state.current_mode(), ThirdPersonCameraMode::Aim);
        assert_eq!(state.parameters(), config.aim);

        state
            .request_mode(ThirdPersonCameraMode::Follow, config)
            .unwrap();
        state.update(config.transition_seconds).unwrap();
        assert_eq!(state.current_mode(), ThirdPersonCameraMode::Follow);
        assert_eq!(state.parameters(), config.follow);
    }

    #[test]
    fn transition_is_partition_independent_and_does_not_overshoot() {
        let config = CameraModeConfig::default();
        let mut one_step = CameraModeState::default();
        let mut many_steps = CameraModeState::default();
        one_step
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        many_steps
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        let one = one_step.update(0.11).unwrap();
        many_steps.update(0.03).unwrap();
        many_steps.update(0.04).unwrap();
        let many = many_steps.update(0.04).unwrap();
        close(one.shoulder_offset[0], many.shoulder_offset[0]);
        close(one.distance_multiplier, many.distance_multiplier);
        assert!(one.shoulder_offset[0] <= config.aim.shoulder_offset[0]);
        one_step.update(100.0).unwrap();
        assert_eq!(one_step.parameters(), config.aim);
    }

    #[test]
    fn interruption_starts_from_current_interpolated_value() {
        let config = CameraModeConfig::default();
        let mut state = CameraModeState::default();
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        let before = state.update(0.08).unwrap();
        state
            .request_mode(ThirdPersonCameraMode::Follow, config)
            .unwrap();
        assert_eq!(state.parameters(), before);
        assert_eq!(state.target_mode(), ThirdPersonCameraMode::Follow);
        state.update(config.transition_seconds).unwrap();
        assert_eq!(state.parameters(), config.follow);
    }

    #[test]
    fn repeated_target_request_is_idempotent() {
        let config = CameraModeConfig::default();
        let mut state = CameraModeState::default();
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        state.update(0.08).unwrap();
        let before = state;
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        assert_eq!(state, before);
    }

    #[test]
    fn zero_delta_is_stable_and_large_delta_converges() {
        let config = CameraModeConfig::default();
        let mut state = CameraModeState::default();
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        let before = state;
        state.update(0.0).unwrap();
        assert_eq!(state, before);
        state.update(100.0).unwrap();
        assert_eq!(state.parameters(), config.aim);
        assert!(!state.is_transitioning());
    }

    #[test]
    fn invalid_settings_and_delta_preserve_state() {
        let mut state = CameraModeState::default();
        let before = state;
        let invalid = CameraModeConfig {
            transition_seconds: f32::NAN,
            ..CameraModeConfig::default()
        };
        assert_eq!(
            state.request_mode(ThirdPersonCameraMode::Aim, invalid),
            Err(CameraModeError::InvalidTransitionDuration)
        );
        assert_eq!(state, before);

        state
            .request_mode(ThirdPersonCameraMode::Aim, CameraModeConfig::default())
            .unwrap();
        let before = state;
        assert_eq!(
            state.update(f32::NAN),
            Err(CameraModeError::InvalidDeltaSeconds)
        );
        assert_eq!(state, before);
    }

    #[test]
    fn zero_duration_switches_immediately() {
        let config = CameraModeConfig {
            transition_seconds: 0.0,
            ..CameraModeConfig::default()
        };
        let mut state = CameraModeState::default();
        state
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        assert_eq!(state.current_mode(), ThirdPersonCameraMode::Aim);
        assert_eq!(state.parameters(), config.aim);
        assert!(!state.is_transitioning());
    }
}
