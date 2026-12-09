//! Deterministic, renderer-neutral character animation state resolution.
//!
//! This module consumes movement facts supplied by the caller. It does not
//! own movement, physics, gravity, or ground-contact detection.

use std::fmt;

/// The locomotion or airborne animation state selected for a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterAnimationState {
    /// The character is grounded and below the walk-speed threshold.
    Idle,
    /// The character is grounded and moving below the run-speed threshold.
    Walk,
    /// The character is grounded and moving at or above the run-speed threshold.
    Run,
    /// The character is airborne and moving upward, or has a grounded jump request.
    Jump,
    /// The character is airborne and not moving upward.
    Fall,
}

/// Immutable movement facts supplied by the owning movement system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterMovementSnapshot {
    /// Horizontal speed in world units per second.
    pub horizontal_speed: f32,
    /// Whether the movement system currently reports ground contact.
    pub grounded: bool,
    /// Vertical velocity in world units per second; positive is rising.
    pub vertical_velocity: f32,
    /// Whether a jump was requested for this update.
    pub jump_requested: bool,
}

/// Errors produced by state-machine configuration or movement input validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterAnimationStateError {
    /// The walk threshold is NaN or infinite.
    NonFiniteWalkSpeedThreshold,
    /// The walk threshold is negative.
    NegativeWalkSpeedThreshold,
    /// The run threshold is NaN or infinite.
    NonFiniteRunSpeedThreshold,
    /// The run threshold is negative.
    NegativeRunSpeedThreshold,
    /// The run threshold must be greater than the walk threshold.
    RunThresholdNotGreaterThanWalk,
    /// Horizontal speed is NaN or infinite.
    NonFiniteHorizontalSpeed,
    /// Horizontal speed is negative.
    NegativeHorizontalSpeed,
    /// Vertical velocity is NaN or infinite.
    NonFiniteVerticalVelocity,
}

impl fmt::Display for CharacterAnimationStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NonFiniteWalkSpeedThreshold => "walk speed threshold must be finite",
            Self::NegativeWalkSpeedThreshold => "walk speed threshold must not be negative",
            Self::NonFiniteRunSpeedThreshold => "run speed threshold must be finite",
            Self::NegativeRunSpeedThreshold => "run speed threshold must not be negative",
            Self::RunThresholdNotGreaterThanWalk => {
                "run speed threshold must be greater than walk speed threshold"
            }
            Self::NonFiniteHorizontalSpeed => "horizontal speed must be finite",
            Self::NegativeHorizontalSpeed => "horizontal speed must not be negative",
            Self::NonFiniteVerticalVelocity => "vertical velocity must be finite",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for CharacterAnimationStateError {}

/// Validated horizontal-speed thresholds for grounded locomotion selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterAnimationStateConfig {
    walk_speed_threshold: f32,
    run_speed_threshold: f32,
}

impl CharacterAnimationStateConfig {
    /// Creates a configuration after validating both thresholds.
    ///
    /// # Errors
    ///
    /// Returns an error when either threshold is non-finite or negative, or
    /// when the run threshold is not strictly greater than the walk threshold.
    pub fn new(
        walk_speed_threshold: f32,
        run_speed_threshold: f32,
    ) -> Result<Self, CharacterAnimationStateError> {
        if !walk_speed_threshold.is_finite() {
            return Err(CharacterAnimationStateError::NonFiniteWalkSpeedThreshold);
        }
        if walk_speed_threshold < 0.0 {
            return Err(CharacterAnimationStateError::NegativeWalkSpeedThreshold);
        }
        if !run_speed_threshold.is_finite() {
            return Err(CharacterAnimationStateError::NonFiniteRunSpeedThreshold);
        }
        if run_speed_threshold < 0.0 {
            return Err(CharacterAnimationStateError::NegativeRunSpeedThreshold);
        }
        if run_speed_threshold <= walk_speed_threshold {
            return Err(CharacterAnimationStateError::RunThresholdNotGreaterThanWalk);
        }

        Ok(Self {
            walk_speed_threshold,
            run_speed_threshold,
        })
    }

    /// Returns the minimum grounded speed that selects Walk.
    #[must_use]
    pub const fn walk_speed_threshold(self) -> f32 {
        self.walk_speed_threshold
    }

    /// Returns the minimum grounded speed that selects Run.
    #[must_use]
    pub const fn run_speed_threshold(self) -> f32 {
        self.run_speed_threshold
    }
}

impl Default for CharacterAnimationStateConfig {
    /// Uses the documented defaults: 0.1 for walking and 3.0 for running.
    fn default() -> Self {
        Self {
            walk_speed_threshold: 0.1,
            run_speed_threshold: 3.0,
        }
    }
}

/// Resolves one deterministic animation state from caller-owned movement facts.
///
/// Airborne state has priority over horizontal locomotion. A grounded jump
/// request selects Jump for this update without changing the supplied movement
/// facts. Grounded locomotion uses exact threshold comparisons.
///
/// # Errors
///
/// Returns an error when horizontal speed is negative or non-finite, or when
/// vertical velocity is non-finite. Configuration values are validated by
/// [`CharacterAnimationStateConfig::new`].
pub fn resolve_character_animation_state(
    movement: CharacterMovementSnapshot,
    config: CharacterAnimationStateConfig,
) -> Result<CharacterAnimationState, CharacterAnimationStateError> {
    if !movement.horizontal_speed.is_finite() {
        return Err(CharacterAnimationStateError::NonFiniteHorizontalSpeed);
    }
    if movement.horizontal_speed < 0.0 {
        return Err(CharacterAnimationStateError::NegativeHorizontalSpeed);
    }
    if !movement.vertical_velocity.is_finite() {
        return Err(CharacterAnimationStateError::NonFiniteVerticalVelocity);
    }

    if !movement.grounded {
        return Ok(if movement.vertical_velocity > 0.0 {
            CharacterAnimationState::Jump
        } else {
            CharacterAnimationState::Fall
        });
    }

    if movement.jump_requested {
        return Ok(CharacterAnimationState::Jump);
    }

    Ok(if movement.horizontal_speed < config.walk_speed_threshold {
        CharacterAnimationState::Idle
    } else if movement.horizontal_speed < config.run_speed_threshold {
        CharacterAnimationState::Walk
    } else {
        CharacterAnimationState::Run
    })
}

#[cfg(test)]
mod tests {
    use super::{
        CharacterAnimationState as State, CharacterAnimationStateConfig as Config,
        CharacterAnimationStateError as Error, CharacterMovementSnapshot as Movement,
        resolve_character_animation_state as resolve,
    };

    fn movement(horizontal_speed: f32, grounded: bool, vertical_velocity: f32) -> Movement {
        Movement {
            horizontal_speed,
            grounded,
            vertical_velocity,
            jump_requested: false,
        }
    }

    #[test]
    fn default_thresholds_match_the_design_contract() {
        let config = Config::default();
        assert_eq!(config.walk_speed_threshold(), 0.1);
        assert_eq!(config.run_speed_threshold(), 3.0);
    }

    #[test]
    fn accepts_valid_custom_thresholds_including_zero_walk_threshold() {
        let config = Config::new(0.0, 2.0).unwrap();
        assert_eq!(config.walk_speed_threshold(), 0.0);
        assert_eq!(config.run_speed_threshold(), 2.0);
    }

    #[test]
    fn rejects_non_finite_and_negative_thresholds() {
        assert_eq!(
            Config::new(f32::NAN, 3.0),
            Err(Error::NonFiniteWalkSpeedThreshold)
        );
        assert_eq!(
            Config::new(f32::INFINITY, 3.0),
            Err(Error::NonFiniteWalkSpeedThreshold)
        );
        assert_eq!(
            Config::new(-0.1, 3.0),
            Err(Error::NegativeWalkSpeedThreshold)
        );
        assert_eq!(
            Config::new(0.1, f32::NAN),
            Err(Error::NonFiniteRunSpeedThreshold)
        );
        assert_eq!(
            Config::new(0.1, f32::INFINITY),
            Err(Error::NonFiniteRunSpeedThreshold)
        );
        assert_eq!(
            Config::new(0.1, -1.0),
            Err(Error::NegativeRunSpeedThreshold)
        );
    }

    #[test]
    fn rejects_run_threshold_not_greater_than_walk_threshold() {
        assert_eq!(
            Config::new(1.0, 1.0),
            Err(Error::RunThresholdNotGreaterThanWalk)
        );
        assert_eq!(
            Config::new(2.0, 1.0),
            Err(Error::RunThresholdNotGreaterThanWalk)
        );
    }

    #[test]
    fn grounded_speed_selects_idle_walk_and_run_at_exact_boundaries() {
        let config = Config::default();
        assert_eq!(resolve(movement(0.0, true, 0.0), config), Ok(State::Idle));
        assert_eq!(resolve(movement(0.099, true, 0.0), config), Ok(State::Idle));
        assert_eq!(resolve(movement(0.1, true, 0.0), config), Ok(State::Walk));
        assert_eq!(resolve(movement(1.5, true, 0.0), config), Ok(State::Walk));
        assert_eq!(resolve(movement(3.0, true, 0.0), config), Ok(State::Run));
        assert_eq!(resolve(movement(5.0, true, 0.0), config), Ok(State::Run));
    }

    #[test]
    fn airborne_state_has_priority_over_horizontal_speed() {
        let config = Config::default();
        assert_eq!(resolve(movement(8.0, false, 0.01), config), Ok(State::Jump));
        assert_eq!(resolve(movement(8.0, false, 0.0), config), Ok(State::Fall));
        assert_eq!(resolve(movement(8.0, false, -2.0), config), Ok(State::Fall));
    }

    #[test]
    fn grounded_jump_request_selects_jump_without_mutating_snapshot() {
        let config = Config::default();
        let mut input = movement(4.0, true, 0.0);
        input.jump_requested = true;
        let original = input;
        assert_eq!(resolve(input, config), Ok(State::Jump));
        assert_eq!(input, original);
    }

    #[test]
    fn grounded_locomotion_can_resolve_speed_decreases_deterministically() {
        let config = Config::default();
        let states =
            [4.0, 1.0, 0.0].map(|speed| resolve(movement(speed, true, 0.0), config).unwrap());
        assert_eq!(states, [State::Run, State::Walk, State::Idle]);
    }

    #[test]
    fn rejects_non_finite_or_negative_horizontal_speed() {
        let config = Config::default();
        assert_eq!(
            resolve(movement(f32::NAN, true, 0.0), config),
            Err(Error::NonFiniteHorizontalSpeed)
        );
        assert_eq!(
            resolve(movement(f32::INFINITY, true, 0.0), config),
            Err(Error::NonFiniteHorizontalSpeed)
        );
        assert_eq!(
            resolve(movement(-0.01, true, 0.0), config),
            Err(Error::NegativeHorizontalSpeed)
        );
    }

    #[test]
    fn rejects_non_finite_vertical_velocity_even_when_grounded() {
        let config = Config::default();
        assert_eq!(
            resolve(movement(0.0, true, f32::NAN), config),
            Err(Error::NonFiniteVerticalVelocity)
        );
        assert_eq!(
            resolve(movement(0.0, false, f32::INFINITY), config),
            Err(Error::NonFiniteVerticalVelocity)
        );
    }

    #[test]
    fn identical_inputs_produce_identical_state_sequences() {
        let config = Config::default();
        let inputs = [
            movement(0.0, true, 0.0),
            movement(1.0, true, 0.0),
            movement(4.0, true, 0.0),
            movement(4.0, false, 1.0),
            movement(4.0, false, -1.0),
        ];
        let first = inputs.map(|input| resolve(input, config).unwrap());
        let second = inputs.map(|input| resolve(input, config).unwrap());
        assert_eq!(first, second);
    }
}
