//! End-to-end acceptance of a real on-disk glTF animation through runtime pose and palette resolution.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zyne_assets::import_gltf;
use zyne_core::ResourceId;
use zyne_runtime::{
    ImportedModelInstanceBinding, ImportedModelNodeBinding, ImportedModelPose,
};
use zyne_scene::SceneEntityId;

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct FixtureFile(PathBuf);

impl FixtureFile {
    fn new() -> Self {
        let sequence = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "zyne-animated-gltf-{}-{sequence}.gltf",
            std::process::id()
        ));
        fs::write(&path, include_str!("fixtures/animated_triangle.gltf"))
            .expect("animated glTF fixture should be written");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for FixtureFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn imports_and_evaluates_a_skinned_animated_gltf_into_a_joint_palette() {
    let fixture = FixtureFile::new();
    let imported = import_gltf(fixture.path()).expect("real glTF fixture should import");

    assert_eq!(imported.meshes.len(), 1);
    assert_eq!(imported.nodes.len(), 2);
    assert_eq!(imported.skins.len(), 1);
    assert_eq!(imported.animations.len(), 1);
    assert_eq!(imported.animations[0].name.as_deref(), Some("MoveJoint"));
    assert_eq!(imported.nodes[0].mesh_index, Some(0));
    assert_eq!(imported.nodes[0].skin_index, Some(0));
    assert_eq!(imported.nodes[1].parent_index, Some(0));
    assert_eq!(imported.skins[0].joints, [1]);

    let primitive = &imported.meshes[0].primitives[0];
    assert_eq!(primitive.positions.len(), 3);
    assert!(primitive.joint_indices.is_some());
    assert!(primitive.joint_weights.is_some());

    let pose = ImportedModelPose::evaluate_from_bind_pose(
        &imported,
        &imported.animations[0],
        1.0,
    )
    .expect("the imported animation should evaluate at its final key");

    let entity_id = SceneEntityId::new();
    let binding = ImportedModelInstanceBinding::new(
        entity_id,
        ResourceId::new(),
        vec![ImportedModelNodeBinding::new(
            0,
            0,
            Some(0),
            vec![ResourceId::new()],
        )],
    );
    let draws = binding
        .resolve_primitive_draws(&imported, &pose)
        .expect("the evaluated imported model should resolve into a draw");

    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].entity_id(), entity_id);
    assert_eq!(draws[0].source_node_index(), 0);
    assert_eq!(draws[0].source_skin_index(), Some(0));
    let palette = draws[0]
        .joint_palette()
        .expect("the skinned draw should own a joint palette");
    assert_eq!(palette.len(), 1);
    assert!((palette[0][3][1] - 0.5).abs() < 1.0e-5);
}
