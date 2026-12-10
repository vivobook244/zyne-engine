//! Fixed-tick scene physics integration contracts for applications.

use zyne_core::{EngineContext, InputState, ZyneResult};
use zyne_physics::OverlapEvent;
use zyne_scene::Scene;

use crate::SceneEngine;

/// Scene engine contract that opts into runtime-managed collision detection.
///
/// The runtime owns the physics world and advances it once after each successful
/// fixed-update callback. The scene remains owned by the game engine; this trait
/// exposes the mutable scene only to the engine's own fixed-update and
/// overlap-event callbacks.
pub trait ScenePhysicsEngine: SceneEngine {
    /// Returns the mutable scene owned by this engine.
    fn scene_mut(&mut self) -> &mut Scene;

    /// Updates gameplay state before the runtime evaluates collider overlaps.
    ///
    /// Override this method when fixed-tick gameplay logic needs to mutate the
    /// scene. The default preserves the ordinary Engine fixed-update callback
    /// contract.
    ///
    /// # Errors
    ///
    /// Returns an error when the fixed update cannot complete.
    fn on_fixed_update_with_scene(
        &mut self,
        context: &EngineContext,
        fixed_delta_seconds: f32,
        input: &InputState,
    ) -> ZyneResult<()> {
        self.on_fixed_update_with_input(context, fixed_delta_seconds, input)
    }

    /// Receives the transitions produced by the physics step immediately
    /// following `on_fixed_update_with_scene`.
    ///
    /// Event handling occurs after overlap state has been updated. Scene
    /// mutations made here are observed by the next fixed physics step.
    ///
    /// # Errors
    ///
    /// Returns an error when collision-event handling cannot complete.
    fn on_physics_events(
        &mut self,
        _context: &EngineContext,
        _events: &[OverlapEvent],
    ) -> ZyneResult<()> {
        Ok(())
    }
}

/// Combined runtime contract for fixed-tick scene physics and character animation.
///
/// Implementing both parent traits opts an engine into the combined application
/// lifecycle: its fixed-update callback applies movement and records the matching
/// `CharacterMovementSnapshot` values; physics overlap detection runs immediately
/// afterward; character animation consumes those snapshots after the variable update.
pub trait SceneControllableCharacterEngine:
    ScenePhysicsEngine + crate::SceneCharacterAnimationEngine
{
}

impl<T> SceneControllableCharacterEngine for T where
    T: ScenePhysicsEngine + crate::SceneCharacterAnimationEngine
{
}
