//! Public runtime facade used by games built with ZYNE.
//! Game projects should depend on this crate rather than renderer internals.

mod animation;
mod animation_playback;
mod animation_pose;
mod application;
mod application_config;
mod camera_controller;
mod camera_mode;
mod character_animation_integration;
mod character_animation_state;
mod character_animation_state_registry;
mod character_movement;
pub mod diagnostics;
mod event_queue;
mod first_person_camera;
mod imported_model_animation;
mod imported_model_binding;
mod imported_model_pose;
mod interaction;
mod joint_palette;
mod mesh_conversion;
mod over_shoulder_camera;
mod scene_assets;
mod scene_audio;
mod scene_character_animation;
mod scene_loading;
mod scene_materials;
mod scene_physics;
mod scene_renderer;
mod third_person_camera;

pub use animation::{AnimationSamplingError, SampledAnimationValue, sample_animation_channel};
pub use animation_playback::{AnimationPlayback, AnimationPlaybackError};
pub use animation_pose::{LocalPoseEvaluationError, evaluate_local_pose};
pub use application::Application;
pub use application_config::ApplicationConfig;
pub use camera_controller::OrbitCameraController;
pub use camera_mode::{
    CameraModeConfig, CameraModeError, CameraModeParameters, CameraModeState, ThirdPersonCameraMode,
};
pub use character_animation_integration::{
    CharacterAnimationIntegrationError, apply_character_animation_state,
};
pub use character_animation_state::{
    CharacterAnimationState, CharacterAnimationStateConfig, CharacterAnimationStateError,
    CharacterMovementSnapshot, resolve_character_animation_state,
};
pub use character_animation_state_registry::{
    CharacterAnimationClipSet, CharacterAnimationStateEntry, CharacterAnimationStateRegistry,
    CharacterAnimationStateRegistryError,
};
pub use character_movement::{
    CharacterMovementConfig, CharacterMovementController, CharacterMovementError,
    CharacterMovementFrame,
};
pub use event_queue::EventQueue;
pub use first_person_camera::{
    FirstPersonCameraConfig, FirstPersonCameraController, FirstPersonCameraError,
};
pub use imported_model_animation::{
    ImportedModelAnimationController, ImportedModelAnimationError, ImportedModelAnimationRegistry,
};
pub use imported_model_binding::{
    ImportedModelBindingError, ImportedModelBindingRegistry, ImportedModelDrawResolutionError,
    ImportedModelInstanceBinding, ImportedModelNodeBinding, ImportedModelPrimitiveDraw,
};
pub use imported_model_pose::{
    ImportedModelPose, ImportedModelPoseError, ImportedModelPoseRegistry,
    ImportedModelPoseRegistryError,
};
pub use interaction::{
    InteractionCandidate, InteractionDispatchError, InteractionQuery, InteractionQueryError,
    InteractionTarget, dispatch_interaction, select_interaction_target,
};
pub use joint_palette::{
    JointPaletteEvaluationError, evaluate_joint_palette, evaluate_node_global_transforms,
};
pub use mesh_conversion::{PrimitiveMeshError, imported_primitive_to_mesh_data};
pub use over_shoulder_camera::{
    CameraShoulder, OverShoulderCameraConfig, OverShoulderCameraController, OverShoulderCameraError,
};
pub use scene_assets::{
    MissingAssetReference, ResolvedSceneAssetReference, SceneAssetResolverError,
    SceneAssetRuntimeStatus, SceneAssetStatusReport, SceneAssetValidationReport,
    resolve_scene_asset_statuses, validate_scene_asset_references,
};
pub use scene_audio::{
    SceneAudioData, SceneAudioEngine, SceneAudioSyncError, SceneAudioSynchronizer,
};
pub use scene_character_animation::{SceneCharacterAnimationData, SceneCharacterAnimationError};
pub use scene_loading::{LoadedScene, SceneAssetLoadError, load_scene_with_asset_diagnostics};
pub use scene_materials::{
    ResolvedSceneMaterial, ResolvedSceneTexture, SceneMaterialResolutionIssue,
    SceneMaterialResolutionReport, SceneTextureResolutionIssue, SceneTextureResolutionReport,
    UnresolvedSceneMaterial, UnresolvedSceneTexture, resolve_scene_materials,
    resolve_scene_textures,
};
pub use scene_physics::{SceneControllableCharacterEngine, ScenePhysicsEngine};
pub use scene_renderer::{
    SceneAnimatedModelEngine, SceneAnimationData, SceneAnimationEngine,
    SceneCharacterAnimationEngine, SceneEngine, SceneMaterialEngine, SceneMaterialRenderer,
    SceneMeshRenderer, SceneRenderError, SceneTextureEngine,
};
pub use third_person_camera::{
    ThirdPersonCameraConfig, ThirdPersonCameraController, ThirdPersonCameraError,
    ThirdPersonFollowOptions, ThirdPersonObstructionOptions,
};

pub use zyne_assets::AssetRegistry;
pub use zyne_audio::{
    AudioClip, AudioEngine, AudioEngineConfig, AudioError, AudioListenerPose, AudioPlaybackState,
    AudioPosition3, AudioSpatialSettings, AudioVoiceId,
};
pub use zyne_graphics::BloomSettings;
pub use zyne_core::{
    ButtonState, Engine, EngineConfig, EngineContext, EngineVersion, InputEvent, InputState,
    KeyCode, MouseButton, ScrollDelta, ZyneError, ZyneResult,
};
pub use zyne_math::{Camera3d, CameraError, Transform3d};
pub use zyne_physics::{
    ColliderPair, KinematicMoveError, OverlapEvent, OverlapKind, OverlapTransition, PhysicsError,
    PhysicsWorld,
};
pub use zyne_platform::PlatformEvent;
pub use zyne_scene::{
    CollisionFilter, Scene, SceneDocument, SceneEntityDocument, SceneEntityId, SceneError, SceneId,
    SceneLoadError, SceneSaveError,
};
