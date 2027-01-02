use zyne_assets::{
    AssetCache, AssetMetadata, AssetRegistry, BlinnPhongMaterial, ImporterSettings,
    ProjectRelativePath, ResourceKind, TextureData,
};
use zyne_core::ResourceId;
use zyne_graphics::{MeshData, MeshVertex};
use zyne_runtime::{
    Application, ApplicationConfig, BloomSettings, Camera3d, Engine, EngineContext, InputState,
    OrbitCameraController, Scene, SceneEngine, SceneMaterialEngine, SceneTextureEngine,
    Transform3d, ZyneError, ZyneResult,
};
use zyne_scene::DirectionalLight;

struct BloomShowcaseEngine {
    camera_controller: OrbitCameraController,
    scene: Scene,
    asset_registry: AssetRegistry,
    mesh_cache: AssetCache<MeshData>,
    material_cache: AssetCache<BlinnPhongMaterial>,
    texture_cache: AssetCache<TextureData>,
    exposure_ev: f32,
}

impl Engine for BloomShowcaseEngine {
    fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE Bloom environment showcase started");
        tracing::info!("Mouse: right-drag to orbit; scroll to zoom");
        tracing::info!("Scene: blue energy crystal, amber flame, non-emissive stone/wood props");
        tracing::info!("Exposure: Arrow Up/Down adjusts by 0.5 EV; Digit0 resets");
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
    let bloom = BloomSettings::new(true, 1.0, 0.65)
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
    sphere: ResourceId,
    crystal: ResourceId,
    cylinder: ResourceId,
    stone: ResourceId,
    wood: ResourceId,
    blue_emission: ResourceId,
    amber_emission: ResourceId,
}

fn build_engine() -> ZyneResult<BloomShowcaseEngine> {
    let assets = build_assets()?;
    let scene = build_scene(&assets)?;
    let camera =
        OrbitCameraController::new([0.0, 0.8, 0.0], 11.5, 16.0 / 9.0).map_err(subsystem_error)?;
    Ok(BloomShowcaseEngine {
        camera_controller: camera,
        scene,
        asset_registry: assets.registry,
        mesh_cache: assets.meshes,
        material_cache: assets.materials,
        texture_cache: assets.textures,
        exposure_ev: 0.0,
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
    let sphere = load_mesh(
        &mut registry,
        &mut meshes,
        "Flame Core",
        "meshes/flame_sphere.mesh",
        sphere_mesh(16, 10)?,
    )?;
    let crystal = load_mesh(
        &mut registry,
        &mut meshes,
        "Energy Crystal",
        "meshes/energy_crystal.mesh",
        octahedron_mesh()?,
    )?;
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
            [0.7, 1.8, 4.0],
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
            [5.5, 1.7, 0.25],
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
        sphere,
        crystal,
        cylinder,
        stone,
        wood,
        blue_emission,
        amber_emission,
    })
}

fn build_scene(a: &Assets) -> ZyneResult<Scene> {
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

    // Blue crystal on a stone plinth.
    spawn(
        &mut scene,
        "Crystal Pedestal Base",
        a.cylinder,
        a.stone,
        [-1.35, 0.18, -0.15],
        [1.25, 0.36, 1.25],
    )?;
    spawn(
        &mut scene,
        "Crystal Pedestal Stem",
        a.cylinder,
        a.stone,
        [-1.35, 0.72, -0.15],
        [0.48, 0.85, 0.48],
    )?;
    spawn(
        &mut scene,
        "Blue Energy Crystal",
        a.crystal,
        a.blue_emission,
        [-1.35, 1.75, -0.15],
        [0.95, 1.55, 0.95],
    )?;

    // Amber flame above a wooden torch with a stone foot.
    spawn(
        &mut scene,
        "Torch Stone Foot",
        a.cylinder,
        a.stone,
        [1.55, 0.18, -0.15],
        [0.72, 0.36, 0.72],
    )?;
    spawn(
        &mut scene,
        "Torch Wooden Handle",
        a.cylinder,
        a.wood,
        [1.55, 0.9, -0.15],
        [0.22, 1.35, 0.22],
    )?;
    spawn(
        &mut scene,
        "Torch Flame",
        a.sphere,
        a.amber_emission,
        [1.55, 1.85, -0.15],
        [0.48, 0.9, 0.48],
    )?;

    // Neutral lighting keeps non-emissive surfaces readable; Bloom itself remains localized.
    let key = scene
        .spawn_entity("Warm Key Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    scene.set_entity_directional_light(
        key,
        Some(
            DirectionalLight::new([0.35, -0.8, -0.55], [1.0, 0.91, 0.78], 2.6)
                .map_err(subsystem_error)?,
        ),
    );
    let fill = scene
        .spawn_entity("Cool Fill Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    scene.set_entity_directional_light(
        fill,
        Some(
            DirectionalLight::new([-0.65, -0.25, 0.7], [0.62, 0.72, 1.0], 1.0)
                .map_err(subsystem_error)?,
        ),
    );
    Ok(scene)
}

fn spawn(
    scene: &mut Scene,
    name: &str,
    mesh: ResourceId,
    material: ResourceId,
    position: [f32; 3],
    scale: [f32; 3],
) -> ZyneResult<()> {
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
fn sphere_mesh(longitudes: u32, latitudes: u32) -> ZyneResult<MeshData> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for y in 0..=latitudes {
        let v = y as f32 / latitudes as f32;
        let phi = v * std::f32::consts::PI;
        for x in 0..=longitudes {
            let u = x as f32 / longitudes as f32;
            let theta = u * std::f32::consts::TAU;
            let normal = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
            vertices.push(MeshVertex::new(
                [normal[0] * 0.5, normal[1] * 0.5, normal[2] * 0.5],
                [1.0; 3],
                [u, v],
                normal,
            ));
        }
    }
    for y in 0..latitudes {
        for x in 0..longitudes {
            let a = y * (longitudes + 1) + x;
            let b = a + longitudes + 1;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    MeshData::new(vertices, indices).map_err(subsystem_error)
}

fn octahedron_mesh() -> ZyneResult<MeshData> {
    let p = [
        [0.0, 0.5, 0.0],
        [0.5, 0.0, 0.0],
        [0.0, 0.0, 0.5],
        [-0.5, 0.0, 0.0],
        [0.0, 0.0, -0.5],
        [0.0, -0.5, 0.0],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [0, 3, 4],
        [0, 4, 1],
        [5, 2, 1],
        [5, 3, 2],
        [5, 4, 3],
        [5, 1, 4],
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (i, face) in faces.into_iter().enumerate() {
        let a = p[face[0]];
        let b = p[face[1]];
        let c = p[face[2]];
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = normalize([
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ]);
        let base = u32::try_from(i * 3).map_err(subsystem_error)?;
        for point in [a, b, c] {
            vertices.push(MeshVertex::new(point, [1.0; 3], [0.5, 0.5], n));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2]);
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

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
        .sqrt()
        .max(f32::EPSILON);
    [v[0] / length, v[1] / length, v[2] / length]
}

fn subsystem_error(error: impl std::fmt::Display) -> ZyneError {
    ZyneError::Subsystem(error.to_string())
}
