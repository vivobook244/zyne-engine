use zyne_core::{ButtonState, InputEvent, InputState, KeyCode};
use zyne_math::{Aabb3, Transform3d};
use zyne_physics::{Collider3d, ColliderKind, PhysicsWorld};
use zyne_runtime::{
    CameraModeConfig, CharacterMovementController, CharacterMovementFrame,
    FirstPersonCameraController, InteractionCandidate, InteractionQuery,
    OverShoulderCameraController, ThirdPersonCameraController, ThirdPersonCameraMode,
    dispatch_interaction, select_interaction_target,
};
use zyne_scene::Scene;

const ASPECT_RATIO: f32 = 16.0 / 9.0;

fn spawn_character(scene: &mut Scene) -> zyne_scene::SceneEntityId {
    let character = scene
        .spawn_entity(
            "Character",
            Transform3d::new([0.0, 0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
        )
        .unwrap();
    scene.set_entity_collider(
        character,
        Some(Collider3d::new(
            Aabb3::new([-0.4, -0.5, -0.4], [0.4, 0.5, 0.4]).unwrap(),
            ColliderKind::Solid,
        )),
    );
    character
}

fn spawn_floor(scene: &mut Scene) {
    let floor = scene
        .spawn_entity(
            "Floor",
            Transform3d::new([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
        )
        .unwrap();
    scene.set_entity_collider(
        floor,
        Some(Collider3d::new(
            Aabb3::new([-10.0, -0.5, -10.0], [10.0, 0.5, 10.0]).unwrap(),
            ColliderKind::Solid,
        )),
    );
}

fn spawn_wall(scene: &mut Scene, name: &str, z: f32) -> zyne_scene::SceneEntityId {
    let wall = scene
        .spawn_entity(
            name,
            Transform3d::new([0.0, 1.4, z], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
        )
        .unwrap();
    scene.set_entity_collider(
        wall,
        Some(Collider3d::new(
            Aabb3::new([-2.0, -2.0, -0.1], [2.0, 2.0, 0.1]).unwrap(),
            ColliderKind::Solid,
        )),
    );
    wall
}

#[test]
fn camera_relative_movement_follow_and_interaction_share_live_world_position() {
    let mut scene = Scene::new("Phase 8 integrated movement and interaction").unwrap();
    let character = spawn_character(&mut scene);
    spawn_floor(&mut scene);
    let obstacle = scene
        .spawn_entity(
            "Interactable obstacle",
            Transform3d::new([0.0, 0.5, -2.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
        )
        .unwrap();

    let mut first_person = FirstPersonCameraController::new([0.0, 0.5, 0.0], ASPECT_RATIO).unwrap();
    first_person.set_yaw(0.35);
    let (forward, right) = (
        first_person.movement_forward(),
        first_person.movement_right(),
    );
    let mut input = InputState::new();
    input.process_event(InputEvent::Key {
        code: KeyCode::W,
        state: ButtonState::Pressed,
        repeat: false,
    });

    let mut movement = CharacterMovementController::new();
    movement
        .update(
            &mut scene,
            &PhysicsWorld::new(),
            character,
            CharacterMovementFrame::new(&input, forward, right, 0.1),
        )
        .unwrap();

    let character_position = scene
        .entity_transform(character)
        .expect("character remains live")
        .translation();
    assert!(character_position[0] < 0.0);
    assert!(character_position[2] < 0.0);

    let mut follow = ThirdPersonCameraController::new(character_position, ASPECT_RATIO).unwrap();
    let camera = follow
        .update_follow_with_obstruction(character_position, 1.0 / 60.0, &scene, character)
        .unwrap();
    assert!(
        camera
            .position()
            .iter()
            .all(|component| component.is_finite())
    );

    let query = InteractionQuery::new(character_position, 3.0).unwrap();
    let candidates = [InteractionCandidate::new(obstacle, true)];
    let selected = select_interaction_target(&scene, query, &candidates)
        .expect("the nearby obstacle should be selected");
    assert_eq!(selected.entity_id(), obstacle);
    assert!(selected.distance() <= 3.0);

    let removed = dispatch_interaction(&mut scene, selected.entity_id(), |scene, entity| {
        scene.despawn_entity(entity)
    })
    .unwrap();
    assert!(removed);
    assert!(!scene.contains_entity(obstacle));
    assert_eq!(select_interaction_target(&scene, query, &candidates), None);
}

#[test]
fn third_person_and_ots_aim_keep_obstruction_recovery_in_the_same_scene() {
    let mut scene = Scene::new("Phase 8 integrated camera obstruction").unwrap();
    let character = scene
        .spawn_entity("Character", Transform3d::identity())
        .unwrap();

    let third_person_wall = spawn_wall(&mut scene, "Third-person wall", 1.8);
    let mut third_person = ThirdPersonCameraController::new([0.0; 3], ASPECT_RATIO).unwrap();
    let clear_distance = third_person.distance();
    third_person
        .update_follow_with_obstruction([0.0; 3], 1.0 / 60.0, &scene, character)
        .unwrap();
    let third_person_obstructed_distance = third_person.resolved_distance();
    assert!(third_person_obstructed_distance < clear_distance);

    assert!(scene.set_entity_collider(third_person_wall, None));
    third_person
        .update_follow_with_obstruction([0.0; 3], 1.0 / 60.0, &scene, character)
        .unwrap();
    assert!(third_person.resolved_distance() > third_person_obstructed_distance);

    let ots_wall = spawn_wall(&mut scene, "OTS wall", -1.8);
    let mut ots = OverShoulderCameraController::new([0.0; 3], ASPECT_RATIO).unwrap();
    ots.request_mode(ThirdPersonCameraMode::Aim, CameraModeConfig::default())
        .unwrap();
    let aim_camera = ots
        .update_with_obstruction(
            &InputState::new(),
            [0.0; 3],
            0.0,
            1.0 / 60.0,
            &scene,
            character,
        )
        .unwrap();
    assert_eq!(ots.mode_state().target_mode(), ThirdPersonCameraMode::Aim);
    assert!(
        aim_camera
            .position()
            .iter()
            .all(|component| component.is_finite())
    );
    let ots_obstructed_distance = ots.resolved_distance();
    assert!(ots_obstructed_distance < ots.distance());

    assert!(scene.set_entity_collider(ots_wall, None));
    ots.update_with_obstruction(
        &InputState::new(),
        [0.0; 3],
        0.0,
        1.0 / 60.0,
        &scene,
        character,
    )
    .unwrap();
    assert!(ots.resolved_distance() > ots_obstructed_distance);
}
