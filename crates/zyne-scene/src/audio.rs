//! Backend-neutral, serializable audio scene component contracts.

use serde::{Deserialize, Serialize};
use zyne_core::ResourceId;

/// Selects whether an emitter is spatialized in the listener's 3D world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioSpatialMode {
    /// Non-positional playback, suitable for UI and global sounds.
    TwoDimensional,
    /// Listener-relative position, attenuation, and stereo panning.
    ThreeDimensional,
}

/// Serializable configuration for an entity-owned audio source.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AudioEmitter {
    clip: ResourceId,
    enabled: bool,
    gain: f32,
    looping: bool,
    spatial_mode: AudioSpatialMode,
    reference_distance: f32,
    max_distance: f32,
}

impl AudioEmitter {
    /// Creates an enabled, non-looping 3D emitter with default attenuation distances.
    #[must_use]
    pub const fn new(clip: ResourceId) -> Self {
        Self {
            clip,
            enabled: true,
            gain: 1.0,
            looping: false,
            spatial_mode: AudioSpatialMode::ThreeDimensional,
            reference_distance: 1.0,
            max_distance: 100.0,
        }
    }

    /// Creates an emitter with explicit playback and spatial settings.
    ///
    /// # Errors
    ///
    /// Returns an error when gain or distance values are invalid.
    pub fn with_settings(
        clip: ResourceId,
        enabled: bool,
        gain: f32,
        looping: bool,
        spatial_mode: AudioSpatialMode,
        reference_distance: f32,
        max_distance: f32,
    ) -> Result<Self, AudioEmitterError> {
        let emitter = Self {
            clip,
            enabled,
            gain,
            looping,
            spatial_mode,
            reference_distance,
            max_distance,
        };
        if !emitter.is_valid() {
            return Err(AudioEmitterError::InvalidSettings);
        }
        Ok(emitter)
    }

    /// Returns the referenced audio asset identity.
    #[must_use]
    pub const fn clip(self) -> ResourceId {
        self.clip
    }

    /// Returns whether this emitter should produce audio.
    #[must_use]
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    /// Returns the linear voice gain in the inclusive range 0.0 to 1.0.
    #[must_use]
    pub const fn gain(self) -> f32 {
        self.gain
    }

    /// Returns whether playback should loop.
    #[must_use]
    pub const fn looping(self) -> bool {
        self.looping
    }

    /// Returns the emitter's spatial playback mode.
    #[must_use]
    pub const fn spatial_mode(self) -> AudioSpatialMode {
        self.spatial_mode
    }

    /// Returns the distance at which attenuation is at its reference level.
    #[must_use]
    pub const fn reference_distance(self) -> f32 {
        self.reference_distance
    }

    /// Returns the maximum effective distance for this emitter.
    #[must_use]
    pub const fn max_distance(self) -> f32 {
        self.max_distance
    }

    #[cfg(test)]
    pub(crate) fn new_unchecked_for_test(clip: ResourceId, gain: f32) -> Self {
        Self {
            gain,
            ..Self::new(clip)
        }
    }

    /// Returns whether all numeric settings are finite and within supported ranges.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.gain.is_finite()
            && (0.0..=1.0).contains(&self.gain)
            && self.reference_distance.is_finite()
            && self.reference_distance > 0.0
            && self.max_distance.is_finite()
            && self.max_distance > self.reference_distance
    }
}

/// Serializable marker that identifies a scene entity as an audio listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioListener {
    enabled: bool,
    priority: i32,
}

impl AudioListener {
    /// Creates an enabled listener with the supplied selection priority.
    #[must_use]
    pub const fn new(priority: i32) -> Self {
        Self {
            enabled: true,
            priority,
        }
    }

    /// Returns whether this listener participates in runtime selection.
    #[must_use]
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    /// Returns the listener selection priority.
    #[must_use]
    pub const fn priority(self) -> i32 {
        self.priority
    }

    /// Returns a copy with the enabled flag changed.
    #[must_use]
    pub const fn with_enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// Invalid serializable audio emitter settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioEmitterError {
    /// Gain must be finite and in 0.0..=1.0; distances must be finite,
    /// positive, and max distance must exceed reference distance.
    InvalidSettings,
}

impl std::fmt::Display for AudioEmitterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("audio emitter settings are invalid")
    }
}

impl std::error::Error for AudioEmitterError {}
