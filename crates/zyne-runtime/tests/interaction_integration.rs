use zyne_math::Transform3d;
use zyne_runtime::{
    InteractionCandidate, InteractionDispatchError, InteractionQuery, dispatch_interaction,
    select_interaction_target,
};
use zyne_scene::{Scene, SceneEntityId};

fn spawn_at(scene: &mut Scene, name: &str, position: [f32; 3]) -> SceneEntityId {
    let transform = Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
    scene.spawn_entity(name, transform).unwrap()
}

#[test]
fn public_contract_selects_nearest_candidate() {
    let mut scene = Scene::new("Public interaction").unwrap();
    let farther = spawn_at(&mut scene, "Farther", [4.0, 0.0, 0.0]);
    let nearer = spawn_at(&mut scene, "Nearer", [1.0, 0.0, 0.0]);
    let candidates = [
        InteractionCandidate::new(farther, true),
        InteractionCandidate::new(nearer, true),
    ];
    let query = InteractionQuery::new([0.0; 3], 5.0).unwrap();
    let target = select_interaction_target(&scene, query, &candidates).unwrap();
    assert_eq!(target.entity_id(), nearer);
    assert_eq!(target.distance(), 1.0);
}

#[test]
fn public_dispatch_revalidates_after_selection() {
    let mut scene = Scene::new("Stale public target").unwrap();
    let id = spawn_at(&mut scene, "Target", [1.0, 0.0, 0.0]);
    let candidates = [InteractionCandidate::new(id, true)];
    let query = InteractionQuery::new([0.0; 3], 5.0).unwrap();
    let target = select_interaction_target(&scene, query, &candidates).unwrap();
    assert!(scene.despawn_entity(target.entity_id()));
    let result = dispatch_interaction(&mut scene, target.entity_id(), |_, _| ());
    assert_eq!(result, Err(InteractionDispatchError::MissingTarget(id)));
}
