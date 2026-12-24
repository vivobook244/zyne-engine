//! Kira-backed desktop audio output and static sound playback.

use std::{collections::HashMap, path::Path};

use glam::{Quat, Vec3};
use kira::{
    AudioManager, AudioManagerSettings, Capacities, Decibels, DefaultBackend, Tween,
    listener::ListenerHandle,
    sound::{
        PlaybackState as KiraPlaybackState,
        static_sound::{StaticSoundData, StaticSoundHandle},
    },
    track::{MainTrackBuilder, SpatialTrackBuilder, SpatialTrackHandle},
};

use crate::{
    AudioEngineConfig, AudioError, AudioListenerPose, AudioPlaybackState, AudioPosition3,
    AudioSpatialSettings, AudioVoiceId,
};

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
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, AudioError> {
        let data = StaticSoundData::from_file(path)
            .map_err(|error| AudioError::AssetLoad(format!("{error:?}")))?;
        Ok(Self { data })
    }
}

enum AudioVoice {
    TwoDimensional(StaticSoundHandle),
    ThreeDimensional {
        sound: StaticSoundHandle,
        track: Box<SpatialTrackHandle>,
    },
}

impl AudioVoice {
    fn sound(&self) -> &StaticSoundHandle {
        match self {
            Self::TwoDimensional(sound) | Self::ThreeDimensional { sound, .. } => sound,
        }
    }

    fn sound_mut(&mut self) -> &mut StaticSoundHandle {
        match self {
            Self::TwoDimensional(sound) | Self::ThreeDimensional { sound, .. } => sound,
        }
    }
}

/// Owns the Kira output device, mixer, listener, and active sound voices.
///
/// The backend manager and all Kira handles remain private to this crate.
pub struct AudioEngine {
    // Handles are dropped before the manager so their command writers remain valid.
    voices: HashMap<AudioVoiceId, AudioVoice>,
    listener: ListenerHandle,
    manager: AudioManager<DefaultBackend>,
    next_voice_id: u64,
    max_active_voices: usize,
    master_volume: f32,
    listener_pose: AudioListenerPose,
}

impl AudioEngine {
    /// Initializes the default desktop audio output backend and its single listener.
    ///
    /// This operation is explicit and fallible; it does not silently fall back
    /// to a fake or headless audio device.
    ///
    /// # Errors
    ///
    /// Returns a backend-unavailable error if Kira cannot initialize audio output
    /// or allocate the listener.
    pub fn new(config: AudioEngineConfig) -> Result<Self, AudioError> {
        let settings = AudioManagerSettings {
            capacities: Capacities {
                sub_track_capacity: config.max_active_voices(),
                listener_capacity: 1,
                ..Capacities::default()
            },
            main_track_builder: MainTrackBuilder::new().sound_capacity(config.max_active_voices()),
            ..AudioManagerSettings::default()
        };
        let mut manager = AudioManager::<DefaultBackend>::new(settings)
            .map_err(|error| AudioError::BackendUnavailable(format!("{error:?}")))?;
        manager
            .main_track()
            .set_volume(gain_to_decibels(config.master_volume()), Tween::default());

        let listener_pose = AudioListenerPose::default();
        let listener = manager
            .add_listener(Vec3::ZERO, Quat::IDENTITY)
            .map_err(|error| AudioError::BackendUnavailable(format!("{error:?}")))?;

        Ok(Self {
            voices: HashMap::new(),
            listener,
            manager,
            next_voice_id: 1,
            max_active_voices: config.max_active_voices(),
            master_volume: config.master_volume(),
            listener_pose,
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
    pub fn set_master_volume(&mut self, gain: f32) -> Result<(), AudioError> {
        validate_gain(gain)?;
        self.manager
            .main_track()
            .set_volume(gain_to_decibels(gain), Tween::default());
        self.master_volume = gain;
        Ok(())
    }

    /// Updates the world position and orientation of the engine's single listener.
    pub fn set_listener_pose(&mut self, pose: AudioListenerPose) {
        self.listener.set_position(
            Vec3::from_array(pose.position().to_array()),
            Tween::default(),
        );
        let [x, y, z, w] = pose.orientation_xyzw();
        self.listener
            .set_orientation(Quat::from_xyzw(x, y, z, w), Tween::default());
        self.listener_pose = pose;
    }

    /// Returns the most recently assigned listener pose.
    #[must_use]
    pub const fn listener_pose(&self) -> AudioListenerPose {
        self.listener_pose
    }

    /// Starts a decoded clip as a non-spatial 2D voice.
    ///
    /// Finished voices are reclaimed before checking the configured voice budget.
    ///
    /// # Errors
    ///
    /// Returns an error if the voice budget or identifier space is exhausted, or
    /// Kira rejects the playback request.
    pub fn play(&mut self, clip: &AudioClip) -> Result<AudioVoiceId, AudioError> {
        self.play_with_looping(clip, false)
    }

    /// Starts a decoded clip as a looping, non-spatial 2D voice.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `play`.
    pub fn play_looping(&mut self, clip: &AudioClip) -> Result<AudioVoiceId, AudioError> {
        self.play_with_looping(clip, true)
    }

    fn play_with_looping(
        &mut self,
        clip: &AudioClip,
        looping: bool,
    ) -> Result<AudioVoiceId, AudioError> {
        self.reap_finished_voices();
        let id = self.allocate_voice_id()?;
        let data = if looping {
            clip.data.clone().loop_region(..)
        } else {
            clip.data.clone()
        };
        let handle = self
            .manager
            .play(data)
            .map_err(|error| AudioError::Playback(format!("{error:?}")))?;
        self.voices.insert(id, AudioVoice::TwoDimensional(handle));
        Ok(id)
    }

    /// Starts a decoded clip at a world position with listener-relative attenuation
    /// and stereo spatialization.
    ///
    /// The returned voice can be moved with `set_spatial_voice_position`.
    ///
    /// # Errors
    ///
    /// Returns an error if the voice budget or identifier space is exhausted, or
    /// Kira rejects track/voice creation.
    pub fn play_spatial(
        &mut self,
        clip: &AudioClip,
        position: AudioPosition3,
        spatial: AudioSpatialSettings,
    ) -> Result<AudioVoiceId, AudioError> {
        self.play_spatial_with_looping(clip, position, spatial, false)
    }

    /// Starts a looping 3D clip with listener-relative attenuation and stereo
    /// spatialization.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `play_spatial`.
    pub fn play_spatial_looping(
        &mut self,
        clip: &AudioClip,
        position: AudioPosition3,
        spatial: AudioSpatialSettings,
    ) -> Result<AudioVoiceId, AudioError> {
        self.play_spatial_with_looping(clip, position, spatial, true)
    }

    fn play_spatial_with_looping(
        &mut self,
        clip: &AudioClip,
        position: AudioPosition3,
        spatial: AudioSpatialSettings,
        looping: bool,
    ) -> Result<AudioVoiceId, AudioError> {
        self.reap_finished_voices();
        let id = self.allocate_voice_id()?;
        let data = if looping {
            clip.data.clone().loop_region(..)
        } else {
            clip.data.clone()
        };
        let mut track = self
            .manager
            .add_spatial_sub_track(
                &self.listener,
                Vec3::from_array(position.to_array()),
                SpatialTrackBuilder::new()
                    .distances((spatial.reference_distance(), spatial.max_distance()))
                    .sound_capacity(1),
            )
            .map_err(|error| AudioError::Playback(format!("{error:?}")))?;
        let sound = track
            .play(data)
            .map_err(|error| AudioError::Playback(format!("{error:?}")))?;
        self.voices.insert(
            id,
            AudioVoice::ThreeDimensional {
                sound,
                track: Box::new(track),
            },
        );
        Ok(id)
    }

    /// Moves an active 3D voice to a new world position.
    ///
    /// # Errors
    ///
    /// Returns `UnknownVoice` for an inactive ID or `VoiceNotSpatial` for a 2D voice.
    pub fn set_spatial_voice_position(
        &mut self,
        id: AudioVoiceId,
        position: AudioPosition3,
    ) -> Result<(), AudioError> {
        let voice = self
            .voices
            .get_mut(&id)
            .ok_or(AudioError::UnknownVoice(id))?;
        match voice {
            AudioVoice::TwoDimensional(_) => Err(AudioError::VoiceNotSpatial(id)),
            AudioVoice::ThreeDimensional { track, .. } => {
                track.set_position(Vec3::from_array(position.to_array()), Tween::default());
                Ok(())
            }
        }
    }

    /// Returns the current state of a voice, or None when it is unknown.
    #[must_use]
    pub fn voice_state(&self, id: AudioVoiceId) -> Option<AudioPlaybackState> {
        self.voices
            .get(&id)
            .map(|voice| map_playback_state(voice.sound().state()))
    }

    /// Pauses a voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
    pub fn pause(&mut self, id: AudioVoiceId) -> Result<(), AudioError> {
        self.voice_mut(id)?.pause(Tween::default());
        Ok(())
    }

    /// Resumes a paused voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
    pub fn resume(&mut self, id: AudioVoiceId) -> Result<(), AudioError> {
        self.voice_mut(id)?.resume(Tween::default());
        Ok(())
    }

    /// Stops a voice using Kira's default fade tween.
    ///
    /// # Errors
    ///
    /// Returns an unknown-voice error when the identifier is not active.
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
    pub fn set_voice_volume(&mut self, id: AudioVoiceId, gain: f32) -> Result<(), AudioError> {
        validate_gain(gain)?;
        self.voice_mut(id)?
            .set_volume(gain_to_decibels(gain), Tween::default());
        Ok(())
    }

    /// Removes voices whose playback has fully stopped.
    pub fn reap_finished_voices(&mut self) {
        self.voices
            .retain(|_, voice| voice.sound().state() != KiraPlaybackState::Stopped);
    }

    fn allocate_voice_id(&mut self) -> Result<AudioVoiceId, AudioError> {
        if self.voices.len() >= self.max_active_voices {
            return Err(AudioError::VoiceLimitReached);
        }
        let id = AudioVoiceId::new(self.next_voice_id).ok_or(AudioError::VoiceIdExhausted)?;
        self.next_voice_id = self.next_voice_id.checked_add(1).unwrap_or(0);
        Ok(id)
    }

    fn voice_mut(&mut self, id: AudioVoiceId) -> Result<&mut StaticSoundHandle, AudioError> {
        self.voices
            .get_mut(&id)
            .map(AudioVoice::sound_mut)
            .ok_or(AudioError::UnknownVoice(id))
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
        KiraPlaybackState::Playing | KiraPlaybackState::Pausing | KiraPlaybackState::Resuming => {
            AudioPlaybackState::Playing
        }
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
