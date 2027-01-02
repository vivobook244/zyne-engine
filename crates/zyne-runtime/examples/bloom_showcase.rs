use std::path::Path;

use zyne_assets::{
    AssetCache, AssetMetadata, AssetRegistry, BlinnPhongMaterial, ImportedPrimitive,
    ImporterSettings, ProjectRelativePath, ResourceKind, TextureData, import_gltf,
};
use zyne_core::ResourceId;
use zyne_graphics::{MeshData, MeshVertex};
use zyne_runtime::{
    Application, ApplicationConfig, BloomSettings, Camera3d, Engine, EngineContext, InputState,
    OrbitCameraController, Scene, SceneEngine, SceneMaterialEngine, SceneTextureEngine,
    Transform3d, ZyneError, ZyneResult, imported_primitive_to_mesh_data,
};
use zyne_scene::{DirectionalLight, PointLight};

struct BloomShowcaseEngine {
    camera_controller: OrbitCameraController,
    scene: Scene,
    asset_registry: AssetRegistry,
    mesh_cache: AssetCache<MeshData>,
    material_cache: AssetCache<BlinnPhongMaterial>,
    texture_cache: AssetCache<TextureData>,
    exposure_ev: f32,
    elapsed_seconds: f32,
    crystal_entities: Vec<zyne_runtime::SceneEntityId>,
    flame_entities: Vec<zyne_runtime::SceneEntityId>,
}

impl Engine for BloomShowcaseEngine {
    fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE Bloom environment showcase started");
        tracing::info!("Mouse: right-drag to orbit; scroll to zoom");
        tracing::info!(
            "Scene: imported CC0 crystal cluster and campfire models with emissive-only luminous parts"
        );
        tracing::info!("Exposure: Arrow Up/Down adjusts by 0.5 EV; Digit0 resets");
        Ok(())
    }

    #[allow(clippy::cast_precision_loss)]
    fn on_update(&mut self, _context: &EngineContext, delta_seconds: f32) -> ZyneResult<()> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Ok(());
        }
        self.elapsed_seconds += delta_seconds.min(0.1);
        let t = self.elapsed_seconds;

        // The crystal cluster breathes slowly; individual imported mesh parts
        // retain their original positions and proportions.
        for (index, entity_id) in self.crystal_entities.iter().copied().enumerate() {
            let Some(base) = self.scene.entity_transform(entity_id) else {
                continue;
            };
            let phase = t * 1.35 + index as f32 * 0.7;
            let pulse = 1.0 + 0.035 * phase.sin();
            let yaw = 0.035 * (t * 0.55 + index as f32).sin();
            let half = yaw * 0.5;
            let _ = self.scene.set_entity_transform(
                entity_id,
                Transform3d::new(
                    base.translation(),
                    [0.0, half.sin(), 0.0, half.cos()],
                    [1.05 * pulse; 3],
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?,
            );
        }

        // Each flame sub-mesh flickers independently in height, width and lean.
        // This is intentionally low-cost CPU animation for the showcase scene.
        for (index, entity_id) in self.flame_entities.iter().copied().enumerate() {
            let Some(base) = self.scene.entity_transform(entity_id) else {
                continue;
            };
            let phase = t * (7.0 + index as f32 * 0.37) + index as f32 * 1.91;
            let height = 1.0 + 0.12 * phase.sin() + 0.045 * (phase * 2.13).sin();
            let width = 1.0 + 0.075 * (phase * 1.31).cos();
            let lean = 0.075 * phase.sin();
            let half = lean * 0.5;
            let _ = self.scene.set_entity_transform(
                entity_id,
                Transform3d::new(
                    base.translation(),
                    [0.0, 0.0, half.sin(), half.cos()],
                    [1.25 * width, 1.25 * height, 1.25 * width],
                )
                .map_err(|error| ZyneError::Subsystem(error.to_string()))?,
            );
        }
        Ok(())
    }

    fn on_update_with_input(
        &mut self,
        _context: &EngineContext,
        _delta_seconds: f32,
        input: &InputState,
    ) -> ZyneResult<()> {
        if input.just_key_pressed(zyne_runtime::KeyCode::ArrowUp) {
            self.exposure_ev = (self.exposure_ev + 0.5).min(4.0);
            tracing::info!(exposure_ev = self.exposure_ev, "showcase exposure changed");
        } else if input.just_key_pressed(zyne_runtime::KeyCode::ArrowDown) {
            self.exposure_ev = (self.exposure_ev - 0.5).max(-4.0);
            tracing::info!(exposure_ev = self.exposure_ev, "showcase exposure changed");
        } else if input.just_key_pressed(zyne_runtime::KeyCode::Digit0) {
            self.exposure_ev = 0.0;
            tracing::info!(exposure_ev = self.exposure_ev, "showcase exposure reset");
        }

        self.camera_controller
            .update(input)
            .map(|_| ())
            .map_err(|error| ZyneError::Subsystem(error.to_string()))
    }

    fn presentation_exposure_ev(&self) -> Option<f32> {
        Some(self.exposure_ev)
    }

    fn camera(&self, _context: &EngineContext, aspect_ratio: f32) -> Option<Camera3d> {
        self.camera_controller
            .camera_with_aspect_ratio(aspect_ratio)
            .ok()
    }

    fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE Bloom environment showcase stopped");
        Ok(())
    }
}

impl SceneEngine for BloomShowcaseEngine {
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
impl SceneMaterialEngine for BloomShowcaseEngine {
    fn material_cache(&self) -> &AssetCache<BlinnPhongMaterial> {
        &self.material_cache
    }
}
impl SceneTextureEngine for BloomShowcaseEngine {
    fn texture_cache(&self) -> &AssetCache<TextureData> {
        &self.texture_cache
    }
}

#[allow(clippy::too_many_lines)]
fn main() -> ZyneResult<()> {
    zyne_runtime::diagnostics::init_logging()?;
    let bloom = BloomSettings::new(true, 0.8, 1.15)
        .map_err(|error| ZyneError::Subsystem(error.to_string()))?;
    Application::new(ApplicationConfig::default())?
        .with_bloom_settings(bloom)
        .run_scene_with_textures(build_engine()?)
}

struct Assets {
    registry: AssetRegistry,
    meshes: AssetCache<MeshData>,
    materials: AssetCache<BlinnPhongMaterial>,
    textures: AssetCache<TextureData>,
    cube: ResourceId,
    crystal_meshes: Vec<(ResourceId, String)>,
    campfire_parts: Vec<(ResourceId, String, bool)>,
    cylinder: ResourceId,
    stone: ResourceId,
    wood: ResourceId,
    blue_emission: ResourceId,
    amber_emission: ResourceId,
}

fn build_engine() -> ZyneResult<BloomShowcaseEngine> {
    let assets = build_assets()?;
    let (scene, crystal_entities, flame_entities) = build_scene(&assets)?;
    let camera =
        OrbitCameraController::new([0.0, 0.8, 0.0], 11.5, 16.0 / 9.0).map_err(subsystem_error)?;
    Ok(BloomShowcaseEngine {
        camera_controller: camera,
        scene,
        asset_registry: assets.registry,
        mesh_cache: assets.meshes,
        material_cache: assets.materials,
        texture_cache: assets.textures,
        exposure_ev: -0.5,
        elapsed_seconds: 0.0,
        crystal_entities,
        flame_entities,
    })
}

fn build_assets() -> ZyneResult<Assets> {
    let mut registry = AssetRegistry::new();
    let mut meshes = AssetCache::<MeshData>::new(ResourceKind::Mesh);
    let mut materials = AssetCache::<BlinnPhongMaterial>::new_material();
    let textures = AssetCache::<TextureData>::new(ResourceKind::Texture);

    let cube = load_mesh(
        &mut registry,
        &mut meshes,
        "Stone Block",
        "meshes/stone_block.mesh",
        cube_mesh()?,
    )?;
    let crystal_meshes = load_gltf_meshes(
        &mut registry,
        &mut meshes,
        "CC0 Crystal Cluster",
        Path::new("assets/showcase/bloom/crystal-cluster.glb"),
    )?;
    let campfire_meshes = load_gltf_meshes(
        &mut registry,
        &mut meshes,
        "CC0 Campfire",
        Path::new("assets/showcase/bloom/campfire.glb"),
    )?;
    let campfire_parts = classify_campfire_parts(campfire_meshes)?;
    let cylinder = load_mesh(
        &mut registry,
        &mut meshes,
        "Pedestal and Pillar",
        "meshes/cylinder.mesh",
        cylinder_mesh(16)?,
    )?;

    let stone = load_material(
        &mut registry,
        &mut materials,
        "Natural Stone",
        "materials/natural_stone.ron",
        BlinnPhongMaterial::new([0.10, 0.105, 0.12], [0.32, 0.34, 0.38], [0.08; 3], 12.0)
            .map_err(subsystem_error)?,
    )?;
    let wood = load_material(
        &mut registry,
        &mut materials,
        "Dark Wood",
        "materials/dark_wood.ron",
        BlinnPhongMaterial::new([0.12, 0.065, 0.03], [0.28, 0.16, 0.08], [0.04; 3], 8.0)
            .map_err(subsystem_error)?,
    )?;
    let blue_emission = load_material(
        &mut registry,
        &mut materials,
        "Blue Crystal Emission",
        "materials/blue_crystal.ron",
        BlinnPhongMaterial::new_with_emissive(
            [0.01, 0.025, 0.05],
            [0.08, 0.16, 0.24],
            [0.12; 3],
            [1.8, 4.5, 10.0],
            48.0,
        )
        .map_err(subsystem_error)?,
    )?;
    let amber_emission = load_material(
        &mut registry,
        &mut materials,
        "Amber Flame Emission",
        "materials/amber_flame.ron",
        BlinnPhongMaterial::new_with_emissive(
            [0.08, 0.025, 0.005],
            [0.2, 0.07, 0.015],
            [0.1; 3],
            [12.0, 4.5, 0.6],
            24.0,
        )
        .map_err(subsystem_error)?,
    )?;

    Ok(Assets {
        registry,
        meshes,
        materials,
        textures,
        cube,
        crystal_meshes,
        campfire_parts,
        cylinder,
        stone,
        wood,
        blue_emission,
        amber_emission,
    })
}

fn classify_campfire_parts(
    meshes: Vec<(ResourceId, String)>,
) -> ZyneResult<Vec<(ResourceId, String, bool)>> {
    let parts = meshes
        .into_iter()
        .map(|(mesh, name)| {
            let lower = name.to_ascii_lowercase();
            let emissive = ["fire", "flame", "ember", "glow"]
                .iter()
                .any(|part| lower.contains(part));
            (mesh, name, emissive)
        })
        .collect::<Vec<_>>();
    if !parts.iter().any(|(_, _, emissive)| *emissive) {
        return Err(ZyneError::Subsystem(
            "Bloom showcase campfire asset has no separately named fire/flame/ember/glow mesh; refusing to make the wood emissive".to_owned(),
        ));
    }
    Ok(parts)
}

#[allow(
    clippy::too_many_lines,
    reason = "The environment layout stays together so relative showcase composition is easy to review."
)]
fn build_scene(
    a: &Assets,
) -> ZyneResult<(
    Scene,
    Vec<zyne_runtime::SceneEntityId>,
    Vec<zyne_runtime::SceneEntityId>,
)> {
    let mut scene = Scene::new("ZYNE Bloom Environment Showcase").map_err(subsystem_error)?;

    // A broad, readable stone floor and a simple ruined-crypt backdrop.
    spawn(
        &mut scene,
        "Stone Floor",
        a.cube,
        a.stone,
        [0.0, -0.18, 0.0],
        [10.0, 0.35, 8.0],
    )?;
    for (i, x) in [-4.0, 4.0].into_iter().enumerate() {
        spawn(
            &mut scene,
            &format!("Rear Ruin Wall {i}"),
            a.cube,
            a.stone,
            [x, 1.35, -3.2],
            [0.45, 3.0, 0.45],
        )?;
        spawn(
            &mut scene,
            &format!("Front Ruin Pillar {i}"),
            a.cylinder,
            a.stone,
            [x, 0.9, 2.2],
            [0.75, 2.2, 0.75],
        )?;
    }
    spawn(
        &mut scene,
        "Rear Stone Lintel",
        a.cube,
        a.stone,
        [0.0, 2.85, -3.2],
        [8.4, 0.45, 0.45],
    )?;

    // Ordinary, non-emissive props sit beside the luminous objects as controls.
    spawn(
        &mut scene,
        "Ordinary Stone Crate",
        a.cube,
        a.stone,
        [-2.8, 0.42, 0.0],
        [1.15, 1.15, 1.15],
    )?;
    spawn(
        &mut scene,
        "Ordinary Wood Crate",
        a.cube,
        a.wood,
        [2.7, 0.38, 0.15],
        [1.0, 0.95, 1.0],
    )?;
    spawn(
        &mut scene,
        "Stone Debris A",
        a.cube,
        a.stone,
        [-3.3, 0.18, 1.45],
        [0.7, 0.35, 0.55],
    )?;
    spawn(
        &mut scene,
        "Stone Debris B",
        a.cube,
        a.stone,
        [3.35, 0.2, 1.35],
        [0.55, 0.4, 0.7],
    )?;

    let mut crystal_entities = Vec::new();
    let mut flame_entities = Vec::new();

    // Imported CC0 crystal-cluster geometry is emissive as a complete luminous object.
    spawn(
        &mut scene,
        "Crystal Pedestal Base",
        a.cylinder,
        a.stone,
        [-1.65, 0.18, -0.15],
        [1.25, 0.36, 1.25],
    )?;
    spawn(
        &mut scene,
        "Crystal Pedestal Stem",
        a.cylinder,
        a.stone,
        [-1.65, 0.72, -0.15],
        [0.48, 0.85, 0.48],
    )?;
    for (index, (mesh, name)) in a.crystal_meshes.iter().enumerate() {
        let entity = spawn(
            &mut scene,
            &format!("Crystal Cluster {index}: {name}"),
            *mesh,
            a.blue_emission,
            [-1.65, 1.55, -0.15],
            [1.05, 1.05, 1.05],
        )?;
        crystal_entities.push(entity);
    }

    // The campfire is imported geometry. Only meshes whose source names identify
    // fire/flame/ember/glow receive emissive material; logs remain ordinary wood.
    for (index, (mesh, name, emissive)) in a.campfire_parts.iter().enumerate() {
        let entity = spawn(
            &mut scene,
            &format!("Campfire Part {index}: {name}"),
            *mesh,
            if *emissive { a.amber_emission } else { a.wood },
            [1.8, 0.15, -0.15],
            [1.25, 1.25, 1.25],
        )?;
        if *emissive {
            flame_entities.push(entity);
        }
    }

    // Emissive surfaces do not illuminate neighboring geometry by themselves.
    // Add localized point lights so the crystal and fire visibly affect nearby stone.
    let crystal_light = scene
        .spawn_entity(
            "Crystal Blue Spill Light",
            Transform3d::new([-1.65, 1.35, -0.15], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                .map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;
    scene.set_entity_point_light(
        crystal_light,
        Some(PointLight::new([0.22, 0.48, 1.0], 4.5, 4.2).map_err(subsystem_error)?),
    );
    let fire_light = scene
        .spawn_entity(
            "Campfire Amber Spill Light",
            Transform3d::new([1.8, 0.55, -0.15], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
                .map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;
    scene.set_entity_point_light(
        fire_light,
        Some(PointLight::new([1.0, 0.32, 0.08], 5.5, 4.8).map_err(subsystem_error)?),
    );

    // Keep the crypt deliberately dim so emissive objects and their bloom halos read clearly.
    let key = scene
        .spawn_entity("Warm Key Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    scene.set_entity_directional_light(
        key,
        Some(
            DirectionalLight::new([0.35, -0.8, -0.55], [1.0, 0.91, 0.78], 0.55)
                .map_err(subsystem_error)?,
        ),
    );
    let fill = scene
        .spawn_entity("Cool Fill Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    scene.set_entity_directional_light(
        fill,
        Some(
            DirectionalLight::new([-0.65, -0.25, 0.7], [0.62, 0.72, 1.0], 0.18)
                .map_err(subsystem_error)?,
        ),
    );
    Ok((scene, crystal_entities, flame_entities))
}

fn spawn(
    scene: &mut Scene,
    name: &str,
    mesh: ResourceId,
    material: ResourceId,
    position: [f32; 3],
    scale: [f32; 3],
) -> ZyneResult<zyne_runtime::SceneEntityId> {
    let entity = scene
        .spawn_entity(
            name,
            Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], scale).map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;
    scene
        .set_entity_asset_references(entity, &[mesh])
        .map_err(subsystem_error)?;
    scene.set_entity_material_reference(entity, Some(material));
    Ok(entity)
}

fn load_gltf_meshes(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
    asset_name: &str,
    path: &Path,
) -> ZyneResult<Vec<(ResourceId, String)>> {
    if !path.is_file() {
        return Err(ZyneError::Subsystem(format!(
            "Bloom showcase asset is missing at {}. Run scripts/download_bloom_showcase_assets.sh first.",
            path.display()
        )));
    }
    let imported = import_gltf(path).map_err(subsystem_error)?;
    let mut loaded = Vec::new();

    // A glTF mesh stores vertex data in mesh-local space. Its placement belongs
    // to the node that references it, including every ancestor transform. The
    // old showcase loader discarded those node transforms and spawned every
    // primitive at one origin, which collapsed multi-part assets into overlaps.
    for mesh in &imported.meshes {
        let instances = imported
            .nodes
            .iter()
            .filter(|node| node.mesh_index == Some(mesh.index))
            .collect::<Vec<_>>();

        // Keep compatibility with mesh data that is not attached to a node.
        if instances.is_empty() {
            for primitive in &mesh.primitives {
                let name = format!("{asset_name} — Mesh {} — Primitive {}", mesh.index, primitive.index);
                let resource_path = format!(
                    "meshes/{}_{}_{}.mesh",
                    asset_name.to_ascii_lowercase().replace(' ', "_"),
                    mesh.index,
                    primitive.index
                );
                let id = load_mesh(
                    registry,
                    cache,
                    &name,
                    &resource_path,
                    imported_primitive_to_mesh_data(primitive).map_err(subsystem_error)?,
                )?;
                loaded.push((id, name));
            }
            continue;
        }

        for node in instances {
            let world = imported_node_world_transform(&imported.nodes, node.index)?;
            let node_name = node.name.as_deref().unwrap_or("Unnamed Node");
            for primitive in &mesh.primitives {
                let mut transformed = primitive.clone();
                transform_imported_primitive(&mut transformed, world)?;
                let name = format!(
                    "{asset_name} — {node_name} — Mesh {} — Primitive {}",
                    mesh.index, primitive.index
                );
                let resource_path = format!(
                    "meshes/{}_node_{}_{}_{}.mesh",
                    asset_name.to_ascii_lowercase().replace(' ', "_"),
                    node.index,
                    mesh.index,
                    primitive.index
                );
                let data =
                    imported_primitive_to_mesh_data(&transformed).map_err(subsystem_error)?;
                let id = load_mesh(registry, cache, &name, &resource_path, data)?;
                loaded.push((id, name));
            }
        }
    }

    if loaded.is_empty() {
        return Err(ZyneError::Subsystem(format!(
            "Bloom showcase asset {} contains no triangle mesh primitives",
            path.display()
        )));
    }
    tracing::info!(asset = %path.display(), mesh_parts = loaded.len(), "loaded Bloom showcase model with node transforms");
    Ok(loaded)
}

fn imported_node_world_transform(
    nodes: &[zyne_assets::ImportedNode],
    node_index: usize,
) -> ZyneResult<[[f32; 4]; 4]> {
    let node = nodes.get(node_index).ok_or_else(|| {
        ZyneError::Subsystem(format!("glTF node index {node_index} is out of bounds"))
    })?;
    let local = node.local_transform;
    let Some(parent_index) = node.parent_index else {
        return Ok(local);
    };
    let parent = imported_node_world_transform(nodes, parent_index)?;
    Ok(multiply_column_major_mat4(parent, local))
}

fn multiply_column_major_mat4(
    left: [[f32; 4]; 4],
    right: [[f32; 4]; 4],
) -> [[f32; 4]; 4] {
    let mut result = [[0.0; 4]; 4];
    for column in 0..4 {
        for row in 0..4 {
            result[column][row] = (0..4)
                .map(|index| left[index][row] * right[column][index])
                .sum();
        }
    }
    result
}

fn transform_imported_primitive(
    primitive: &mut ImportedPrimitive,
    transform: [[f32; 4]; 4],
) -> ZyneResult<()> {
    for position in &mut primitive.positions {
        let point = *position;
        let transformed = [
            transform[0][0] * point[0]
                + transform[1][0] * point[1]
                + transform[2][0] * point[2]
                + transform[3][0],
            transform[0][1] * point[0]
                + transform[1][1] * point[1]
                + transform[2][1] * point[2]
                + transform[3][1],
            transform[0][2] * point[0]
                + transform[1][2] * point[1]
                + transform[2][2] * point[2]
                + transform[3][2],
        ];
        if transformed.iter().any(|component| !component.is_finite()) {
            return Err(ZyneError::Subsystem(
                "glTF node transform produced a non-finite vertex position".to_owned(),
            ));
        }
        *position = transformed;
    }

    if let Some(normals) = &mut primitive.normals {
        for normal in normals {
            let source = *normal;
            let transformed = [
                transform[0][0] * source[0]
                    + transform[1][0] * source[1]
                    + transform[2][0] * source[2],
                transform[0][1] * source[0]
                    + transform[1][1] * source[1]
                    + transform[2][1] * source[2],
                transform[0][2] * source[0]
                    + transform[1][2] * source[1]
                    + transform[2][2] * source[2],
            ];
            let length_squared = transformed.iter().map(|value| value * value).sum::<f32>();
            if !length_squared.is_finite() || length_squared <= 1.0e-12 {
                return Err(ZyneError::Subsystem(
                    "glTF node transform produced an invalid vertex normal".to_owned(),
                ));
            }
            let inverse_length = length_squared.sqrt().recip();
            *normal = transformed.map(|value| value * inverse_length);
        }
    }
    Ok(())
}

fn load_mesh(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
    name: &str,
    path: &str,
    mesh: MeshData,
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    register_asset(registry, id, name, ResourceKind::Mesh, path)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, mesh)
        .map_err(subsystem_error)?;
    Ok(id)
}

fn load_material(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<BlinnPhongMaterial>,
    name: &str,
    path: &str,
    material: BlinnPhongMaterial,
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    register_asset(registry, id, name, ResourceKind::Material, path)?;
    cache.begin_loading(registry, id).map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, material)
        .map_err(subsystem_error)?;
    Ok(id)
}

fn register_asset(
    registry: &mut AssetRegistry,
    id: ResourceId,
    name: &str,
    kind: ResourceKind,
    path: &str,
) -> ZyneResult<()> {
    let metadata = AssetMetadata::new(
        id,
        name,
        kind,
        ProjectRelativePath::new(path).map_err(subsystem_error)?,
        ImporterSettings::new("zyne-bloom-showcase", 1).map_err(subsystem_error)?,
    )
    .map_err(subsystem_error)?;
    registry.register(metadata).map_err(subsystem_error)
}

fn cube_mesh() -> ZyneResult<MeshData> {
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
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (face, (positions, normal)) in faces.into_iter().enumerate() {
        let base = u32::try_from(face * 4).map_err(subsystem_error)?;
        for (position, uv) in
            positions
                .into_iter()
                .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
        {
            vertices.push(MeshVertex::new(position, [1.0; 3], uv, normal));
        }
        indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    MeshData::new(vertices, indices).map_err(subsystem_error)
}

// Tessellation counts are deliberately small, fixed showcase inputs.
#[allow(clippy::cast_precision_loss)]
fn cylinder_mesh(sides: u32) -> ZyneResult<MeshData> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for i in 0..sides {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        let b = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let (sa, ca) = (a.sin(), a.cos());
        let (sb, cb) = (b.sin(), b.cos());
        let points = [
            ([ca * 0.5, -0.5, sa * 0.5], [ca, 0.0, sa]),
            ([cb * 0.5, -0.5, sb * 0.5], [cb, 0.0, sb]),
            ([cb * 0.5, 0.5, sb * 0.5], [cb, 0.0, sb]),
            ([ca * 0.5, 0.5, sa * 0.5], [ca, 0.0, sa]),
        ];
        let base = u32::try_from(vertices.len()).map_err(subsystem_error)?;
        for (position, normal) in points {
            vertices.push(MeshVertex::new(position, [1.0; 3], [0.0, 0.0], normal));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshData::new(vertices, indices).map_err(subsystem_error)
}

fn subsystem_error(error: impl std::fmt::Display) -> ZyneError {
    ZyneError::Subsystem(error.to_string())
}
