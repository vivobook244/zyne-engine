//! Kira-backed desktop audio output and static sound playback.

use std::{collections::HashMap, path::Path};

use kira::{
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween,
    sound::{
        PlaybackState as KiraPlaybackState,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
};

use crate::{AudioEngineConfig, AudioError, AudioPlaybackState, AudioVoiceId};

/// A decoded, reusable audio clip suitable for short sound effects.
#[derive(Clone)]
pub struct AudioClip {
    data: StaticSoundData,
}

impl AudioClip {
    /// Decodes an audio file into memory.
    ///
    /// Static clips are intended for short or frequently reused sounds. Long-form
    /// music should use the streaming path planned for a later audio milestone.
    ///
    /// # Errors
    ///
    /// Returns an asset-load error when the file cannot be read or decoded.
    #[must_use]
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, AudioError> {
        let data = StaticSoundData::from_file(path)
            .map_err(|error| AudioError::AssetLoad(format!("{error:?}")))?;
        Ok(Self { data })
    }
}

/// Owns the Kira output device, mixer, and active static sound voices.
///
/// The backend manager and all Kira handles remain private to this crate.
pub struct AudioEngine {
    // Handles are dropped before the manager so their command writers remain valid.
    voices: HashMap<AudioVoiceId, StaticSoundHandle>,
    manager: AudioManager<DefaultBackend>,
    next_voice_id: u64,
    max_active_voices: usize,
    master_volume: f32,
}

impl AudioEngine {
    /// Initializes the default desktop audio output backend.
    ///
    /// This operation is explicit and fallible; it does not silently fall back
    /// to a fake or headless audio device.
    ///
    /// # Errors
    ///
    /// Returns a backend-unavailable error if Kira cannot initialize audio output.
    #[must_use]
    pub fn new(config: AudioEngineConfig) -> Result<Self, AudioError> {
        let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
            .map_err(|error| AudioError::BackendUnavailable(format!("{error:?}")))?;
        manager
            .main_track()
            .set_volume(gain_to_decibels(config.master_volume()), Tween::default());

        Ok(Self {
            voices: HashMap::new(),
            manager,
            next_voice_id: 1,
            max_active_voices: config.max_active_voices(),
            master_volume: config.master_volume(),
        })
    }

    /// Returns the current linear master gain.
    #[must_use]
    pub const fn master_volume(&self) -> f32 {
        self.master_volume
    }

    /// Returns the configured maximum number of active voices.
    #[must_use]
    pub const fn max_active_voices(&self) -> usize {
        self.max_active_voices
    }

    /// Returns the number of voices currently retained by the engine.
    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    /// Changes the master gain immediately.
    ///
    /// # Errors
    ///
    /// Returns an invalid-configuration error if the gain is not finite or is
    /// outside the inclusive range 0.0 to 1.0.
    #[must_use]
    pub fn set_master_volume(&mut self, gain: f32) -> Result<(), AudioError> {
        validate_gain(gain)?;
        self.manager
            .main_track()
            .set_volume(gain_to_decibels(gain), Tween::default());
        self.master_volume = gain;
        Ok(())
    }

    /// Starts a decoded clip and returns its engine-owned voice identifier.
    ///
    /// Finished voices are reclaimed before checking the configured voice budget.
    ///
    /// # Errors
    ///
    /// Returns an error if the voice budget or identifier space is exhausted, or
    /// Kira rejects the playback request.
    #[must_use]
    pub fn play(&mut self, clip: &AudioClip) -> Result<AudioVoiceId, AudioError> {
        self.reap_finished_voices();
        if self.voices.len() >= self.max_active_voices {
            return Err(AudioError::VoiceLimitReached);
        }

        let id =
            AudioVoiceId::new(self.next_voice_id).ok_or(AudioError::VoiceIdExhausted)?;
        self.next_voice_id = self.next_voice_id.checked_add(1).unwrap_or(0);

        let handle = self
            .manager
            .play(clip.data.clone())
            .map_err(|error| AudioError::Playback(format!("{error:?}")))?;
        self.voices.insert(id, handle);
        Ok(id)
    }

    /// Returns the current state of a voice, or None when it is unknown.
    #[must_use]
    pub fn voice_state(&self, id: AudioVoiceId) -> Option<AudioPlaybackState> {
        self.voices
            .get(&id)
            .map(|voice| map_playback_state(voice.state()))
    }

    /// Pauses a voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
    #[must_use]
    pub fn pause(&mut self, id: AudioVoiceId) -> Result<(), AudioError> {
        self.voice_mut(id)?.pause(Tween::default());
        Ok(())
    }

    /// Resumes a paused voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
    #[must_use]
    pub fn resume(&mut self, id: AudioVoiceId) -> Result<(), AudioError> {
        self.voice_mut(id)?.resume(Tween::default());
        Ok(())
    }

    /// Stops a voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
    #[must_use]
    pub fn stop(&mut self, id: AudioVoiceId) -> Result<(), AudioError> {
        self.voice_mut(id)?.stop(Tween::default());
        Ok(())
    }

    /// Changes one voice's linear gain immediately.
    ///
    /// # Errors
    ///
    /// Returns an invalid-configuration error for an invalid gain, or an
    /// unknown-voice error when the identifier is not active.
    #[must_use]
    pub fn set_voice_volume(&mut self, id: AudioVoiceId, gain: f32) -> Result<(), AudioError> {
        validate_gain(gain)?;
        self.voice_mut(id)?
            .set_volume(gain_to_decibels(gain), Tween::default());
        Ok(())
    }

    /// Removes voices whose playback has fully stopped and returns the count.
    #[must_use]
    pub fn reap_finished_voices(&mut self) -> usize {
        let previous_count = self.voices.len();
        self.voices
            .retain(|_, voice| voice.state() != KiraPlaybackState::Stopped);
        previous_count - self.voices.len()
    }

    fn voice_mut(&mut self, id: AudioVoiceId) -> Result<&mut StaticSoundHandle, AudioError> {
        self.voices.get_mut(&id).ok_or(AudioError::UnknownVoice(id))
    }
}

fn validate_gain(gain: f32) -> Result<(), AudioError> {
    if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
        return Err(AudioError::InvalidConfiguration(
            "audio gain must be finite and between 0.0 and 1.0",
        ));
    }
    Ok(())
}

fn gain_to_decibels(gain: f32) -> Decibels {
    if gain <= 0.001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * gain.log10())
    }
}

fn map_playback_state(state: KiraPlaybackState) -> AudioPlaybackState {
    match state {
        KiraPlaybackState::Playing
        | KiraPlaybackState::Pausing
        | KiraPlaybackState::Resuming => AudioPlaybackState::Playing,
        KiraPlaybackState::Paused | KiraPlaybackState::WaitingToResume => {
            AudioPlaybackState::Paused
        }
        KiraPlaybackState::Stopping => AudioPlaybackState::Stopping,
        KiraPlaybackState::Stopped => AudioPlaybackState::Finished,
    }
}

#[cfg(test)]
mod tests {
    use super::{gain_to_decibels, map_playback_state, validate_gain};
    use crate::AudioPlaybackState;
    use kira::{Decibels, sound::PlaybackState as KiraPlaybackState};

    #[test]
    fn gain_validation_accepts_finite_unit_interval() {
        assert!(validate_gain(0.0).is_ok());
        assert!(validate_gain(0.5).is_ok());
        assert!(validate_gain(1.0).is_ok());
    }

    #[test]
    fn gain_validation_rejects_non_finite_and_out_of_range_values() {
        assert!(validate_gain(f32::NAN).is_err());
        assert!(validate_gain(f32::INFINITY).is_err());
        assert!(validate_gain(-0.01).is_err());
        assert!(validate_gain(1.01).is_err());
    }

    #[test]
    fn linear_gain_maps_to_kira_decibels() {
        assert_eq!(gain_to_decibels(0.0), Decibels::SILENCE);
        assert_eq!(gain_to_decibels(1.0), Decibels::IDENTITY);
        assert!((gain_to_decibels(0.5).0 + 6.0206).abs() < 0.001);
    }

    #[test]
    fn kira_playback_states_map_to_engine_states() {
        assert_eq!(
            map_playback_state(KiraPlaybackState::Playing),
            AudioPlaybackState::Playing
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::Pausing),
            AudioPlaybackState::Playing
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::Paused),
            AudioPlaybackState::Paused
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::WaitingToResume),
            AudioPlaybackState::Paused
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::Resuming),
            AudioPlaybackState::Playing
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::Stopping),
            AudioPlaybackState::Stopping
        );
        assert_eq!(
            map_playback_state(KiraPlaybackState::Stopped),
            AudioPlaybackState::Finished
        );
    }
}
