//! Deterministic playback-time state for CPU-side animation evaluation.

use std::fmt;

/// Errors returned when animation playback receives invalid timing data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationPlaybackError {
    /// The clip duration is NaN or infinite.
    NonFiniteDuration,
    /// The clip duration is negative.
    NegativeDuration,
    /// A delta time is NaN or infinite.
    NonFiniteDelta,
    /// A delta time is negative.
    NegativeDelta,
    /// Playback speed is NaN or infinite.
    NonFiniteSpeed,
    /// A requested seek time is NaN or infinite.
    NonFiniteSeekTime,
    /// Time arithmetic produced a non-finite result.
    NonFiniteResult,
}

impl fmt::Display for AnimationPlaybackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NonFiniteDuration => "animation duration must be finite",
            Self::NegativeDuration => "animation duration must not be negative",
            Self::NonFiniteDelta => "animation delta time must be finite",
            Self::NegativeDelta => "animation delta time must not be negative",
            Self::NonFiniteSpeed => "animation playback speed must be finite",
            Self::NonFiniteSeekTime => "animation seek time must be finite",
            Self::NonFiniteResult => "animation playback time calculation was not finite",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for AnimationPlaybackError {}

/// Mutable playback state kept separate from immutable imported animation data.
///
/// Time is measured in seconds. Negative playback speeds are supported for
/// reverse playback. Non-looping playback clamps to either endpoint; looping
/// playback wraps into the half-open interval `[0, duration)`. A zero-duration
/// clip always remains at time zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimationPlayback {
    duration_seconds: f32,
    time_seconds: f32,
    speed: f32,
    looping: bool,
    playing: bool,
}

impl AnimationPlayback {
    /// Creates a paused playback state at time zero.
    ///
    /// # Errors
    ///
    /// Returns an error when the duration is negative or non-finite.
    pub fn new(duration_seconds: f32) -> Result<Self, AnimationPlaybackError> {
        if !duration_seconds.is_finite() {
            return Err(AnimationPlaybackError::NonFiniteDuration);
        }
        if duration_seconds < 0.0 {
            return Err(AnimationPlaybackError::NegativeDuration);
        }

        Ok(Self {
            duration_seconds,
            time_seconds: 0.0,
            speed: 1.0,
            looping: false,
            playing: false,
        })
    }

    /// Returns the clip duration in seconds.
    #[must_use]
    pub const fn duration_seconds(&self) -> f32 {
        self.duration_seconds
    }

    /// Returns the current clip-local time in seconds.
    #[must_use]
    pub const fn time_seconds(&self) -> f32 {
        self.time_seconds
    }

    /// Returns the signed playback speed multiplier.
    #[must_use]
    pub const fn speed(&self) -> f32 {
        self.speed
    }

    /// Returns whether playback wraps at the clip boundaries.
    #[must_use]
    pub const fn is_looping(&self) -> bool {
        self.looping
    }

    /// Returns whether the playback state is marked as playing.
    #[must_use]
    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    /// Starts or resumes playback.
    pub fn play(&mut self) {
        self.playing = true;
    }

    /// Pauses playback without changing its current time.
    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Sets a finite playback speed. Negative values play in reverse.
    ///
    /// # Errors
    ///
    /// Returns an error when the speed is NaN or infinite. The previous speed
    /// remains unchanged on error.
    pub fn set_speed(&mut self, speed: f32) -> Result<(), AnimationPlaybackError> {
        if !speed.is_finite() {
            return Err(AnimationPlaybackError::NonFiniteSpeed);
        }
        self.speed = speed;
        Ok(())
    }

    /// Enables or disables looping without changing the current valid time.
    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
        self.time_seconds = normalize_time(self.time_seconds, self.duration_seconds, looping);
    }

    /// Seeks to an absolute clip-local time, applying the current boundary mode.
    ///
    /// # Errors
    ///
    /// Returns an error for non-finite time. The previous time remains
    /// unchanged on error.
    pub fn seek(&mut self, time_seconds: f32) -> Result<f32, AnimationPlaybackError> {
        if !time_seconds.is_finite() {
            return Err(AnimationPlaybackError::NonFiniteSeekTime);
        }
        let normalized = normalize_time_checked(
            time_seconds,
            self.duration_seconds,
            self.looping,
        )?;
        self.time_seconds = normalized;
        Ok(normalized)
    }

    /// Advances playback by a non-negative wall-clock delta in seconds.
    ///
    /// Paused playback and zero-duration clips do not advance. The signed
    /// speed multiplier controls direction and rate. Invalid input or
    /// overflowing time arithmetic leaves the previous time unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error for negative/non-finite delta time or non-finite
    /// arithmetic results.
    pub fn advance(
        &mut self,
        delta_seconds: f32,
    ) -> Result<f32, AnimationPlaybackError> {
        if !delta_seconds.is_finite() {
            return Err(AnimationPlaybackError::NonFiniteDelta);
        }
        if delta_seconds < 0.0 {
            return Err(AnimationPlaybackError::NegativeDelta);
        }
        if !self.playing || self.duration_seconds == 0.0 {
            return Ok(self.time_seconds);
        }

        let scaled_delta = delta_seconds * self.speed;
        let candidate = self.time_seconds + scaled_delta;
        if !scaled_delta.is_finite() || !candidate.is_finite() {
            return Err(AnimationPlaybackError::NonFiniteResult);
        }

        let normalized =
            normalize_time_checked(candidate, self.duration_seconds, self.looping)?;
        self.time_seconds = normalized;
        Ok(normalized)
    }
}

fn normalize_time(time: f32, duration: f32, looping: bool) -> f32 {
    if duration == 0.0 {
        return 0.0;
    }
    if looping {
        time.rem_euclid(duration)
    } else {
        time.clamp(0.0, duration)
    }
}

fn normalize_time_checked(
    time: f32,
    duration: f32,
    looping: bool,
) -> Result<f32, AnimationPlaybackError> {
    let normalized = normalize_time(time, duration, looping);
    if normalized.is_finite() {
        Ok(normalized)
    } else {
        Err(AnimationPlaybackError::NonFiniteResult)
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimationPlayback, AnimationPlaybackError};

    #[test]
    fn starts_paused_at_zero_with_default_speed() {
        let playback = AnimationPlayback::new(2.0).unwrap();
        assert_eq!(playback.time_seconds(), 0.0);
        assert_eq!(playback.speed(), 1.0);
        assert!(!playback.is_looping());
        assert!(!playback.is_playing());
    }

    #[test]
    fn advances_only_while_playing_and_pause_preserves_time() {
        let mut playback = AnimationPlayback::new(3.0).unwrap();
        assert_eq!(playback.advance(0.5), Ok(0.0));

        playback.play();
        assert_eq!(playback.advance(0.5), Ok(0.5));
        playback.pause();
        assert_eq!(playback.advance(1.0), Ok(0.5));
    }

    #[test]
    fn non_looping_playback_clamps_at_both_boundaries() {
        let mut playback = AnimationPlayback::new(2.0).unwrap();
        playback.play();
        assert_eq!(playback.advance(3.0), Ok(2.0));
        assert_eq!(playback.seek(-1.0), Ok(0.0));
        playback.set_speed(-1.0).unwrap();
        assert_eq!(playback.advance(1.0), Ok(0.0));
    }

    #[test]
    fn looping_playback_wraps_forward_and_backward() {
        let mut playback = AnimationPlayback::new(2.0).unwrap();
        playback.set_looping(true);
        playback.play();

        assert_eq!(playback.advance(2.5), Ok(0.5));
        playback.set_speed(-1.0).unwrap();
        assert_eq!(playback.advance(1.0), Ok(1.5));
        assert_eq!(playback.seek(2.0), Ok(0.0));
        assert_eq!(playback.seek(-0.5), Ok(1.5));
    }

    #[test]
    fn speed_scales_elapsed_time_and_zero_speed_holds() {
        let mut playback = AnimationPlayback::new(5.0).unwrap();
        playback.set_speed(2.5).unwrap();
        playback.play();
        assert_eq!(playback.advance(0.4), Ok(1.0));
        playback.set_speed(0.0).unwrap();
        assert_eq!(playback.advance(2.0), Ok(1.0));
    }

    #[test]
    fn zero_duration_clip_remains_at_zero() {
        let mut playback = AnimationPlayback::new(0.0).unwrap();
        playback.set_looping(true);
        playback.play();
        assert_eq!(playback.advance(10.0), Ok(0.0));
        assert_eq!(playback.seek(3.0), Ok(0.0));
    }

    #[test]
    fn rejects_invalid_duration_speed_delta_and_seek_without_mutation() {
        assert_eq!(
            AnimationPlayback::new(f32::NAN),
            Err(AnimationPlaybackError::NonFiniteDuration)
        );
        assert_eq!(
            AnimationPlayback::new(-1.0),
            Err(AnimationPlaybackError::NegativeDuration)
        );

        let mut playback = AnimationPlayback::new(2.0).unwrap();
        assert_eq!(
            playback.set_speed(f32::INFINITY),
            Err(AnimationPlaybackError::NonFiniteSpeed)
        );
        assert_eq!(
            playback.seek(f32::NAN),
            Err(AnimationPlaybackError::NonFiniteSeekTime)
        );
        assert_eq!(
            playback.advance(f32::INFINITY),
            Err(AnimationPlaybackError::NonFiniteDelta)
        );
        assert_eq!(
            playback.advance(-0.1),
            Err(AnimationPlaybackError::NegativeDelta)
        );
        assert_eq!(playback.time_seconds(), 0.0);
        assert_eq!(playback.speed(), 1.0);
    }

    #[test]
    fn overflowing_time_arithmetic_does_not_mutate_state() {
        let mut playback = AnimationPlayback::new(2.0).unwrap();
        playback.set_speed(f32::MAX).unwrap();
        playback.play();
        assert_eq!(
            playback.advance(2.0),
            Err(AnimationPlaybackError::NonFiniteResult)
        );
        assert_eq!(playback.time_seconds(), 0.0);
    }
}
