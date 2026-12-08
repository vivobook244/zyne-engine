use std::path::PathBuf;

use zyne_assets::import_gltf;
use zyne_runtime::ImportedModelPose;

fn poses_differ(
    left: &[[[f32; 4]; 4]],
    right: &[[[f32; 4]; 4]],
) -> bool {
    left.iter().zip(right).any(|(left_node, right_node)| {
        left_node
            .iter()
            .flatten()
            .zip(right_node.iter().flatten())
            .any(|(left, right)| (left - right).abs() > 1.0e-4)
    })
}

fn assert_finite_pose(pose: &ImportedModelPose) {
    assert!(
        pose.local_transforms()
            .iter()
            .flatten()
            .flatten()
            .all(|value| value.is_finite()),
        "evaluated Fox pose must contain only finite matrix values"
    );
}

#[test]
fn bundled_fox_glb_imports_and_evaluates_all_animation_cycles() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/showcase/fox/Fox.glb");
    let imported = import_gltf(&path).expect("bundled Fox GLB should import");

    let animation_names = imported
        .animations
        .iter()
        .map(|animation| animation.name.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(animation_names, [Some("Survey"), Some("Walk"), Some("Run")]);
    assert_eq!(imported.skins.len(), 1);
    assert_eq!(imported.images.len(), 1);

    let skinned_node = imported
        .nodes
        .iter()
        .find(|node| node.mesh_index.is_some())
        .expect("Fox should contain a mesh-bearing node");
    assert_eq!(skinned_node.skin_index, Some(0));
    let mesh = imported
        .meshes
        .iter()
        .find(|mesh| Some(mesh.index) == skinned_node.mesh_index)
        .expect("Fox mesh should be present");
    assert!(
        mesh.primitives.iter().all(|primitive| {
            primitive.joint_indices.is_some() && primitive.joint_weights.is_some()
        }),
        "Fox primitives should retain their skin influences"
    );

    for animation in &imported.animations {
        let duration = animation
            .channels
            .iter()
            .flat_map(|channel| channel.key_times.iter().copied())
            .fold(0.0_f32, f32::max);
        assert!(duration > 0.0, "animation should have a positive duration");

        let initial = ImportedModelPose::evaluate_from_bind_pose(&imported, animation, 0.0)
            .expect("Fox initial pose should evaluate");
        let middle =
            ImportedModelPose::evaluate_from_bind_pose(&imported, animation, duration * 0.5)
                .expect("Fox middle pose should evaluate");
        let final_pose = ImportedModelPose::evaluate_from_bind_pose(&imported, animation, duration)
            .expect("Fox final pose should evaluate");

        assert_finite_pose(&initial);
        assert_finite_pose(&middle);
        assert_finite_pose(&final_pose);
        assert!(
            poses_differ(initial.local_transforms(), middle.local_transforms())
                || poses_differ(initial.local_transforms(), final_pose.local_transforms()),
            "animation {:?} should produce a pose different from its initial sample",
            animation.name
        );
    }
}
