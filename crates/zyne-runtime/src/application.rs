use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use zyne_core::{Engine, EngineContext, ZyneError, ZyneResult};
use zyne_graphics::{BloomSettings, GraphicsContext};
use zyne_math::Camera3d;
use zyne_physics::PhysicsWorld;
use zyne_platform::{
    PlatformEvent, PlatformWindow, WindowControl, WindowEvent, WindowEventHandler, WindowRunner,
};

use crate::{
    ApplicationConfig, EventQueue, InputState, SceneAnimatedModelEngine, SceneAnimationEngine,
    SceneAudioEngine, SceneAudioSynchronizer, SceneCharacterAnimationEngine,
    SceneControllableCharacterEngine, SceneEngine, SceneMaterialEngine, SceneMaterialRenderer,
    SceneMeshRenderer, ScenePhysicsEngine, SceneTextureEngine,
};

const MAX_FIXED_UPDATES_PER_FRAME: u32 = 8;

type SceneRenderHook<E> =
    Box<dyn FnMut(&E, &mut GraphicsContext, Option<&Camera3d>) -> ZyneResult<()>>;
type SceneFixedUpdateHook<E> =
    Box<dyn FnMut(&mut E, &EngineContext, f32, &InputState) -> ZyneResult<()>>;
type SceneAnimationUpdateHook<E> = Box<dyn FnMut(&mut E, f32) -> ZyneResult<()>>;

/// Owns the desktop application configuration and starts the runtime loop.
#[derive(Debug, Clone)]
pub struct Application {
    config: ApplicationConfig,
    bloom_settings: BloomSettings,
}

impl Application {
    /// Creates an application after validating engine and window settings.
    ///
    /// # Errors
    ///
    /// Returns a configuration error before creating any operating-system
    /// resources.
    pub fn new(config: ApplicationConfig) -> ZyneResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            bloom_settings: BloomSettings::default(),
        })
    }

    /// Overrides the optional HDR bloom settings for this application.
    ///
    /// Bloom remains disabled unless explicitly enabled. This setting is
    /// applied when the native graphics context is created and does not alter
    /// the renderer-wide defaults used by other applications.
    #[must_use]
    pub fn with_bloom_settings(mut self, settings: BloomSettings) -> Self {
        self.bloom_settings = settings;
        self
    }

    /// Runs the native desktop event loop and manages the engine lifecycle.
    ///
    /// The engine is started after the native window is created. If startup
    /// succeeds, shutdown is attempted exactly once after the event loop exits,
    /// including when a later update or render operation fails.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, graphics, or platform error. A shutdown error
    /// is returned only when no earlier error occurred.
    pub fn run<E: Engine>(self, engine: E) -> ZyneResult<()> {
        self.run_with_render_hook(engine, None)
    }

    /// Runs an engine and automatically renders its scene mesh references.
    ///
    /// The engine supplies a scene, its asset registry, and a loaded CPU mesh
    /// cache through `SceneEngine`. Mesh uploads are retained by the runtime and
    /// shared by all entities referencing the same mesh.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, asset upload, graphics, or platform error.
    pub fn run_scene<E: SceneEngine>(self, engine: E) -> ZyneResult<()> {
        let mut renderer = SceneMeshRenderer::new();
        let hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            renderer
                .sync_meshes(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.mesh_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            renderer
                .render_scene(graphics, engine.scene(), engine.asset_registry(), camera)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        self.run_with_render_hook(engine, Some(hook))
    }

    /// Runs a scene engine with automatic scene audio synchronization and mesh rendering.
    ///
    /// The engine explicitly owns an initialized audio output device and a decoded
    /// `AssetCache<AudioClip>`. Audio playback is synchronized after the variable
    /// update callback and before scene rendering. Applications that do not opt
    /// into this entry point do not initialize or require an audio device.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, audio, asset upload, graphics, or platform error.
    pub fn run_scene_with_audio<E: SceneAudioEngine>(self, engine: E) -> ZyneResult<()> {
        let mut renderer = SceneMeshRenderer::new();
        let render_hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            renderer
                .sync_meshes(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.mesh_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            renderer
                .render_scene(graphics, engine.scene(), engine.asset_registry(), camera)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        let mut synchronizer = SceneAudioSynchronizer::new();
        let audio_hook: SceneAnimationUpdateHook<E> = Box::new(move |engine, _delta_seconds| {
            engine
                .update_scene_audio(&mut synchronizer)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))
        });
        self.run_with_hooks(engine, Some(render_hook), None, Some(audio_hook))
    }

    /// Runs a scene engine with persistent mesh and material assignments.
    ///
    /// In addition to the requirements of `SceneEngine`, the engine provides a
    /// loaded CPU material cache. Referenced materials are uploaded once and
    /// reused by scene entities across frames.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, asset upload, graphics, or platform error.
    pub fn run_scene_with_materials<E: SceneMaterialEngine>(self, engine: E) -> ZyneResult<()> {
        let mut mesh_renderer = SceneMeshRenderer::new();
        let mut material_renderer = SceneMaterialRenderer::new();
        let hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            mesh_renderer
                .sync_meshes(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.mesh_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_materials(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            mesh_renderer
                .render_scene_with_materials(
                    &material_renderer,
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    camera,
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        self.run_with_render_hook(engine, Some(hook))
    }

    /// Runs a scene engine with persistent mesh, material, and diffuse texture assignments.
    ///
    /// The engine provides loaded CPU caches for meshes, materials, and textures.
    /// Shared texture references are uploaded once and reused across material draws.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, asset upload, graphics, or platform error.
    pub fn run_scene_with_textures<E: SceneTextureEngine>(self, engine: E) -> ZyneResult<()> {
        let mut mesh_renderer = SceneMeshRenderer::new();
        let mut material_renderer = SceneMaterialRenderer::new();
        let hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            mesh_renderer
                .sync_meshes(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.mesh_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_materials(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_textures(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                    engine.texture_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            mesh_renderer
                .render_scene_with_materials(
                    &material_renderer,
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    camera,
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        self.run_with_render_hook(engine, Some(hook))
    }

    /// Runs a scene engine with runtime-managed fixed-tick collision detection.
    ///
    /// The engine owns the scene and exposes mutable access through
    /// `ScenePhysicsEngine`. After each successful fixed-update callback, the
    /// runtime advances its physics world and delivers the resulting overlap
    /// transitions before variable update and rendering.
    ///
    /// This entry point currently uses the standard scene mesh renderer.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, physics, graphics, asset upload, or platform error.
    pub fn run_scene_with_physics<E: ScenePhysicsEngine>(self, engine: E) -> ZyneResult<()> {
        let mut renderer = SceneMeshRenderer::new();
        let render_hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            renderer
                .sync_meshes(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.mesh_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            renderer
                .render_scene(graphics, engine.scene(), engine.asset_registry(), camera)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        let mut physics = PhysicsWorld::new();
        let fixed_update_hook: SceneFixedUpdateHook<E> =
            Box::new(move |engine, context, fixed_delta_seconds, input| {
                engine.on_fixed_update_with_scene_and_physics(
                    context,
                    fixed_delta_seconds,
                    input,
                    &physics,
                )?;
                let events = physics
                    .step(engine.scene())
                    .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
                engine.on_physics_events(context, events)
            });
        self.run_with_hooks(engine, Some(render_hook), Some(fixed_update_hook), None)
    }

    /// Runs a scene engine with automatic imported-model animation updates.
    ///
    /// Animation controllers advance using the variable frame delta after
    /// `Engine::on_update_with_input` succeeds and before render extraction begins.
    /// The engine explicitly supplies its scene, imported-model bindings, loaded
    /// imported assets, animation controllers, and pose registry.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, animation, graphics, or platform error.
    pub fn run_scene_with_animations<E: SceneAnimationEngine>(self, engine: E) -> ZyneResult<()> {
        let animation_hook: SceneAnimationUpdateHook<E> = Box::new(|engine, delta_seconds| {
            engine
                .update_scene_animations(delta_seconds)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))
        });
        self.run_with_hooks(engine, None, None, Some(animation_hook))
    }

    /// Runs a scene with automatically updated and rendered imported animated models.
    ///
    /// The engine supplies imported model data, instance bindings, evaluated pose
    /// snapshots, and CPU material/texture caches. Animation updates run after the
    /// variable update callback and before imported-model mesh extraction and draw
    /// submission. The renderer uses the same animated joint palettes for lit
    /// geometry and directional-shadow passes.
    ///
    /// This entry point renders bound imported-model entities. Ordinary scene mesh
    /// entities are not submitted by this imported-model render path.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, animation, asset upload, graphics, or platform error.
    pub fn run_scene_with_animated_models<E: SceneAnimatedModelEngine>(
        self,
        engine: E,
    ) -> ZyneResult<()> {
        let mut mesh_renderer = SceneMeshRenderer::new();
        let mut material_renderer = SceneMaterialRenderer::new();
        let render_hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            let hidden_entities = engine
                .scene()
                .entity_ids()
                .into_iter()
                .filter(|entity_id| !engine.is_imported_model_render_visible(*entity_id));
            mesh_renderer.set_hidden_imported_entities(hidden_entities);
            material_renderer
                .sync_materials(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_textures(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                    engine.texture_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            mesh_renderer
                .sync_and_render_imported_models(
                    &material_renderer,
                    graphics,
                    engine.scene(),
                    engine.imported_model_assets(),
                    engine.imported_model_bindings(),
                    engine.imported_model_poses(),
                    engine.mesh_cache(),
                    camera,
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        let animation_hook: SceneAnimationUpdateHook<E> = Box::new(|engine, delta_seconds| {
            engine
                .update_scene_animations(delta_seconds)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))
        });
        self.run_with_hooks(engine, Some(render_hook), None, Some(animation_hook))
    }

    /// Runs a scene with imported character animations driven by caller-owned movement snapshots.
    ///
    /// After the engine's variable update, the runtime resolves each registered
    /// character's state, switches its configured clip when needed, advances
    /// animation playback, and then extracts/renders imported-model poses.
    /// Movement, gravity, collision, and ground detection remain engine-owned.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, character-animation, asset upload, graphics,
    /// or platform error.
    pub fn run_scene_with_character_animations<E: SceneCharacterAnimationEngine>(
        self,
        engine: E,
    ) -> ZyneResult<()> {
        let mut mesh_renderer = SceneMeshRenderer::new();
        let mut material_renderer = SceneMaterialRenderer::new();
        let render_hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            let hidden_entities = engine
                .scene()
                .entity_ids()
                .into_iter()
                .filter(|entity_id| !engine.is_imported_model_render_visible(*entity_id));
            mesh_renderer.set_hidden_imported_entities(hidden_entities);
            material_renderer
                .sync_materials(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_textures(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                    engine.texture_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            mesh_renderer
                .sync_and_render_imported_models(
                    &material_renderer,
                    graphics,
                    engine.scene(),
                    engine.imported_model_assets(),
                    engine.imported_model_bindings(),
                    engine.imported_model_poses(),
                    engine.mesh_cache(),
                    camera,
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        let animation_hook: SceneAnimationUpdateHook<E> = Box::new(|engine, delta_seconds| {
            engine
                .update_scene_character_animations(delta_seconds)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))
        });
        self.run_with_hooks(engine, Some(render_hook), None, Some(animation_hook))
    }

    /// Runs a controllable character scene with fixed-tick physics and animated-model rendering.
    ///
    /// The engine implements both `ScenePhysicsEngine` and
    /// `SceneCharacterAnimationEngine`. Its fixed-update callback is responsible
    /// for applying character movement and publishing movement snapshots. The
    /// runtime then steps collision detection and delivers overlap events. After
    /// the variable update succeeds, character states and animation playback are
    /// advanced before imported models are rendered with the engine's current camera.
    ///
    /// Existing physics-only and animation-only entry points remain unchanged.
    ///
    /// # Errors
    ///
    /// Returns the first runtime, physics, character-animation, asset upload,
    /// graphics, or platform error.
    pub fn run_scene_with_controllable_characters<E: SceneControllableCharacterEngine>(
        self,
        engine: E,
    ) -> ZyneResult<()> {
        let mut mesh_renderer = SceneMeshRenderer::new();
        let mut material_renderer = SceneMaterialRenderer::new();
        let render_hook: SceneRenderHook<E> = Box::new(move |engine, graphics, camera| {
            let hidden_entities = engine
                .scene()
                .entity_ids()
                .into_iter()
                .filter(|entity_id| !engine.is_imported_model_render_visible(*entity_id));
            mesh_renderer.set_hidden_imported_entities(hidden_entities);
            material_renderer
                .sync_materials(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            material_renderer
                .sync_textures(
                    graphics,
                    engine.scene(),
                    engine.asset_registry(),
                    engine.material_cache(),
                    engine.texture_cache(),
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            mesh_renderer
                .sync_and_render_imported_models(
                    &material_renderer,
                    graphics,
                    engine.scene(),
                    engine.imported_model_assets(),
                    engine.imported_model_bindings(),
                    engine.imported_model_poses(),
                    engine.mesh_cache(),
                    camera,
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            Ok(())
        });
        let mut physics = PhysicsWorld::new();
        let fixed_update_hook: SceneFixedUpdateHook<E> =
            Box::new(move |engine, context, fixed_delta_seconds, input| {
                engine.on_fixed_update_with_scene_and_physics(
                    context,
                    fixed_delta_seconds,
                    input,
                    &physics,
                )?;
                let events = physics
                    .step(engine.scene_mut())
                    .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
                engine.on_physics_events(context, events)
            });
        let animation_hook: SceneAnimationUpdateHook<E> = Box::new(|engine, delta_seconds| {
            engine
                .update_scene_character_animations(delta_seconds)
                .map_err(|error| ZyneError::Subsystem(error.to_string()))
        });
        self.run_with_hooks(
            engine,
            Some(render_hook),
            Some(fixed_update_hook),
            Some(animation_hook),
        )
    }

    fn run_with_render_hook<E: Engine>(
        self,
        engine: E,
        render_hook: Option<SceneRenderHook<E>>,
    ) -> ZyneResult<()> {
        self.run_with_hooks(engine, render_hook, None, None)
    }

    fn run_with_hooks<E: Engine>(
        self,
        engine: E,
        render_hook: Option<SceneRenderHook<E>>,
        fixed_update_hook: Option<SceneFixedUpdateHook<E>>,
        animation_update_hook: Option<SceneAnimationUpdateHook<E>>,
    ) -> ZyneResult<()> {
        let context = EngineContext::new(self.config.engine().clone())?;
        let fixed_delta = 1.0 / f64::from(self.config.engine().fixed_timestep_hz);
        let frame_interval = Duration::from_secs_f64(fixed_delta);
        let state = Rc::new(RefCell::new(RuntimeState {
            engine,
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook,
            fixed_update_hook,
            animation_update_hook,
            events: EventQueue::new(),
            input: InputState::new(),
            started: false,
            suspended: false,
            failure: None,
            last_frame: None,
            next_frame: None,
            accumulator: 0.0,
            fixed_delta,
            frame_interval,
            max_frame_delta: f64::from(self.config.engine().max_frame_delta_seconds),
            bloom_settings: self.bloom_settings,
        }));

        let runner = ApplicationRunner {
            state: Rc::clone(&state),
        };
        let platform_result = WindowRunner::run(self.config.window().clone(), runner);

        let mut state = state.borrow_mut();
        let mut failure = state.failure.take();

        if state.started {
            let shutdown_result = {
                let RuntimeState {
                    engine, context, ..
                } = &mut *state;
                engine.on_shutdown(context)
            };
            if let Err(error) = shutdown_result {
                tracing::error!(%error, "engine shutdown callback failed");
                if failure.is_none() {
                    failure = Some(error);
                }
            }
            state.started = false;
        }

        // Keep the graphics context alive through the engine shutdown callback.
        drop(state.graphics.take());
        drop(state);

        if let Some(error) = failure {
            return Err(error);
        }

        platform_result.map_err(|error| ZyneError::Subsystem(error.to_string()))
    }
}

struct RuntimeState<E> {
    engine: E,
    context: EngineContext,
    graphics: Option<GraphicsContext>,
    render_hook: Option<SceneRenderHook<E>>,
    fixed_update_hook: Option<SceneFixedUpdateHook<E>>,
    animation_update_hook: Option<SceneAnimationUpdateHook<E>>,
    events: EventQueue,
    input: InputState,
    started: bool,
    suspended: bool,
    failure: Option<ZyneError>,
    last_frame: Option<Instant>,
    next_frame: Option<Instant>,
    accumulator: f64,
    fixed_delta: f64,
    frame_interval: Duration,
    max_frame_delta: f64,
    bloom_settings: BloomSettings,
}

struct ApplicationRunner<E> {
    state: Rc<RefCell<RuntimeState<E>>>,
}

impl<E: Engine> WindowEventHandler for ApplicationRunner<E> {
    fn on_window_created(&mut self, window: &PlatformWindow) -> Result<(), String> {
        let mut graphics = GraphicsContext::new(window).map_err(|error| error.to_string())?;
        let mut state = self.state.borrow_mut();
        graphics.set_bloom_settings(state.bloom_settings);
        state.graphics = Some(graphics);
        let startup_result = {
            let RuntimeState {
                engine, context, ..
            } = &mut *state;
            engine.on_start(context)
        };
        match startup_result {
            Ok(()) => {
                state.started = true;
                let now = Instant::now();
                state.last_frame = Some(now);
                state.next_frame = Some(now);
                tracing::info!("engine startup completed");
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                state.failure = Some(error);
                Err(message)
            }
        }
    }

    fn on_platform_event(
        &mut self,
        event: PlatformEvent,
        window: &PlatformWindow,
    ) -> Result<WindowControl, String> {
        match &event {
            PlatformEvent::Window(WindowEvent::Resized { width, height }) => {
                if let Some(graphics) = self.state.borrow_mut().graphics.as_mut() {
                    graphics.resize(*width, *height);
                }
            }
            PlatformEvent::Window(WindowEvent::ScaleFactorChanged { .. })
            | PlatformEvent::Resumed => {
                let size = window.inner_size();
                if let Some(graphics) = self.state.borrow_mut().graphics.as_mut() {
                    graphics.resize(size.width, size.height);
                }
            }
            PlatformEvent::Suspended => {
                if let Some(graphics) = self.state.borrow_mut().graphics.as_mut() {
                    graphics.suspend();
                }
            }
            _ => {}
        }

        match &event {
            PlatformEvent::Window(WindowEvent::Resized { width, height }) => {
                tracing::info!(width, height, "application window resized");
            }
            PlatformEvent::Window(WindowEvent::ScaleFactorChanged { scale_factor }) => {
                tracing::info!(scale_factor, "application window scale factor changed");
            }
            _ => {}
        }

        let should_exit = matches!(&event, PlatformEvent::Window(WindowEvent::CloseRequested));
        self.state.borrow_mut().events.push(event);
        Ok(if should_exit {
            WindowControl::Exit
        } else {
            WindowControl::Continue
        })
    }

    fn on_about_to_wait(&mut self) -> Result<Option<Instant>, String> {
        let mut state = self.state.borrow_mut();

        if let Err(error) = update_runtime(&mut state) {
            let message = error.to_string();
            state.failure = Some(error);
            return Err(message);
        }

        if state.suspended {
            return Ok(None);
        }

        Ok(state.next_frame)
    }
}

fn run_pre_fixed_update<E: Engine>(state: &mut RuntimeState<E>) -> ZyneResult<()> {
    let RuntimeState {
        engine,
        context,
        input,
        ..
    } = state;
    engine.on_pre_fixed_update_with_input(context, input)
}

fn update_runtime<E: Engine>(state: &mut RuntimeState<E>) -> ZyneResult<()> {
    for event in state.events.drain() {
        match event {
            PlatformEvent::Resumed => {
                state.suspended = false;
                let now = Instant::now();
                state.last_frame = Some(now);
                state.next_frame = Some(now);
                state.accumulator = 0.0;
            }
            PlatformEvent::Suspended => {
                state.suspended = true;
                state.last_frame = None;
                state.next_frame = None;
                state.accumulator = 0.0;
            }
            PlatformEvent::Window(WindowEvent::Focused(false)) => state.input.reset(),
            PlatformEvent::Input(input) => state.input.process_event(input),
            PlatformEvent::Window(_) => {}
        }
    }

    if state.suspended || !state.started {
        return Ok(());
    }

    let now = Instant::now();
    let Some(deadline) = state.next_frame else {
        state.next_frame = Some(now);
        return Ok(());
    };

    if now < deadline {
        return Ok(());
    }

    let elapsed = state.last_frame.map_or(0.0, |last_frame| {
        now.duration_since(last_frame).as_secs_f64()
    });
    let delta = elapsed.min(state.max_frame_delta);
    state.last_frame = Some(now);
    state.accumulator += delta;

    let fixed_delta = state.fixed_delta;
    // The engine callback contract uses f32 seconds; timing remains f64 internally.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let fixed_delta_seconds = fixed_delta as f32;
    let mut fixed_updates = 0;
    let fixed_update_started = Instant::now();

    run_pre_fixed_update(state)?;

    while state.accumulator >= fixed_delta && fixed_updates < MAX_FIXED_UPDATES_PER_FRAME {
        let fixed_update_result = {
            let RuntimeState {
                engine,
                context,
                input,
                fixed_update_hook,
                ..
            } = state;
            if let Some(fixed_update_hook) = fixed_update_hook.as_mut() {
                fixed_update_hook(engine, context, fixed_delta_seconds, input)
            } else {
                engine.on_fixed_update_with_input(context, fixed_delta_seconds, input)
            }
        };
        fixed_update_result?;
        state.input.end_fixed_update();
        state.accumulator -= fixed_delta;
        fixed_updates += 1;
    }

    let fixed_update_elapsed = fixed_update_started.elapsed();

    if state.accumulator >= fixed_delta {
        tracing::warn!(
            fixed_updates,
            fixed_update_elapsed_ms = fixed_update_elapsed.as_secs_f64() * 1_000.0,
            remaining_seconds = state.accumulator,
            "fixed update catch-up limit reached; dropping excess simulation time"
        );
        state.accumulator %= fixed_delta;
    }

    // The engine callback contract uses f32 seconds; timing remains f64 internally.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let frame_delta_seconds = delta as f32;
    let variable_update_started = Instant::now();
    let update_result = {
        let RuntimeState {
            engine,
            context,
            input,
            ..
        } = state;
        engine.on_update_with_input(context, frame_delta_seconds, input)
    };
    update_result?;
    tracing::trace!(
        variable_update_elapsed_us = variable_update_started.elapsed().as_secs_f64() * 1_000_000.0,
        "variable update callback completed"
    );

    let render_started = Instant::now();
    update_scene_animations_then_render(state, frame_delta_seconds, render_runtime_frame)?;
    tracing::trace!(
        render_elapsed_ms = render_started.elapsed().as_secs_f64() * 1_000.0,
        "runtime frame rendered"
    );

    // Keep transient input available while the runtime waits for the next frame.
    // Clear it only after callbacks have observed the current frame's events.
    state.input.begin_frame();
    state.next_frame = Some(now + state.frame_interval);

    Ok(())
}

fn update_scene_animations_then_render<E>(
    state: &mut RuntimeState<E>,
    delta_seconds: f32,
    render: impl FnOnce(&mut RuntimeState<E>) -> ZyneResult<()>,
) -> ZyneResult<()> {
    update_scene_animations(state, delta_seconds)?;
    render(state)
}

fn update_scene_animations<E>(state: &mut RuntimeState<E>, delta_seconds: f32) -> ZyneResult<()> {
    let RuntimeState {
        engine,
        animation_update_hook,
        ..
    } = state;
    if let Some(animation_update_hook) = animation_update_hook.as_mut() {
        animation_update_hook(engine, delta_seconds)?;
    }
    Ok(())
}

fn render_runtime_frame<E: Engine>(state: &mut RuntimeState<E>) -> ZyneResult<()> {
    let camera = {
        let RuntimeState {
            engine,
            context,
            graphics,
            ..
        } = state;
        graphics.as_ref().and_then(|graphics| {
            let (width, height) = graphics.surface_size();
            if height > 0 {
                #[allow(clippy::cast_precision_loss)]
                let aspect_ratio = width as f32 / height as f32;
                engine.camera(context, aspect_ratio)
            } else {
                None
            }
        })
    };

    let RuntimeState {
        engine,
        graphics,
        render_hook,
        ..
    } = state;
    if let Some(graphics) = graphics.as_mut() {
        if let Some(exposure_ev) = engine.presentation_exposure_ev() {
            if (graphics.exposure_ev() - exposure_ev).abs() > f32::EPSILON {
                graphics
                    .set_exposure_ev(exposure_ev)
                    .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
            }
        }
        if let Some(render_hook) = render_hook.as_mut() {
            render_hook(engine, graphics, camera.as_ref())?;
        } else {
            let render_transforms = engine.render_transforms();
            let render_result = if let Some(transforms) = render_transforms.as_ref() {
                graphics.render_frame_with_transforms(camera.as_ref(), transforms)
            } else if let Some(camera) = camera.as_ref() {
                graphics.render_frame_with_camera(camera)
            } else {
                graphics.render_frame()
            };
            render_result.map_err(|error| ZyneError::Subsystem(error.to_string()))?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        rc::Rc,
        time::{Duration, Instant},
    };

    use super::{
        Application, ApplicationConfig, MAX_FIXED_UPDATES_PER_FRAME, RuntimeState, update_runtime,
        update_scene_animations_then_render,
    };
    use crate::{EventQueue, InputState};
    use zyne_core::{
        ButtonState, Engine, EngineConfig, EngineContext, InputEvent, KeyCode, ZyneError,
        ZyneResult,
    };
    use zyne_platform::{PlatformEvent, WindowConfig, WindowEvent, WindowSize};

    struct RecordingEngine {
        callbacks: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Engine for RecordingEngine {
        fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }

        fn on_fixed_update(
            &mut self,
            _context: &EngineContext,
            _fixed_delta_seconds: f32,
        ) -> ZyneResult<()> {
            self.callbacks.borrow_mut().push("fixed");
            Ok(())
        }

        fn on_update(&mut self, _context: &EngineContext, _delta_seconds: f32) -> ZyneResult<()> {
            self.callbacks.borrow_mut().push("variable");
            Ok(())
        }

        fn on_update_with_input(
            &mut self,
            _context: &EngineContext,
            _delta_seconds: f32,
            input: &InputState,
        ) -> ZyneResult<()> {
            let callback = if input.just_key_pressed(KeyCode::W) {
                "input-w"
            } else {
                "variable"
            };
            self.callbacks.borrow_mut().push(callback);
            Ok(())
        }

        fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    enum FrameKeyObservation {
        JustPressed,
        Held,
        JustReleased,
        Up,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum FixedKeyObservation {
        JustPressed,
        JustReleased,
        Up,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct InputObservation {
        frame: FrameKeyObservation,
        fixed: FixedKeyObservation,
    }

    struct InputRecordingEngine {
        observations: Rc<RefCell<Vec<InputObservation>>>,
    }

    impl Engine for InputRecordingEngine {
        fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }

        fn on_fixed_update_with_input(
            &mut self,
            _context: &EngineContext,
            _fixed_delta_seconds: f32,
            input: &InputState,
        ) -> ZyneResult<()> {
            let frame = if input.just_key_pressed(KeyCode::Space) {
                FrameKeyObservation::JustPressed
            } else if input.just_key_released(KeyCode::Space) {
                FrameKeyObservation::JustReleased
            } else if input.is_key_pressed(KeyCode::Space) {
                FrameKeyObservation::Held
            } else {
                FrameKeyObservation::Up
            };
            let fixed = if input.just_fixed_key_pressed(KeyCode::Space) {
                FixedKeyObservation::JustPressed
            } else if input.just_fixed_key_released(KeyCode::Space) {
                FixedKeyObservation::JustReleased
            } else {
                FixedKeyObservation::Up
            };
            self.observations
                .borrow_mut()
                .push(InputObservation { frame, fixed });
            Ok(())
        }

        fn on_update(&mut self, _context: &EngineContext, _delta_seconds: f32) -> ZyneResult<()> {
            Ok(())
        }

        fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }
    }

    struct PreFixedRecordingEngine {
        callbacks: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Engine for PreFixedRecordingEngine {
        fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }

        fn on_pre_fixed_update_with_input(
            &mut self,
            _context: &EngineContext,
            _input: &InputState,
        ) -> ZyneResult<()> {
            self.callbacks.borrow_mut().push("pre-fixed");
            Ok(())
        }

        fn on_fixed_update(
            &mut self,
            _context: &EngineContext,
            _fixed_delta_seconds: f32,
        ) -> ZyneResult<()> {
            self.callbacks.borrow_mut().push("fixed");
            Ok(())
        }

        fn on_update(&mut self, _context: &EngineContext, _delta_seconds: f32) -> ZyneResult<()> {
            self.callbacks.borrow_mut().push("variable");
            Ok(())
        }

        fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
            Ok(())
        }
    }

    #[test]
    fn pre_fixed_update_runs_once_when_frame_has_no_fixed_ticks() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(1))
            .expect("1 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: PreFixedRecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: None,
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(now),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        update_runtime(&mut state).expect("runtime update should succeed");

        assert_eq!(*callbacks.borrow(), ["pre-fixed", "variable"]);
    }

    #[test]
    fn pre_fixed_update_runs_once_before_multiple_fixed_ticks() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(45))
            .expect("45 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: PreFixedRecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: None,
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(now),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        update_runtime(&mut state).expect("runtime update should succeed");

        let callbacks = callbacks.borrow();
        assert_eq!(callbacks.first(), Some(&"pre-fixed"));
        assert_eq!(callbacks.last(), Some(&"variable"));
        assert_eq!(
            callbacks
                .iter()
                .filter(|&&name| name == "pre-fixed")
                .count(),
            1
        );
        let fixed_updates = callbacks.iter().filter(|&&name| name == "fixed").count();
        assert!(
            fixed_updates >= 4,
            "expected multiple fixed ticks, got {fixed_updates}"
        );
        assert!(
            callbacks[1..callbacks.len() - 1]
                .iter()
                .all(|&name| name == "fixed"),
            "all fixed ticks must run between pre-fixed and variable callbacks"
        );
    }

    #[test]
    fn focus_loss_cancels_pending_press_before_fixed_update() {
        let observations = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(20))
            .expect("20 ms should fit before the current instant");
        let next_frame = now
            .checked_sub(Duration::from_millis(1))
            .expect("1 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: InputRecordingEngine {
                observations: Rc::clone(&observations),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: None,
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(next_frame),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        state.events.push(PlatformEvent::Input(InputEvent::Key {
            code: KeyCode::Space,
            state: ButtonState::Pressed,
            repeat: false,
        }));
        state
            .events
            .push(PlatformEvent::Window(WindowEvent::Focused(false)));

        update_runtime(&mut state).expect("runtime update should succeed");

        let observations = observations.borrow();
        assert!(!observations.is_empty(), "fixed update should run");
        assert_eq!(observations[0].frame, FrameKeyObservation::JustReleased);
        assert_eq!(observations[0].fixed, FixedKeyObservation::JustReleased);
        assert!(
            observations
                .iter()
                .all(|observation| { observation.frame == FrameKeyObservation::JustReleased })
        );
        assert!(
            observations
                .iter()
                .skip(1)
                .all(|observation| observation.fixed == FixedKeyObservation::Up)
        );
    }

    #[test]
    fn fixed_press_edge_survives_a_render_frame_without_fixed_update() {
        let observations = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(1))
            .expect("1 ms should fit before the current instant");
        let next_frame = now
            .checked_sub(Duration::from_millis(1))
            .expect("1 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: InputRecordingEngine {
                observations: Rc::clone(&observations),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: None,
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(next_frame),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        state.events.push(PlatformEvent::Input(InputEvent::Key {
            code: KeyCode::Space,
            state: ButtonState::Pressed,
            repeat: false,
        }));

        update_runtime(&mut state).expect("render frame without fixed update should succeed");
        assert!(observations.borrow().is_empty());
        assert!(!state.input.just_key_pressed(KeyCode::Space));
        assert!(state.input.just_fixed_key_pressed(KeyCode::Space));

        let next_now = Instant::now();
        state.last_frame = Some(
            next_now
                .checked_sub(Duration::from_millis(25))
                .expect("25 ms should fit before the current instant"),
        );
        state.next_frame = Some(
            next_now
                .checked_sub(Duration::from_millis(1))
                .expect("1 ms should fit before the current instant"),
        );

        update_runtime(&mut state).expect("fixed updates should consume pending input");

        let observations = observations.borrow();
        assert_eq!(observations.len(), 2);
        assert_eq!(
            observations[0],
            InputObservation {
                frame: FrameKeyObservation::Held,
                fixed: FixedKeyObservation::JustPressed,
            }
        );
        assert_eq!(
            observations[1],
            InputObservation {
                frame: FrameKeyObservation::Held,
                fixed: FixedKeyObservation::Up,
            }
        );
    }

    #[test]
    fn animation_update_runs_after_variable_update() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let animation_deltas = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(20))
            .expect("20 ms should fit before the current instant");
        let recorded_deltas = Rc::clone(&animation_deltas);
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: Some(Box::new(move |engine, delta| {
                engine.callbacks.borrow_mut().push("animation");
                recorded_deltas.borrow_mut().push(delta);
                Ok(())
            })),
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(now),
            accumulator: 0.0,
            fixed_delta: 1.0,
            frame_interval: Duration::from_secs(1),
            max_frame_delta: 0.1,
        };

        update_runtime(&mut state).expect("runtime update should succeed");

        assert_eq!(*callbacks.borrow(), ["variable", "animation"]);
        let deltas = animation_deltas.borrow();
        assert_eq!(deltas.len(), 1);
        assert!(
            (0.02..=0.1).contains(&deltas[0]),
            "animation hook should receive the capped variable frame delta, got {}",
            deltas[0]
        );
    }

    #[test]
    fn animation_update_precedes_render_extraction() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: Some(Box::new(|engine, _delta| {
                engine.callbacks.borrow_mut().push("animation");
                Ok(())
            })),
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: None,
            next_frame: None,
            accumulator: 0.0,
            fixed_delta: 1.0,
            frame_interval: Duration::from_secs(1),
            max_frame_delta: 0.1,
        };

        update_scene_animations_then_render(&mut state, 0.016, |state| {
            state
                .engine
                .callbacks
                .borrow_mut()
                .push("render-extraction");
            Ok(())
        })
        .expect("animation and render callbacks should succeed");

        assert_eq!(*callbacks.borrow(), ["animation", "render-extraction"]);
    }

    #[test]
    fn rejects_invalid_configuration_before_running() {
        let config = ApplicationConfig::with_window_config(
            EngineConfig::default(),
            WindowConfig {
                size: WindowSize::new(0, 720),
                ..WindowConfig::default()
            },
        );

        assert!(matches!(
            Application::new(config),
            Err(ZyneError::Subsystem(_))
        ));
    }

    #[test]
    fn accepts_default_configuration() {
        assert!(Application::new(ApplicationConfig::default()).is_ok());
    }

    #[test]
    fn fixed_updates_are_bounded_and_input_reaches_frame_callback() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig {
            fixed_timestep_hz: 100,
            max_frame_delta_seconds: 0.5,
            ..EngineConfig::default()
        })
        .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(500))
            .expect("500 ms should fit before the current instant");
        let next_frame = now
            .checked_sub(Duration::from_millis(1))
            .expect("1 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: Some(Box::new(|engine, context, delta, input| {
                engine.on_fixed_update_with_input(context, delta, input)?;
                engine.callbacks.borrow_mut().push("physics");
                Ok(())
            })),
            animation_update_hook: None,
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(next_frame),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.5,
        };

        state.events.push(PlatformEvent::Input(InputEvent::Key {
            code: KeyCode::W,
            state: ButtonState::Pressed,
            repeat: false,
        }));

        state.next_frame = Some(now + Duration::from_secs(1));
        update_runtime(&mut state).expect("waiting runtime update should succeed");

        state.next_frame = Some(now);
        update_runtime(&mut state).expect("runtime update should succeed");

        let callbacks = callbacks.borrow();
        let fixed_count = callbacks.iter().filter(|&&name| name == "fixed").count();
        assert_eq!(fixed_count, MAX_FIXED_UPDATES_PER_FRAME as usize);
        let physics_count = callbacks.iter().filter(|&&name| name == "physics").count();
        assert_eq!(physics_count, fixed_count);
        assert_eq!(callbacks.last(), Some(&"input-w"));
        assert!(
            callbacks
                .chunks_exact(2)
                .take(fixed_count)
                .all(|pair| pair == ["fixed", "physics"])
        );
    }

    #[test]
    fn controllable_character_callbacks_preserve_fixed_physics_and_animation_order() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(40))
            .expect("40 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: Some(Box::new(|engine, context, delta, input| {
                engine.on_fixed_update_with_input(context, delta, input)?;
                engine.callbacks.borrow_mut().push("physics-step");
                engine.callbacks.borrow_mut().push("overlap-events");
                Ok(())
            })),
            animation_update_hook: Some(Box::new(|engine, _delta| {
                engine.callbacks.borrow_mut().push("character-animation");
                Ok(())
            })),
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(now),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        update_runtime(&mut state).expect("combined runtime update should succeed");

        let callbacks = callbacks.borrow();
        let variable_index = callbacks
            .iter()
            .position(|&callback| callback == "variable")
            .expect("variable update should run");
        let fixed_callbacks = &callbacks[..variable_index];
        assert_eq!(fixed_callbacks.first(), Some(&"fixed"));
        assert_eq!(fixed_callbacks.len() % 3, 0);
        for group in fixed_callbacks.chunks_exact(3) {
            assert_eq!(group, ["fixed", "physics-step", "overlap-events"]);
        }
        assert_eq!(
            &callbacks[variable_index..],
            &["variable", "character-animation"]
        );
    }

    #[test]
    fn fixed_movement_failure_skips_physics_events_and_character_animation() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let now = Instant::now();
        let last_frame = now
            .checked_sub(Duration::from_millis(20))
            .expect("20 ms should fit before the current instant");
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: Some(Box::new(|engine, context, delta, input| {
                engine.on_fixed_update_with_input(context, delta, input)?;
                Err(ZyneError::Subsystem("movement failed".to_owned()))
            })),
            animation_update_hook: Some(Box::new(|engine, _delta| {
                engine.callbacks.borrow_mut().push("character-animation");
                Ok(())
            })),
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: Some(last_frame),
            next_frame: Some(now),
            accumulator: 0.0,
            fixed_delta: 0.01,
            frame_interval: Duration::from_millis(10),
            max_frame_delta: 0.1,
        };

        let result = update_runtime(&mut state);
        assert!(matches!(result, Err(ZyneError::Subsystem(_))));
        assert_eq!(*callbacks.borrow(), ["fixed"]);
    }

    #[test]
    fn character_animation_failure_prevents_render_extraction() {
        let callbacks = Rc::new(RefCell::new(Vec::new()));
        let context = EngineContext::new(EngineConfig::default())
            .expect("test engine configuration should be valid");
        let mut state = RuntimeState {
            engine: RecordingEngine {
                callbacks: Rc::clone(&callbacks),
            },
            context,
            bloom_settings: BloomSettings::default(),
            graphics: None,
            render_hook: None,
            fixed_update_hook: None,
            animation_update_hook: Some(Box::new(|engine, _delta| {
                engine.callbacks.borrow_mut().push("character-animation");
                Err(ZyneError::Subsystem("animation failed".to_owned()))
            })),
            events: EventQueue::new(),
            input: InputState::new(),
            started: true,
            suspended: false,
            failure: None,
            last_frame: None,
            next_frame: None,
            accumulator: 0.0,
            fixed_delta: 1.0,
            frame_interval: Duration::from_secs(1),
            max_frame_delta: 0.1,
        };

        let result = update_scene_animations_then_render(&mut state, 0.016, |state| {
            state
                .engine
                .callbacks
                .borrow_mut()
                .push("render-extraction");
            Ok(())
        });
        assert!(matches!(result, Err(ZyneError::Subsystem(_))));
        assert_eq!(*callbacks.borrow(), ["character-animation"]);
    }
}
