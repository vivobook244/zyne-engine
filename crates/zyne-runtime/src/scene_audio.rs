//! Runtime synchronization between scene audio components and the audio backend.

use std::collections::HashMap;

use glam::{Mat4, Vec4};
use zyne_assets::{AssetCache, AssetRegistry, ResourceKind};
use zyne_audio::{
    AudioClip, AudioEngine, AudioError, AudioListenerPose, AudioPosition3, AudioSpatialSettings,
    AudioVoiceId,
};
use zyne_scene::{AudioEmitter, AudioSpatialMode, Scene, SceneEntityId, SceneId};

/// Borrowed scene and audio resources exposed to one synchronization update.
pub struct SceneAudioData<'a> {
    scene: &'a Scene,
    registry: &'a AssetRegistry,
    clip_cache: &'a AssetCache<AudioClip>,
    audio: &'a mut AudioEngine,
}

impl<'a> SceneAudioData<'a> {
    /// Creates a disjoint borrowed view of the resources needed for scene audio.
    #[must_use]
    pub fn new(
        scene: &'a Scene,
        registry: &'a AssetRegistry,
        clip_cache: &'a AssetCache<AudioClip>,
        audio: &'a mut AudioEngine,
    ) -> Self {
        Self {
            scene,
            registry,
            clip_cache,
            audio,
        }
    }

    /// Synchronizes scene emitters and listeners with the supplied synchronizer.
    ///
    /// # Errors
    ///
    /// Returns an error if the audio backend rejects a playback or voice operation.
    pub fn update(
        &mut self,
        synchronizer: &mut SceneAudioSynchronizer,
    ) -> Result<(), SceneAudioSyncError> {
        synchronizer.update(self.scene, self.registry, self.clip_cache, self.audio)
    }
}

/// Engine contract for applications that opt into runtime-managed scene audio.
///
/// The game initializes and owns the output device and decoded audio cache.
pub trait SceneAudioEngine: crate::SceneEngine {
    /// Returns the scene, asset registry, decoded audio cache, and audio device.
    fn scene_audio_data(&mut self) -> SceneAudioData<'_>;

    /// Synchronizes scene audio after the variable update callback.
    ///
    /// # Errors
    ///
    /// Returns an error if the audio backend rejects a playback or voice operation.
    fn update_scene_audio(
        &mut self,
        synchronizer: &mut SceneAudioSynchronizer,
    ) -> Result<(), SceneAudioSyncError> {
        self.scene_audio_data().update(synchronizer)
    }
}

/// Error raised while synchronizing scene audio with the active output device.
#[derive(Debug)]
pub enum SceneAudioSyncError {
    /// The audio backend rejected a playback or voice update operation.
    Audio(AudioError),
}

impl std::fmt::Display for SceneAudioSyncError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Audio(error) => write!(formatter, "scene audio backend error: {error}"),
        }
    }
}

impl std::error::Error for SceneAudioSyncError {}

impl From<AudioError> for SceneAudioSyncError {
    fn from(value: AudioError) -> Self {
        Self::Audio(value)
    }
}

#[derive(Debug, Clone, Copy)]
struct EmitterVoice {
    emitter: AudioEmitter,
    asset_revision: u64,
    voice: Option<AudioVoiceId>,
    completed: bool,
}

/// Coordinates scene emitters/listeners with one explicitly initialized audio engine.
///
/// The synchronizer owns no device resources. The game owns the audio engine and
/// decoded clip cache; this type only tracks scene-to-voice assignments.
#[derive(Default)]
pub struct SceneAudioSynchronizer {
    scene_id: Option<SceneId>,
    voices: HashMap<SceneEntityId, EmitterVoice>,
}

impl SceneAudioSynchronizer {
    /// Creates an empty synchronizer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops voices belonging to the previous scene and synchronizes the current scene.
    ///
    /// Audio resources must already be decoded into `clip_cache`. Missing or
    /// unloaded clips are treated as temporarily unavailable; any previous voice
    /// for that emitter is stopped and will be started when the clip becomes resident.
    ///
    /// # Errors
    ///
    /// Returns an error if the backend rejects listener, playback, position, volume,
    /// or stop operations.
    pub fn update(
        &mut self,
        scene: &Scene,
        registry: &AssetRegistry,
        clip_cache: &AssetCache<AudioClip>,
        audio: &mut AudioEngine,
    ) -> Result<(), SceneAudioSyncError> {
        if self.scene_id.is_some_and(|id| id != scene.id()) {
            self.stop_all(audio)?;
        }
        self.scene_id = Some(scene.id());
        audio.reap_finished_voices();
        audio.set_listener_pose(select_listener_pose(scene));

        let mut live_emitters = Vec::new();
        for entity_id in scene.entity_ids() {
            let Some(emitter) = scene.entity_audio_emitter(entity_id) else {
                continue;
            };
            if !emitter.enabled() {
                continue;
            }
            live_emitters.push(entity_id);
            self.sync_emitter(entity_id, emitter, scene, registry, clip_cache, audio)?;
        }

        let stale = self
            .voices
            .keys()
            .filter(|entity_id| !live_emitters.contains(entity_id))
            .copied()
            .collect::<Vec<_>>();
        for entity_id in stale {
            self.stop_entity(entity_id, audio)?;
        }
        Ok(())
    }

    /// Stops all voices tracked by this synchronizer.
    ///
    /// # Errors
    ///
    /// Returns an error if the audio backend rejects a stop request.
    pub fn stop_all(&mut self, audio: &mut AudioEngine) -> Result<(), SceneAudioSyncError> {
        let entities = self.voices.keys().copied().collect::<Vec<_>>();
        for entity_id in entities {
            self.stop_entity(entity_id, audio)?;
        }
        self.scene_id = None;
        Ok(())
    }

    fn sync_emitter(
        &mut self,
        entity_id: SceneEntityId,
        emitter: AudioEmitter,
        scene: &Scene,
        registry: &AssetRegistry,
        clip_cache: &AssetCache<AudioClip>,
        audio: &mut AudioEngine,
    ) -> Result<(), SceneAudioSyncError> {
        let resource_id = emitter.clip();
        let Some(metadata) = registry.find(resource_id) else {
            self.stop_entity(entity_id, audio)?;
            return Ok(());
        };
        if metadata.kind() != ResourceKind::Audio || clip_cache.kind() != ResourceKind::Audio {
            self.stop_entity(entity_id, audio)?;
            return Ok(());
        }
        let Some(clip) = clip_cache.get(resource_id) else {
            self.stop_entity(entity_id, audio)?;
            return Ok(());
        };
        let Some(position) = entity_world_position(scene, entity_id) else {
            self.stop_entity(entity_id, audio)?;
            return Ok(());
        };
        let revision = clip_cache.revision(resource_id).unwrap_or(0);
        let needs_restart = self.voices.get(&entity_id).is_none_or(|state| {
            playback_config_changed(state.emitter, emitter) || state.asset_revision != revision
        });

        if needs_restart {
            self.stop_entity(entity_id, audio)?;
            let voice = start_voice(audio, clip, emitter, position)?;
            self.voices.insert(
                entity_id,
                EmitterVoice {
                    emitter,
                    asset_revision: revision,
                    voice: Some(voice),
                    completed: false,
                },
            );
            return Ok(());
        }

        let Some(state) = self.voices.get_mut(&entity_id) else {
            return Ok(());
        };
        if let Some(voice) = state.voice {
            if audio.voice_state(voice).is_none() {
                state.voice = None;
                state.completed = !emitter.looping();
            }
        }
        if state.voice.is_none() && !state.completed {
            let voice = start_voice(audio, clip, emitter, position)?;
            state.voice = Some(voice);
        } else if let Some(voice) = state.voice {
            if state.emitter.gain().to_bits() != emitter.gain().to_bits() {
                audio.set_voice_volume(voice, emitter.gain())?;
            }
            if emitter.spatial_mode() == AudioSpatialMode::ThreeDimensional {
                audio.set_spatial_voice_position(voice, position)?;
            }
        }
        state.emitter = emitter;
        Ok(())
    }

    fn stop_entity(
        &mut self,
        entity_id: SceneEntityId,
        audio: &mut AudioEngine,
    ) -> Result<(), SceneAudioSyncError> {
        if let Some(state) = self.voices.remove(&entity_id) {
            if let Some(voice) = state.voice {
                if audio.voice_state(voice).is_some() {
                    audio.stop(voice)?;
                }
            }
        }
        Ok(())
    }
}

fn playback_config_changed(previous: AudioEmitter, next: AudioEmitter) -> bool {
    previous.clip() != next.clip()
        || previous.looping() != next.looping()
        || previous.spatial_mode() != next.spatial_mode()
        || previous.reference_distance().to_bits() != next.reference_distance().to_bits()
        || previous.max_distance().to_bits() != next.max_distance().to_bits()
}

fn start_voice(
    audio: &mut AudioEngine,
    clip: &AudioClip,
    emitter: AudioEmitter,
    position: AudioPosition3,
) -> Result<AudioVoiceId, SceneAudioSyncError> {
    let voice = match emitter.spatial_mode() {
        AudioSpatialMode::TwoDimensional if emitter.looping() => audio.play_looping(clip)?,
        AudioSpatialMode::TwoDimensional => audio.play(clip)?,
        AudioSpatialMode::ThreeDimensional => {
            let spatial =
                AudioSpatialSettings::new(emitter.reference_distance(), emitter.max_distance())?;
            if emitter.looping() {
                audio.play_spatial_looping(clip, position, spatial)?
            } else {
                audio.play_spatial(clip, position, spatial)?
            }
        }
    };
    audio.set_voice_volume(voice, emitter.gain())?;
    Ok(voice)
}

fn select_listener_pose(scene: &Scene) -> AudioListenerPose {
    let mut selected: Option<(i32, SceneEntityId)> = None;
    for entity_id in scene.entity_ids() {
        let Some(listener) = scene.entity_audio_listener(entity_id) else {
            continue;
        };
        if !listener.enabled() {
            continue;
        }
        if selected.is_none_or(|(priority, _)| listener.priority() > priority) {
            selected = Some((listener.priority(), entity_id));
        }
    }
    selected
        .and_then(|(_, entity_id)| entity_listener_pose(scene, entity_id))
        .unwrap_or_default()
}

fn entity_listener_pose(scene: &Scene, entity_id: SceneEntityId) -> Option<AudioListenerPose> {
    let matrix = scene.entity_world_transform(entity_id)?;
    let transform = Mat4::from_cols(
        Vec4::from_array(matrix[0]),
        Vec4::from_array(matrix[1]),
        Vec4::from_array(matrix[2]),
        Vec4::from_array(matrix[3]),
    );
    let (_, rotation, translation) = transform.to_scale_rotation_translation();
    if !translation.is_finite() || !rotation.is_finite() {
        return None;
    }
    let position = AudioPosition3::new(translation.x, translation.y, translation.z).ok()?;
    AudioListenerPose::new(position, rotation.to_array()).ok()
}

fn entity_world_position(scene: &Scene, entity_id: SceneEntityId) -> Option<AudioPosition3> {
    let matrix = scene.entity_world_transform(entity_id)?;
    AudioPosition3::new(matrix[3][0], matrix[3][1], matrix[3][2]).ok()
}

#[cfg(test)]
mod tests {
    use super::{entity_world_position, select_listener_pose};
    use zyne_math::Transform3d;
    use zyne_scene::{AudioListener, Scene};

    #[test]
    fn listener_selection_uses_highest_priority_and_creation_order_for_ties() {
        let mut scene = Scene::new("audio listener selection").expect("scene should be valid");
        let first = scene
            .spawn_entity(
                "first",
                Transform3d::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .expect("transform should be valid"),
            )
            .expect("entity should spawn");
        let second = scene
            .spawn_entity(
                "second",
                Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .expect("transform should be valid"),
            )
            .expect("entity should spawn");
        scene.set_entity_audio_listener(first, Some(AudioListener::new(10)));
        scene.set_entity_audio_listener(second, Some(AudioListener::new(10)));

        assert_eq!(select_listener_pose(&scene).position().x(), 1.0);
        scene.set_entity_audio_listener(second, Some(AudioListener::new(11)));
        assert_eq!(select_listener_pose(&scene).position().x(), 2.0);
    }

    #[test]
    fn emitter_position_uses_world_transform_translation() {
        let mut scene = Scene::new("audio emitter position").expect("scene should be valid");
        let parent = scene
            .spawn_entity(
                "parent",
                Transform3d::new([4.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .expect("transform should be valid"),
            )
            .expect("entity should spawn");
        let child = scene
            .spawn_entity(
                "child",
                Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                    .expect("transform should be valid"),
            )
            .expect("entity should spawn");
        scene
            .set_entity_parent(child, Some(parent))
            .expect("parent assignment should succeed");
        assert_eq!(
            entity_world_position(&scene, child)
                .expect("position should resolve")
                .x(),
            6.0
        );
    }
}
