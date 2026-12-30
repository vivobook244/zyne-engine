//! Validated settings and size calculations for the optional HDR bloom stage.

/// Lowest accepted scene-linear luminance threshold.
pub const MIN_BLOOM_THRESHOLD: f32 = 0.0;
/// Highest accepted scene-linear luminance threshold.
pub const MAX_BLOOM_THRESHOLD: f32 = 16.0;
/// Lowest accepted bloom contribution.
pub const MIN_BLOOM_INTENSITY: f32 = 0.0;
/// Highest accepted bloom contribution.
pub const MAX_BLOOM_INTENSITY: f32 = 4.0;

/// Configuration for the optional pre-tone-mapping bloom stage.
///
/// Bloom is disabled by default so existing renderer output remains unchanged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSettings {
    enabled: bool,
    threshold: f32,
    intensity: f32,
}

impl BloomSettings {
    /// Creates validated bloom settings.
    ///
    /// # Errors
    ///
    /// Returns `BloomSettingsError` if either numeric value is non-finite or
    /// outside its documented range.
    pub fn new(enabled: bool, threshold: f32, intensity: f32) -> Result<Self, BloomSettingsError> {
        if !threshold.is_finite()
            || !(MIN_BLOOM_THRESHOLD..=MAX_BLOOM_THRESHOLD).contains(&threshold)
        {
            return Err(BloomSettingsError::InvalidThreshold);
        }
        if !intensity.is_finite()
            || !(MIN_BLOOM_INTENSITY..=MAX_BLOOM_INTENSITY).contains(&intensity)
        {
            return Err(BloomSettingsError::InvalidIntensity);
        }

        Ok(Self {
            enabled,
            threshold,
            intensity,
        })
    }

    /// Returns whether bloom processing is enabled.
    #[must_use]
    pub const fn enabled(self) -> bool {
        self.enabled
    }

    /// Returns the scene-linear luminance threshold.
    #[must_use]
    pub const fn threshold(self) -> f32 {
        self.threshold
    }

    /// Returns the bloom contribution multiplier.
    #[must_use]
    pub const fn intensity(self) -> f32 {
        self.intensity
    }
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold: 1.0,
            intensity: 0.65,
        }
    }
}

/// Validation failures for `BloomSettings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BloomSettingsError {
    /// Threshold is non-finite or outside the supported scene-linear range.
    InvalidThreshold,
    /// Intensity is non-finite or outside the supported contribution range.
    InvalidIntensity,
}

impl std::fmt::Display for BloomSettingsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidThreshold => {
                formatter.write_str("bloom threshold must be finite and between 0.0 and 16.0")
            }
            Self::InvalidIntensity => {
                formatter.write_str("bloom intensity must be finite and between 0.0 and 4.0")
            }
        }
    }
}

impl std::error::Error for BloomSettingsError {}

/// Returns ceil-rounded half-resolution dimensions, or None for zero size.
#[must_use]
pub const fn half_resolution_extent(width: u32, height: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    Some((width / 2 + width % 2, height / 2 + height % 2))
}

#[cfg(test)]
mod tests {
    use super::{
        BloomSettings, BloomSettingsError, MAX_BLOOM_INTENSITY, MAX_BLOOM_THRESHOLD,
        half_resolution_extent,
    };

    #[test]
    fn bloom_defaults_to_disabled_with_bounded_values() {
        let settings = BloomSettings::default();
        assert!(!settings.enabled());
        assert_eq!(settings.threshold(), 1.0);
        assert_eq!(settings.intensity(), 0.65);
    }

    #[test]
    fn bloom_settings_accept_supported_boundaries() {
        assert!(BloomSettings::new(true, 0.0, 0.0).is_ok());
        assert!(BloomSettings::new(true, MAX_BLOOM_THRESHOLD, MAX_BLOOM_INTENSITY).is_ok());
    }

    #[test]
    fn bloom_settings_reject_invalid_thresholds() {
        for threshold in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 16.01] {
            assert_eq!(
                BloomSettings::new(true, threshold, 0.5),
                Err(BloomSettingsError::InvalidThreshold)
            );
        }
    }

    #[test]
    fn bloom_settings_reject_invalid_intensities() {
        for intensity in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 4.01] {
            assert_eq!(
                BloomSettings::new(true, 1.0, intensity),
                Err(BloomSettingsError::InvalidIntensity)
            );
        }
    }

    #[test]
    fn half_resolution_extent_rounds_up_for_odd_dimensions() {
        assert_eq!(half_resolution_extent(1, 1), Some((1, 1)));
        assert_eq!(half_resolution_extent(3, 5), Some((2, 3)));
        assert_eq!(half_resolution_extent(1280, 720), Some((640, 360)));
    }

    #[test]
    fn bloom_shader_parses_and_passes_wgsl_validation() {
        let source = include_str!("shaders/bloom.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .expect("bloom shader should parse as WGSL");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("bloom shader should pass WGSL validation");
    }

    #[test]
    fn half_resolution_extent_rejects_zero_dimensions() {
        assert_eq!(half_resolution_extent(0, 1), None);
        assert_eq!(half_resolution_extent(1, 0), None);
        assert_eq!(half_resolution_extent(0, 0), None);
    }
}
