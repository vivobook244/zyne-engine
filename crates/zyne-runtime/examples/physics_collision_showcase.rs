//! Interactive Phase 6 collision and trigger showcase.
//!
//! Run with:
//! `cargo run -p zyne-runtime --example physics_collision_showcase`
//!
//! Arrow keys move relative to the camera's horizontal facing; Space and left Shift move vertically.
//! The mouse orbits the camera. Solid colliders block kinematic movement while
//! trigger colliders report overlap events without blocking movement.

use zyne_assets::{
    AssetCache, AssetMetadata, AssetRegistry, ImporterSettings, ProjectRelativePath, ResourceKind,
};
use zyne_core::ResourceId;
use zyne_graphics::{MeshData, MeshVertex};
use zyne_math::{Aabb3, Transform3d};
use zyne_physics::{OverlapEvent, OverlapKind, OverlapTransition};
use zyne_runtime::{
    Application, ApplicationConfig, Camera3d, Engine, EngineContext, InputState, KeyCode,
    OrbitCameraController, PhysicsWorld, Scene, SceneEngine, ScenePhysicsEngine, ZyneError,
    ZyneResult,
};
use zyne_scene::{Collider3d, ColliderKind, DirectionalLight, SceneEntityId};

struct PhysicsShowcaseEngine {
    camera_controller: OrbitCameraController,
    scene: Scene,
    asset_registry: AssetRegistry,
    mesh_cache: AssetCache<MeshData>,
    player_id: SceneEntityId,
    movement_physics: PhysicsWorld,
}

impl Engine for PhysicsShowcaseEngine {
    fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE collision showcase started");
        tracing::info!(
            "Arrow keys: camera-relative movement; Space and left Shift: move vertically"
        );
        tracing::info!("Mouse: orbit camera");
        tracing::info!("Blue = player, amber = trigger zone, red = solid contact target");
        tracing::info!("Solid colliders block movement; trigger zones never block movement");
        Ok(())
    }

    fn on_update(&mut self, _context: &EngineContext, _delta_seconds: f32) -> ZyneResult<()> {
        Ok(())
    }

    fn on_update_with_input(
        &mut self,
        _context: &EngineContext,
        _delta_seconds: f32,
        input: &InputState,
    ) -> ZyneResult<()> {
        self.camera_controller
            .update(input)
            .map(|_| ())
            .map_err(subsystem_error)
    }

    fn camera(&self, _context: &EngineContext, aspect_ratio: f32) -> Option<Camera3d> {
        self.camera_controller
            .camera_with_aspect_ratio(aspect_ratio)
            .ok()
    }

    fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE collision showcase stopped");
        Ok(())
    }
}

impl SceneEngine for PhysicsShowcaseEngine {
    fn scene(&self) -> &Scene {
        &self.scene
    }

    fn asset_registry(&self) -> &AssetRegistry {
        &self.asset_registry
    }

    fn mesh_cache(&self) -> &AssetCache<MeshData> {
        &self.mesh_cache
    }
}

impl ScenePhysicsEngine for PhysicsShowcaseEngine {
    fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    fn on_fixed_update_with_scene(
        &mut self,
        _context: &EngineContext,
        fixed_delta_seconds: f32,
        input: &InputState,
    ) -> ZyneResult<()> {
        let camera = self.camera_controller.camera().map_err(subsystem_error)?;
        let mut direction = camera_relative_horizontal_direction(
            &camera,
            HorizontalMovementInput {
                strafe: movement_axis(
                    input.is_key_pressed(KeyCode::ArrowLeft),
                    input.is_key_pressed(KeyCode::ArrowRight),
                ),
                advance: movement_axis(
                    input.is_key_pressed(KeyCode::ArrowDown),
                    input.is_key_pressed(KeyCode::ArrowUp),
                ),
            },
        );
        if input.is_key_pressed(KeyCode::Space) {
            direction[1] += 1.0;
        }
        if input.is_key_pressed(KeyCode::ShiftLeft) {
            direction[1] -= 1.0;
        }

        let length_squared = direction.iter().map(|value| value * value).sum::<f32>();
        if length_squared <= f32::EPSILON {
            return Ok(());
        }

        let inverse_length = length_squared.sqrt().recip();
        let current = self
            .scene
            .entity_transform(self.player_id)
            .ok_or_else(|| ZyneError::Subsystem("player entity no longer exists".to_owned()))?;
        let movement = 2.5 * fixed_delta_seconds;
        let desired_displacement = direction.map(|value| value * inverse_length * movement);
        let resolved_displacement = self
            .movement_physics
            .resolve_kinematic_motion(&self.scene, self.player_id, desired_displacement)
            .map_err(subsystem_error)?;
        let mut position = current.translation();
        for axis in 0..3 {
            position[axis] += resolved_displacement[axis];
        }
        position[0] = position[0].clamp(-4.5, 4.5);
        position[1] = position[1].clamp(-1.0, 3.0);
        position[2] = position[2].clamp(-3.0, 3.0);

        let updated = Transform3d::new(position, current.rotation(), current.scale())
            .map_err(subsystem_error)?;
        if !self.scene.set_entity_transform(self.player_id, updated) {
            return Err(ZyneError::Subsystem(
                "failed to update player transform".to_owned(),
            ));
        }
        Ok(())
    }

    fn on_physics_events(
        &mut self,
        _context: &EngineContext,
        events: &[OverlapEvent],
    ) -> ZyneResult<()> {
        for event in events {
            if event.pair().first() != self.player_id && event.pair().second() != self.player_id {
                continue;
            }
            if event.transition() == OverlapTransition::Stay {
                continue;
            }

            let interaction = match event.kind() {
                OverlapKind::Trigger => "trigger overlap",
                OverlapKind::SolidContact => "solid collision contact",
            };
            match event.transition() {
                OverlapTransition::Enter => {
                    tracing::info!(interaction, "player entered collision pair");
                }
                OverlapTransition::Exit => {
                    tracing::info!(interaction, "player exited collision pair");
                }
                OverlapTransition::Stay => {}
            }
        }
        Ok(())
    }
}

fn main() -> ZyneResult<()> {
    zyne_runtime::diagnostics::init_logging()?;
    let application = Application::new(ApplicationConfig::default())?;
    application.run_scene_with_physics(build_engine()?)
}

fn build_engine() -> ZyneResult<PhysicsShowcaseEngine> {
    let mut asset_registry = AssetRegistry::new();
    let mut mesh_cache = AssetCache::<MeshData>::new(ResourceKind::Mesh);

    let player_mesh = register_mesh(
        &mut asset_registry,
        &mut mesh_cache,
        "Player Blue Cube",
        "meshes/physics_showcase/player.mesh",
        [0.12, 0.42, 0.95],
    )?;
    let trigger_mesh = register_mesh(
        &mut asset_registry,
        &mut mesh_cache,
        "Trigger Amber Pad",
        "meshes/physics_showcase/trigger.mesh",
        [0.95, 0.52, 0.08],
    )?;
    let solid_mesh = register_mesh(
        &mut asset_registry,
        &mut mesh_cache,
        "Solid Red Cube",
        "meshes/physics_showcase/solid.mesh",
        [0.85, 0.12, 0.10],
    )?;
    let floor_mesh = register_mesh(
        &mut asset_registry,
        &mut mesh_cache,
        "Solid Ground",
        "meshes/physics_showcase/floor.mesh",
        [0.22, 0.28, 0.34],
    )?;

    let mut scene = Scene::new("ZYNE Physics Collision Showcase").map_err(subsystem_error)?;
    let collider_bounds = Aabb3::new([-0.5; 3], [0.5; 3]).map_err(subsystem_error)?;

    let player_id = spawn_collidable(
        &mut scene,
        "Player",
        player_mesh,
        Transform3d::new([-3.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.8; 3])
            .map_err(subsystem_error)?,
        Collider3d::new(collider_bounds, ColliderKind::Solid),
    )?;
    spawn_collidable(
        &mut scene,
        "Trigger Zone",
        trigger_mesh,
        Transform3d::new([0.0, -0.35, 0.0], [0.0, 0.0, 0.0, 1.0], [2.5, 0.25, 2.5])
            .map_err(subsystem_error)?,
        Collider3d::new(collider_bounds, ColliderKind::Trigger),
    )?;
    spawn_collidable(
        &mut scene,
        "Solid Contact Target",
        solid_mesh,
        Transform3d::new([3.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.2; 3])
            .map_err(subsystem_error)?,
        Collider3d::new(collider_bounds, ColliderKind::Solid),
    )?;
    spawn_collidable(
        &mut scene,
        "Solid Ground",
        floor_mesh,
        Transform3d::new([0.0, -0.65, 0.0], [0.0, 0.0, 0.0, 1.0], [10.0, 0.5, 8.0])
            .map_err(subsystem_error)?,
        Collider3d::new(collider_bounds, ColliderKind::Solid),
    )?;

    let light = scene
        .spawn_entity("Showcase Directional Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    let directional = DirectionalLight::new([0.35, -0.8, -0.55], [1.0, 0.96, 0.88], 2.0)
        .map_err(subsystem_error)?;
    scene.set_entity_directional_light(light, Some(directional));

    let camera_controller =
        OrbitCameraController::new([0.0, 0.0, 0.0], 9.0, 16.0 / 9.0).map_err(subsystem_error)?;

    Ok(PhysicsShowcaseEngine {
        camera_controller,
        scene,
        asset_registry,
        mesh_cache,
        player_id,
        movement_physics: PhysicsWorld::new(),
    })
}

/// Converts arrow-key input into a horizontal direction relative to the camera.
///
/// The camera's forward vector is projected onto the X/Z plane, then its
/// perpendicular right vector is used for strafing. Camera pitch therefore
/// does not make horizontal movement climb or descend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HorizontalMovementInput {
    strafe: MovementAxis,
    advance: MovementAxis,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MovementAxis {
    Negative,
    #[default]
    Neutral,
    Positive,
}

impl MovementAxis {
    fn value(self) -> f32 {
        match self {
            Self::Negative => -1.0,
            Self::Neutral => 0.0,
            Self::Positive => 1.0,
        }
    }
}

fn movement_axis(negative: bool, positive: bool) -> MovementAxis {
    match (negative, positive) {
        (true, false) => MovementAxis::Negative,
        (false, true) => MovementAxis::Positive,
        _ => MovementAxis::Neutral,
    }
}

fn camera_relative_horizontal_direction(
    camera: &Camera3d,
    input: HorizontalMovementInput,
) -> [f32; 3] {
    let position = camera.position();
    let target = camera.target();
    let forward_x = target[0] - position[0];
    let forward_z = target[2] - position[2];
    let forward_length = forward_x.hypot(forward_z);
    if !forward_length.is_finite() || forward_length <= f32::EPSILON {
        return [0.0; 3];
    }

    let forward_x = forward_x / forward_length;
    let forward_z = forward_z / forward_length;
    let right_x = -forward_z;
    let right_z = forward_x;

    let strafe = input.strafe.value();
    let advance = input.advance.value();
    [
        right_x * strafe + forward_x * advance,
        0.0,
        right_z * strafe + forward_z * advance,
    ]
}

#[cfg(test)]
mod movement_tests {
    use super::{HorizontalMovementInput, MovementAxis, camera_relative_horizontal_direction};
    use zyne_math::Camera3d;

    fn camera(position: [f32; 3]) -> Camera3d {
        Camera3d::new(
            position,
            [0.0; 3],
            [0.0, 1.0, 0.0],
            55.0_f32.to_radians(),
            16.0 / 9.0,
            0.1,
            100.0,
        )
        .expect("test camera should be valid")
    }

    #[test]
    fn arrow_keys_follow_camera_orientation() {
        let first_view = camera([0.0, 2.0, 5.0]);
        let left_in_first_view = camera_relative_horizontal_direction(
            &first_view,
            HorizontalMovementInput {
                strafe: MovementAxis::Negative,
                ..HorizontalMovementInput::default()
            },
        );
        assert!(left_in_first_view[0] < -0.99);
        assert!(left_in_first_view[2].abs() < 1.0e-5);

        let rotated_view = camera([5.0, 2.0, 0.0]);
        let left_in_rotated_view = camera_relative_horizontal_direction(
            &rotated_view,
            HorizontalMovementInput {
                strafe: MovementAxis::Negative,
                ..HorizontalMovementInput::default()
            },
        );
        assert!(left_in_rotated_view[0].abs() < 1.0e-5);
        assert!(left_in_rotated_view[2] > 0.99);
    }

    #[test]
    fn diagonal_camera_relative_movement_is_normalized_by_the_caller() {
        let view = camera([0.0, 2.0, 5.0]);
        let diagonal = camera_relative_horizontal_direction(
            &view,
            HorizontalMovementInput {
                strafe: MovementAxis::Positive,
                advance: MovementAxis::Positive,
                ..HorizontalMovementInput::default()
            },
        );
        assert!((diagonal[0] - 1.0).abs() < 1.0e-5);
        assert!((diagonal[2] + 1.0).abs() < 1.0e-5);
    }
}

fn spawn_collidable(
    scene: &mut Scene,
    name: &str,
    mesh_id: ResourceId,
    transform: Transform3d,
    collider: Collider3d,
) -> ZyneResult<SceneEntityId> {
    let entity_id = scene
        .spawn_entity(name, transform)
        .map_err(subsystem_error)?;
    scene
        .set_entity_asset_references(entity_id, &[mesh_id])
        .map_err(subsystem_error)?;
    if !scene.set_entity_collider(entity_id, Some(collider)) {
        return Err(ZyneError::Subsystem(format!(
            "failed to attach collider to {name}"
        )));
    }
    Ok(entity_id)
}

fn register_mesh(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
    name: &str,
    source_path: &str,
    color: [f32; 3],
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    let metadata = AssetMetadata::new(
        id,
        name,
        ResourceKind::Mesh,
        ProjectRelativePath::new(source_path).map_err(subsystem_error)?,
        ImporterSettings::new("zyne-physics-showcase", 1).map_err(subsystem_error)?,
    )
    .map_err(subsystem_error)?;
    registry.register(metadata).map_err(subsystem_error)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, cube_mesh(color)?)
        .map_err(subsystem_error)?;
    Ok(id)
}

fn cube_mesh(color: [f32; 3]) -> ZyneResult<MeshData> {
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        (
            [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ],
            [0.0, 0.0, 1.0],
        ),
        (
            [
                [0.5, -0.5, -0.5],
                [-0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [0.5, 0.5, -0.5],
            ],
            [0.0, 0.0, -1.0],
        ),
        (
            [
                [0.5, -0.5, 0.5],
                [0.5, -0.5, -0.5],
                [0.5, 0.5, -0.5],
                [0.5, 0.5, 0.5],
            ],
            [1.0, 0.0, 0.0],
        ),
        (
            [
                [-0.5, -0.5, -0.5],
                [-0.5, -0.5, 0.5],
                [-0.5, 0.5, 0.5],
                [-0.5, 0.5, -0.5],
            ],
            [-1.0, 0.0, 0.0],
        ),
        (
            [
                [-0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                [0.5, 0.5, -0.5],
                [-0.5, 0.5, -0.5],
            ],
            [0.0, 1.0, 0.0],
        ),
        (
            [
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [0.5, -0.5, 0.5],
                [-0.5, -0.5, 0.5],
            ],
            [0.0, -1.0, 0.0],
        ),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    for (face_index, (positions, normal)) in faces.into_iter().enumerate() {
        let base = u32::try_from(face_index * 4).map_err(subsystem_error)?;
        for (position, uv) in positions.into_iter().zip(uvs) {
            vertices.push(MeshVertex::new(position, color, uv, normal));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshData::new(vertices, indices).map_err(subsystem_error)
}

fn subsystem_error(error: impl std::fmt::Display) -> ZyneError {
    ZyneError::Subsystem(error.to_string())
}
