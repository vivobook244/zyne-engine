//! End-to-end acceptance of a real on-disk glTF animation through runtime pose and palette resolution.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zyne_assets::import_gltf;
use zyne_core::ResourceId;
use zyne_runtime::{ImportedModelInstanceBinding, ImportedModelNodeBinding, ImportedModelPose};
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
fn imported_animation_produces_independent_instance_joint_palettes() {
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

    let bind_pose =
        ImportedModelPose::evaluate_from_bind_pose(&imported, &imported.animations[0], 0.0)
            .expect("the imported animation should evaluate at its first key");
    let animated_pose =
        ImportedModelPose::evaluate_from_bind_pose(&imported, &imported.animations[0], 1.0)
            .expect("the imported animation should evaluate at its final key");

    let create_binding = || {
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
        (entity_id, binding)
    };
    let (bind_entity_id, bind_binding) = create_binding();
    let (animated_entity_id, animated_binding) = create_binding();

    let bind_draws = bind_binding
        .resolve_primitive_draws(&imported, &bind_pose)
        .expect("the first instance should resolve its bind pose");
    let animated_draws = animated_binding
        .resolve_primitive_draws(&imported, &animated_pose)
        .expect("the second instance should resolve its animated pose");

    assert_eq!(bind_draws.len(), 1);
    assert_eq!(animated_draws.len(), 1);
    assert_eq!(bind_draws[0].entity_id(), bind_entity_id);
    assert_eq!(animated_draws[0].entity_id(), animated_entity_id);
    assert_eq!(animated_draws[0].source_node_index(), 0);
    assert_eq!(animated_draws[0].source_skin_index(), Some(0));

    let bind_palette = bind_draws[0]
        .joint_palette()
        .expect("the bind-pose draw should own a joint palette");
    let animated_palette = animated_draws[0]
        .joint_palette()
        .expect("the animated draw should own a joint palette");
    assert_eq!(bind_palette.len(), 1);
    assert_eq!(animated_palette.len(), 1);
    assert!(bind_palette[0][3][1].abs() < 1.0e-5);
    assert!((animated_palette[0][3][1] - 0.5).abs() < 1.0e-5);
}

#[test]
#[ignore = "requires a headless GPU adapter; run explicitly on a GPU host"]
#[allow(clippy::too_many_lines)]
fn headless_animated_gltf_instances_render_independent_poses_to_pixels() {
    use zyne_graphics::{HeadlessGraphicsContext, JointPalette, LightingData, MeshRenderBatch};
    use zyne_runtime::{Camera3d, imported_primitive_to_mesh_data};

    const WIDTH: u32 = 128;
    const HEIGHT: u32 = 128;

    let fixture = FixtureFile::new();
    let imported = import_gltf(fixture.path()).expect("real glTF fixture should import");
    let primitive = &imported.meshes[0].primitives[0];
    let mesh_data =
        imported_primitive_to_mesh_data(primitive).expect("imported primitive should convert");

    let bind_pose =
        ImportedModelPose::evaluate_from_bind_pose(&imported, &imported.animations[0], 0.0)
            .expect("bind pose should evaluate");
    let animated_pose =
        ImportedModelPose::evaluate_from_bind_pose(&imported, &imported.animations[0], 1.0)
            .expect("animated pose should evaluate");

    let create_binding = || {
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
        (entity_id, binding)
    };
    let (_, bind_binding) = create_binding();
    let (_, animated_binding) = create_binding();
    let bind_draw = bind_binding
        .resolve_primitive_draws(&imported, &bind_pose)
        .expect("bind-pose primitive should resolve")
        .remove(0);
    let animated_draw = animated_binding
        .resolve_primitive_draws(&imported, &animated_pose)
        .expect("animated primitive should resolve")
        .remove(0);

    let bind_palette = JointPalette::new(
        bind_draw
            .joint_palette()
            .expect("bind draw should contain a skin palette"),
    )
    .expect("bind skin palette should be GPU-valid");
    let animated_palette = JointPalette::new(
        animated_draw
            .joint_palette()
            .expect("animated draw should contain a skin palette"),
    )
    .expect("animated skin palette should be GPU-valid");

    let mut bind_matrix = *bind_draw.node_global_transform();
    bind_matrix[3][0] = -0.65;
    let mut animated_matrix = *animated_draw.node_global_transform();
    animated_matrix[3][0] = 0.65;
    let bind_matrices = [bind_matrix];
    let animated_matrices = [animated_matrix];

    let mut graphics =
        HeadlessGraphicsContext::new(WIDTH, HEIGHT).expect("headless GPU should initialize");
    println!(
        "ZYNE animated glTF GPU adapter: {:?}",
        graphics.adapter().get_info()
    );
    let gpu_mesh = graphics
        .create_mesh(&mesh_data)
        .expect("imported glTF primitive should upload");

    let batches = [
        MeshRenderBatch::with_matrices(&gpu_mesh, &bind_matrices).with_joint_palette(&bind_palette),
        MeshRenderBatch::with_matrices(&gpu_mesh, &animated_matrices)
            .with_joint_palette(&animated_palette),
    ];
    let camera = Camera3d::new(
        [0.0, 0.5, 3.0],
        [0.0, 0.5, 0.0],
        [0.0, 1.0, 0.0],
        45.0_f32.to_radians(),
        1.0,
        0.1,
        100.0,
    )
    .expect("acceptance camera should be valid");
    let pixels = graphics
        .render_and_read_pixels(
            Some(&camera),
            &batches,
            &LightingData::with_ambient([1.0; 3]),
        )
        .expect("production scene passes should render and read back");

    let bounds_for_half = |x_range: std::ops::Range<usize>| {
        let mut min_y = HEIGHT as usize;
        let mut max_y = 0_usize;
        let mut covered = 0_usize;
        for y in 0..HEIGHT as usize {
            for x in x_range.clone() {
                let offset = (y * WIDTH as usize + x) * 4;
                let pixel = &pixels[offset..offset + 3];
                // The production scene clear color is approximately [14, 17, 22].
                if pixel[0].abs_diff(14) + pixel[1].abs_diff(17) + pixel[2].abs_diff(22) > 28 {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    covered += 1;
                }
            }
        }
        (min_y, max_y, covered)
    };

    let bind_bounds = bounds_for_half(0..WIDTH as usize / 2);
    let animated_bounds = bounds_for_half(WIDTH as usize / 2..WIDTH as usize);
    assert!(
        bind_bounds.2 > 20,
        "bind-pose glTF instance should cover pixels, got {bind_bounds:?}"
    );
    assert!(
        animated_bounds.2 > 20,
        "animated glTF instance should cover pixels, got {animated_bounds:?}"
    );
    assert!(
        animated_bounds.0 + 8 < bind_bounds.0,
        "the animated instance should visibly move upward independently: bind={bind_bounds:?}, animated={animated_bounds:?}"
    );
}
