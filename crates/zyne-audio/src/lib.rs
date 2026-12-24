//! Backend-independent audio contracts for ZYNE.
//!
//! This crate owns stable audio configuration and runtime-facing value types.
//! Concrete device and playback integration belongs here as a backend adapter;
//! the runtime coordinates lifecycle and scene synchronization.

mod backend;

pub use backend::{AudioClip, AudioEngine};

use std::fmt;

const MAX_ACTIVE_AUDIO_VOICES: usize = 4096;

/// Configuration shared by audio backends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEngineConfig {
    master_volume: f32,
    max_active_voices: usize,
}

impl AudioEngineConfig {
    /// Creates a validated audio configuration.
    ///
    /// Master volume is a linear gain in the inclusive range 0.0 to 1.0.
    /// At least one simultaneous voice must be available.
    ///
    /// # Errors
    ///
    /// Returns an error when the volume is non-finite or outside its supported
    /// range, or when the voice capacity is outside 1 to 4096.
    pub fn new(master_volume: f32, max_active_voices: usize) -> Result<Self, AudioError> {
        if !master_volume.is_finite() || !(0.0..=1.0).contains(&master_volume) {
            return Err(AudioError::InvalidConfiguration(
                "master volume must be finite and between 0.0 and 1.0",
            ));
        }
        if max_active_voices == 0 || max_active_voices > MAX_ACTIVE_AUDIO_VOICES {
            return Err(AudioError::InvalidConfiguration(
                "maximum active voices must be between 1 and 4096",
            ));
        }

        Ok(Self {
            master_volume,
            max_active_voices,
        })
    }

    /// Returns the configured linear master gain.
    #[must_use]
    pub const fn master_volume(self) -> f32 {
        self.master_volume
    }

    /// Returns the maximum number of simultaneously active voices.
    #[must_use]
    pub const fn max_active_voices(self) -> usize {
        self.max_active_voices
    }
}

impl Default for AudioEngineConfig {
    fn default() -> Self {
        Self {
            master_volume: 1.0,
            max_active_voices: 128,
        }
    }
}

/// A finite position in ZYNE's right-handed world coordinate system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioPosition3 {
    x: f32,
    y: f32,
    z: f32,
}

impl AudioPosition3 {
    /// Creates a position after checking that all coordinates are finite.
    ///
    /// # Errors
    ///
    /// Returns `AudioError::InvalidPosition` when any coordinate is NaN or
    /// infinite.
    pub fn new(x: f32, y: f32, z: f32) -> Result<Self, AudioError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(AudioError::InvalidPosition);
        }
        Ok(Self { x, y, z })
    }

    /// Returns the X coordinate.
    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Returns the Y coordinate.
    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }

    /// Returns the Z coordinate.
    #[must_use]
    pub const fn z(self) -> f32 {
        self.z
    }

    /// Returns the coordinates in X, Y, Z order.
    #[must_use]
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

/// Backend-independent playback lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPlaybackState {
    /// The voice is actively producing audio.
    Playing,
    /// The voice is paused and can be resumed.
    Paused,
    /// The voice is fading out or waiting to stop.
    Stopping,
    /// Playback has ended and the voice can be reclaimed.
    Finished,
}

/// Opaque identifier for a voice owned by an audio backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioVoiceId(u64);

impl AudioVoiceId {
    /// Creates a voice identifier when the raw value is non-zero.
    #[must_use]
    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }

    /// Returns the backend-independent raw identifier.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Errors returned by the audio subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// An audio configuration value is outside its supported range.
    InvalidConfiguration(&'static str),
    /// A spatial position contains a non-finite coordinate.
    InvalidPosition,
    /// The operating-system audio output could not be initialized.
    BackendUnavailable(String),
    /// An audio source could not be decoded or loaded.
    AssetLoad(String),
    /// A backend rejected a playback operation.
    Playback(String),
    /// The configured simultaneous voice budget has been reached.
    VoiceLimitReached,
    /// A requested voice identifier is not owned by this audio engine.
    UnknownVoice(AudioVoiceId),
    /// The audio engine exhausted its non-zero voice identifier range.
    VoiceIdExhausted,
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration(message) => {
                write!(formatter, "invalid audio configuration: {message}")
            }
            Self::InvalidPosition => {
                formatter.write_str("audio position coordinates must be finite")
            }
            Self::BackendUnavailable(message) => {
                write!(formatter, "audio backend unavailable: {message}")
            }
            Self::AssetLoad(message) => write!(formatter, "audio asset load failed: {message}"),
            Self::Playback(message) => write!(formatter, "audio playback failed: {message}"),
            Self::VoiceLimitReached => formatter.write_str("audio voice limit reached"),
            Self::UnknownVoice(id) => write!(formatter, "unknown audio voice: {}", id.get()),
            Self::VoiceIdExhausted => formatter.write_str("audio voice identifier space exhausted"),
        }
    }
}

impl std::error::Error for AudioError {}

#[cfg(test)]
mod tests {
    use super::{AudioEngineConfig, AudioError, AudioPosition3, AudioVoiceId};

    #[test]
    fn default_audio_config_has_safe_initial_limits() {
        let config = AudioEngineConfig::default();
        assert_eq!(config.master_volume(), 1.0);
        assert_eq!(config.max_active_voices(), 128);
    }

    #[test]
    fn accepts_valid_audio_config_boundaries() {
        assert!(AudioEngineConfig::new(0.0, 1).is_ok());
        assert!(AudioEngineConfig::new(1.0, 256).is_ok());
    }

    #[test]
    fn rejects_invalid_audio_config_values() {
        assert!(matches!(
            AudioEngineConfig::new(f32::NAN, 1),
            Err(AudioError::InvalidConfiguration(_))
        ));
        assert!(matches!(
            AudioEngineConfig::new(f32::INFINITY, 1),
            Err(AudioError::InvalidConfiguration(_))
        ));
        assert!(AudioEngineConfig::new(-0.1, 1).is_err());
        assert!(AudioEngineConfig::new(1.1, 1).is_err());
        assert!(AudioEngineConfig::new(1.0, 0).is_err());
        assert!(AudioEngineConfig::new(1.0, 4097).is_err());
    }

    #[test]
    fn audio_position_rejects_non_finite_coordinates() {
        assert!(AudioPosition3::new(0.0, 1.0, -2.0).is_ok());
        assert_eq!(
            AudioPosition3::new(0.0, f32::NAN, 0.0),
            Err(AudioError::InvalidPosition)
        );
        assert_eq!(
            AudioPosition3::new(0.0, 0.0, f32::INFINITY),
            Err(AudioError::InvalidPosition)
        );
    }

    #[test]
    fn audio_position_preserves_coordinate_order() {
        let position = AudioPosition3::new(1.0, 2.0, 3.0).unwrap();
        assert_eq!(position.to_array(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn voice_ids_are_non_zero_and_round_trip() {
        assert_eq!(AudioVoiceId::new(0), None);
        let voice = AudioVoiceId::new(42).unwrap();
        assert_eq!(voice.get(), 42);
    }
}
