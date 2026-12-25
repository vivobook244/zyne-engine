//! Renderer-independent visual-effects contracts.
//!
//! This crate intentionally contains no GPU, scene, runtime, asset, audio, or
//! filesystem integration. Deterministic CPU spawning is available; particle
//! deterministic spawning, semi-implicit CPU integration, expiry, and stable immutable snapshots.

use std::fmt;

/// Defensive upper bound for the particle capacity of one emitter.
/// This is an API safety limit, not a measured performance budget.
pub const MAX_PARTICLES_PER_EMITTER: usize = 65_536;

/// Unvalidated values used to construct a `ParticleEmitterConfig`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmitterSettings {
    /// Continuous spawn requests per second. Zero disables rate spawning.
    pub spawn_rate: f32,
    /// Inclusive lower bound for a particle's lifetime, in seconds.
    pub lifetime_min: f32,
    /// Inclusive upper bound for a particle's lifetime, in seconds.
    pub lifetime_max: f32,
    /// Maximum number of simultaneously live particles owned by this emitter.
    pub max_particles: usize,
    /// Component-wise minimum initial velocity, in world units per second.
    pub initial_velocity_min: [f32; 3],
    /// Component-wise maximum initial velocity, in world units per second.
    pub initial_velocity_max: [f32; 3],
    /// Constant acceleration, in world units per second squared.
    pub acceleration: [f32; 3],
    /// Starting linear RGBA color. Each channel must be in [0, 1].
    pub start_color: [f32; 4],
    /// Ending linear RGBA color. Each channel must be in [0, 1].
    pub end_color: [f32; 4],
    /// Starting particle size in world units.
    pub start_size: f32,
    /// Ending particle size in world units.
    pub end_size: f32,
}

impl Default for ParticleEmitterSettings {
    fn default() -> Self {
        Self {
            spawn_rate: 10.0,
            lifetime_min: 1.0,
            lifetime_max: 1.0,
            max_particles: 1_024,
            initial_velocity_min: [0.0; 3],
            initial_velocity_max: [0.0; 3],
            acceleration: [0.0; 3],
            start_color: [1.0; 4],
            end_color: [1.0; 4],
            start_size: 1.0,
            end_size: 1.0,
        }
    }
}

/// Immutable, validated configuration for one particle emitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmitterConfig {
    settings: ParticleEmitterSettings,
}

impl ParticleEmitterConfig {
    /// Validates and creates an emitter configuration.
    ///
    /// # Errors
    /// Returns `VfxError` when a setting is non-finite, out of range, or inconsistent.
    pub fn new(settings: ParticleEmitterSettings) -> Result<Self, VfxError> {
        validate_settings(&settings)?;
        Ok(Self { settings })
    }

    /// Returns the validated settings as an immutable value.
    #[must_use]
    pub const fn settings(&self) -> &ParticleEmitterSettings {
        &self.settings
    }
}

/// Immutable effect definition containing emitters in authored order.
#[derive(Debug, Clone, PartialEq)]
pub struct VfxEffectDefinition {
    emitters: Vec<ParticleEmitterConfig>,
}

impl VfxEffectDefinition {
    /// Creates an effect definition from validated emitter configurations.
    ///
    /// Emitter order is preserved and is part of the deterministic simulation
    /// contract. Empty effects are rejected.
    ///
    /// # Errors
    /// Returns `VfxError::EmptyEffect` when no emitters are supplied.
    pub fn new(emitters: Vec<ParticleEmitterConfig>) -> Result<Self, VfxError> {
        if emitters.is_empty() {
            return Err(VfxError::EmptyEffect);
        }
        Ok(Self { emitters })
    }

    /// Returns emitters in authored order.
    #[must_use]
    pub fn emitters(&self) -> &[ParticleEmitterConfig] {
        &self.emitters
    }
}

/// Validation errors for VFX definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VfxError {
    /// An effect definition must contain at least one emitter.
    EmptyEffect,
    /// Spawn rate must be finite and non-negative.
    InvalidSpawnRate,
    /// Lifetime bounds must be finite, positive, and ordered.
    InvalidLifetimeRange,
    /// One component of minimum velocity exceeds its maximum.
    InvalidVelocityRange { axis: usize },
    /// A named numeric setting is NaN or infinite.
    NonFiniteParameter { field: &'static str },
    /// A color channel is outside normalized [0, 1].
    InvalidColorChannel { field: &'static str, channel: usize },
    /// Particle size must be finite and non-negative.
    InvalidParticleSize { field: &'static str },
    /// Capacity is outside the supported defensive range.
    InvalidParticleCapacity { requested: usize },
}

impl fmt::Display for VfxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEffect => {
                formatter.write_str("a VFX effect must contain at least one emitter")
            }
            Self::InvalidSpawnRate => {
                formatter.write_str("particle spawn rate must be finite and non-negative")
            }
            Self::InvalidLifetimeRange => formatter
                .write_str("particle lifetime bounds must be finite, positive, and ordered"),
            Self::InvalidVelocityRange { axis } => {
                write!(
                    formatter,
                    "minimum initial velocity exceeds maximum on axis {axis}"
                )
            }
            Self::NonFiniteParameter { field } => write!(formatter, "{field} must be finite"),
            Self::InvalidColorChannel { field, channel } => {
                write!(formatter, "{field} channel {channel} must be in [0, 1]")
            }
            Self::InvalidParticleSize { field } => {
                write!(formatter, "{field} must be finite and non-negative")
            }
            Self::InvalidParticleCapacity { requested } => write!(
                formatter,
                "particle capacity {requested} is outside 1..={MAX_PARTICLES_PER_EMITTER}"
            ),
        }
    }
}

impl std::error::Error for VfxError {}

fn validate_settings(settings: &ParticleEmitterSettings) -> Result<(), VfxError> {
    if !settings.spawn_rate.is_finite() || settings.spawn_rate < 0.0 {
        return Err(VfxError::InvalidSpawnRate);
    }
    if !settings.lifetime_min.is_finite()
        || !settings.lifetime_max.is_finite()
        || settings.lifetime_min <= 0.0
        || settings.lifetime_min > settings.lifetime_max
    {
        return Err(VfxError::InvalidLifetimeRange);
    }
    if !(1..=MAX_PARTICLES_PER_EMITTER).contains(&settings.max_particles) {
        return Err(VfxError::InvalidParticleCapacity {
            requested: settings.max_particles,
        });
    }

    for (axis, ((minimum, maximum), acceleration)) in settings
        .initial_velocity_min
        .into_iter()
        .zip(settings.initial_velocity_max)
        .zip(settings.acceleration)
        .enumerate()
    {
        if !minimum.is_finite() {
            return Err(VfxError::NonFiniteParameter {
                field: "initial_velocity_min",
            });
        }
        if !maximum.is_finite() {
            return Err(VfxError::NonFiniteParameter {
                field: "initial_velocity_max",
            });
        }
        if minimum > maximum {
            return Err(VfxError::InvalidVelocityRange { axis });
        }
        if !acceleration.is_finite() {
            return Err(VfxError::NonFiniteParameter {
                field: "acceleration",
            });
        }
    }

    validate_color("start_color", settings.start_color)?;
    validate_color("end_color", settings.end_color)?;
    validate_size("start_size", settings.start_size)?;
    validate_size("end_size", settings.end_size)?;
    Ok(())
}

fn validate_color(field: &'static str, color: [f32; 4]) -> Result<(), VfxError> {
    for (channel, value) in color.into_iter().enumerate() {
        if !value.is_finite() {
            return Err(VfxError::NonFiniteParameter { field });
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(VfxError::InvalidColorChannel { field, channel });
        }
    }
    Ok(())
}

fn validate_size(field: &'static str, value: f32) -> Result<(), VfxError> {
    if !value.is_finite() || value < 0.0 {
        return Err(VfxError::InvalidParticleSize { field });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_PARTICLES_PER_EMITTER, ParticleEmitterConfig, ParticleEmitterSettings,
        VfxEffectDefinition, VfxError,
    };

    fn config() -> ParticleEmitterConfig {
        ParticleEmitterConfig::new(ParticleEmitterSettings::default()).unwrap()
    }

    #[test]
    fn default_settings_form_a_valid_emitter() {
        let emitter = config();
        assert_eq!(emitter.settings().max_particles, 1_024);
        assert!((emitter.settings().spawn_rate - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn accepts_zero_spawn_rate_and_zero_size_endpoints() {
        let settings = ParticleEmitterSettings {
            spawn_rate: 0.0,
            start_size: 0.0,
            end_size: 0.0,
            ..ParticleEmitterSettings::default()
        };
        assert!(ParticleEmitterConfig::new(settings).is_ok());
    }

    #[test]
    fn rejects_negative_or_non_finite_spawn_rate() {
        for spawn_rate in [-1.0, f32::NAN, f32::INFINITY] {
            let settings = ParticleEmitterSettings {
                spawn_rate,
                ..ParticleEmitterSettings::default()
            };
            assert_eq!(
                ParticleEmitterConfig::new(settings),
                Err(VfxError::InvalidSpawnRate)
            );
        }
    }

    #[test]
    fn rejects_invalid_lifetime_bounds() {
        for (lifetime_min, lifetime_max) in [
            (0.0, 1.0),
            (-1.0, 1.0),
            (2.0, 1.0),
            (1.0, f32::INFINITY),
            (f32::NAN, 1.0),
        ] {
            let settings = ParticleEmitterSettings {
                lifetime_min,
                lifetime_max,
                ..ParticleEmitterSettings::default()
            };
            assert_eq!(
                ParticleEmitterConfig::new(settings),
                Err(VfxError::InvalidLifetimeRange)
            );
        }
    }

    #[test]
    fn rejects_reversed_or_non_finite_velocity_ranges() {
        let reversed = ParticleEmitterSettings {
            initial_velocity_min: [0.0, 2.0, 0.0],
            initial_velocity_max: [1.0, 1.0, 1.0],
            ..ParticleEmitterSettings::default()
        };
        assert_eq!(
            ParticleEmitterConfig::new(reversed),
            Err(VfxError::InvalidVelocityRange { axis: 1 })
        );

        let non_finite = ParticleEmitterSettings {
            initial_velocity_max: [1.0, f32::NAN, 1.0],
            ..ParticleEmitterSettings::default()
        };
        assert_eq!(
            ParticleEmitterConfig::new(non_finite),
            Err(VfxError::NonFiniteParameter {
                field: "initial_velocity_max"
            })
        );
    }

    #[test]
    fn rejects_non_finite_acceleration() {
        let settings = ParticleEmitterSettings {
            acceleration: [0.0, f32::INFINITY, 0.0],
            ..ParticleEmitterSettings::default()
        };
        assert_eq!(
            ParticleEmitterConfig::new(settings),
            Err(VfxError::NonFiniteParameter {
                field: "acceleration"
            })
        );
    }

    #[test]
    fn rejects_invalid_color_channels() {
        let settings = ParticleEmitterSettings {
            start_color: [1.0, -0.1, 1.0, 1.0],
            ..ParticleEmitterSettings::default()
        };
        assert_eq!(
            ParticleEmitterConfig::new(settings),
            Err(VfxError::InvalidColorChannel {
                field: "start_color",
                channel: 1
            })
        );

        let non_finite = ParticleEmitterSettings {
            end_color: [1.0, 1.0, f32::NAN, 1.0],
            ..ParticleEmitterSettings::default()
        };
        assert_eq!(
            ParticleEmitterConfig::new(non_finite),
            Err(VfxError::NonFiniteParameter { field: "end_color" })
        );
    }

    #[test]
    fn rejects_negative_or_non_finite_sizes() {
        for start_size in [-0.1, f32::NAN, f32::INFINITY] {
            let settings = ParticleEmitterSettings {
                start_size,
                ..ParticleEmitterSettings::default()
            };
            assert!(matches!(
                ParticleEmitterConfig::new(settings),
                Err(VfxError::InvalidParticleSize {
                    field: "start_size"
                })
            ));
        }
    }

    #[test]
    fn enforces_particle_capacity_bounds() {
        for max_particles in [0, MAX_PARTICLES_PER_EMITTER + 1] {
            let settings = ParticleEmitterSettings {
                max_particles,
                ..ParticleEmitterSettings::default()
            };
            assert_eq!(
                ParticleEmitterConfig::new(settings),
                Err(VfxError::InvalidParticleCapacity {
                    requested: max_particles
                })
            );
        }
    }

    #[test]
    fn effect_requires_at_least_one_emitter() {
        assert_eq!(
            VfxEffectDefinition::new(Vec::new()),
            Err(VfxError::EmptyEffect)
        );
    }

    #[test]
    fn effect_preserves_authored_emitter_order() {
        let first = config();
        let second = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 20.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![first, second]).unwrap();
        assert_eq!(effect.emitters(), &[first, second]);
    }

    #[test]
    fn error_messages_are_actionable() {
        assert_eq!(
            VfxError::InvalidParticleCapacity { requested: 0 }.to_string(),
            "particle capacity 0 is outside 1..=65536"
        );
    }
}

mod system;

pub use system::{
    VfxEmitterSpawnReport, VfxInstanceId, VfxParticleSnapshot, VfxSystem, VfxSystemError,
};
