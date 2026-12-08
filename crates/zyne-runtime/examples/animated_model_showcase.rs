//! Real imported animated glTF showcase for ZYNE's skeletal renderer.
//!
//! Run from the repository root:
//! `cargo run --locked -p zyne-runtime --example animated_model_showcase`
//!
//! Controls:
//! - 1 / 2 / 3: Survey / Walk / Run
//! - Space: pause or resume
//! - Home / End: inspect the first / final pose
//! - Left / Right: step through a paused clip by 0.1 seconds
//! - R: resume looping playback
//! - Right mouse: orbit; middle mouse: pan; wheel: zoom

use std::{collections::HashMap, path::PathBuf};

use zyne_assets::{
    AssetCache, AssetMetadata, AssetRegistry, BlinnPhongMaterial, ImportedAsset, ImportedMesh,
    ImportedNode, ImportedPrimitive, ImporterSettings, ProjectRelativePath, ResourceKind,
    TextureColorSpace, TextureData, import_gltf,
};
use zyne_core::ResourceId;
use zyne_graphics::MeshData;
use zyne_runtime::{
    Application, ApplicationConfig, Engine, EngineContext, ImportedModelAnimationRegistry,
    ImportedModelBindingRegistry, ImportedModelInstanceBinding, ImportedModelNodeBinding,
    ImportedModelPoseRegistry, InputState, KeyCode, OrbitCameraController, Scene,
    SceneAnimatedModelEngine, SceneAnimationData, SceneAnimationEngine, SceneEngine,
    SceneMaterialEngine, SceneTextureEngine, Transform3d, ZyneError, ZyneResult,
    imported_primitive_to_mesh_data,
};
use zyne_scene::DirectionalLight;

struct AnimatedModelShowcaseEngine {
    camera_controller: OrbitCameraController,
    scene: Scene,
    asset_registry: AssetRegistry,
    mesh_cache: AssetCache<MeshData>,
    material_cache: AssetCache<BlinnPhongMaterial>,
    texture_cache: AssetCache<TextureData>,
    imported_asset_cache: AssetCache<ImportedAsset>,
    imported_assets: HashMap<ResourceId, ImportedAsset>,
    bindings: ImportedModelBindingRegistry,
    animations: ImportedModelAnimationRegistry,
    poses: ImportedModelPoseRegistry,
    fox_model_id: ResourceId,
    fox_entity: zyne_runtime::SceneEntityId,
}

impl AnimatedModelShowcaseEngine {
    fn select_clip(&mut self, animation_index: usize) -> ZyneResult<()> {
        let asset = self
            .imported_assets
            .get(&self.fox_model_id)
            .ok_or_else(|| subsystem_error("Fox imported asset is missing"))?;
        self.animations
            .switch_clip(self.fox_entity, asset, &mut self.poses, animation_index)
            .map_err(subsystem_error)?;
        self.animations
            .set_looping(self.fox_entity, true)
            .map_err(subsystem_error)?;
        self.animations
            .play(self.fox_entity)
            .map_err(subsystem_error)?;
        Ok(())
    }

    fn seek_fox(&mut self, time_seconds: f32, looping: bool) -> ZyneResult<()> {
        let asset = self
            .imported_assets
            .get(&self.fox_model_id)
            .ok_or_else(|| subsystem_error("Fox imported asset is missing"))?;
        self.animations
            .pause(self.fox_entity)
            .map_err(subsystem_error)?;
        self.animations
            .set_looping(self.fox_entity, looping)
            .map_err(subsystem_error)?;
        self.animations
            .seek(self.fox_entity, asset, &mut self.poses, time_seconds)
            .map_err(subsystem_error)?;
        Ok(())
    }

    fn step_fox(&mut self, step_seconds: f32) -> ZyneResult<()> {
        let controller = self
            .animations
            .get(self.fox_entity)
            .ok_or_else(|| subsystem_error("Fox animation controller is missing"))?;
        let next_time = (controller.playback().time_seconds() + step_seconds)
            .clamp(0.0, controller.playback().duration_seconds());
        self.seek_fox(next_time, false)
    }
}

impl Engine for AnimatedModelShowcaseEngine {
    fn on_start(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE animated glTF showcase started");
        tracing::info!("1 Survey | 2 Walk | 3 Run");
        tracing::info!("Space pause/resume | Home first pose | End final pose");
        tracing::info!("Left/Right step 0.1 seconds | R resume looping");
        tracing::info!("Right mouse orbit | middle mouse pan | wheel zoom");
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
            .map_err(subsystem_error)?;

        let selected_clip = if input.just_key_pressed(KeyCode::Digit1) {
            Some(0)
        } else if input.just_key_pressed(KeyCode::Digit2) {
            Some(1)
        } else if input.just_key_pressed(KeyCode::Digit3) {
            Some(2)
        } else {
            None
        };
        if let Some(animation_index) = selected_clip {
            self.select_clip(animation_index)?;
        }

        if input.just_key_pressed(KeyCode::Space) {
            let is_playing = self
                .animations
                .get(self.fox_entity)
                .is_some_and(|controller| controller.playback().is_playing());
            if is_playing {
                self.animations
                    .pause(self.fox_entity)
                    .map_err(subsystem_error)?;
            } else {
                self.animations
                    .play(self.fox_entity)
                    .map_err(subsystem_error)?;
            }
        }

        if input.just_key_pressed(KeyCode::Home) {
            self.seek_fox(0.0, false)?;
        } else if input.just_key_pressed(KeyCode::End) {
            let duration = self
                .animations
                .get(self.fox_entity)
                .ok_or_else(|| subsystem_error("Fox animation controller is missing"))?
                .playback()
                .duration_seconds();
            self.seek_fox(duration, false)?;
        } else if input.just_key_pressed(KeyCode::ArrowLeft) {
            self.step_fox(-0.1)?;
        } else if input.just_key_pressed(KeyCode::ArrowRight) {
            self.step_fox(0.1)?;
        }

        if input.just_key_pressed(KeyCode::R) {
            self.animations
                .set_looping(self.fox_entity, true)
                .map_err(subsystem_error)?;
            self.animations
                .play(self.fox_entity)
                .map_err(subsystem_error)?;
        }
        Ok(())
    }

    fn camera(&self, _context: &EngineContext, aspect_ratio: f32) -> Option<zyne_runtime::Camera3d> {
        self.camera_controller
            .camera_with_aspect_ratio(aspect_ratio)
            .ok()
    }

    fn on_shutdown(&mut self, _context: &EngineContext) -> ZyneResult<()> {
        tracing::info!("ZYNE animated glTF showcase stopped");
        Ok(())
    }
}

impl SceneEngine for AnimatedModelShowcaseEngine {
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

impl SceneMaterialEngine for AnimatedModelShowcaseEngine {
    fn material_cache(&self) -> &AssetCache<BlinnPhongMaterial> {
        &self.material_cache
    }
}

impl SceneTextureEngine for AnimatedModelShowcaseEngine {
    fn texture_cache(&self) -> &AssetCache<TextureData> {
        &self.texture_cache
    }
}

impl SceneAnimationEngine for AnimatedModelShowcaseEngine {
    fn scene_animation_data(&mut self) -> SceneAnimationData<'_> {
        SceneAnimationData::new(
            &self.scene,
            &self.bindings,
            &self.imported_asset_cache,
            &mut self.animations,
            &mut self.poses,
        )
    }
}

impl SceneAnimatedModelEngine for AnimatedModelShowcaseEngine {
    fn imported_model_assets(&self) -> &HashMap<ResourceId, ImportedAsset> {
        &self.imported_assets
    }

    fn imported_model_bindings(&self) -> &ImportedModelBindingRegistry {
        &self.bindings
    }

    fn imported_model_poses(&self) -> &ImportedModelPoseRegistry {
        &self.poses
    }
}

fn main() -> ZyneResult<()> {
    zyne_runtime::diagnostics::init_logging()?;
    Application::new(ApplicationConfig::default())?
        .run_scene_with_animated_models(build_engine()?)
}

fn build_engine() -> ZyneResult<AnimatedModelShowcaseEngine> {
    let fox_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/showcase/fox/Fox.glb");
    let fox_asset = import_gltf(&fox_path).map_err(subsystem_error)?;
    let animation_names = fox_asset
        .animations
        .iter()
        .map(|animation| animation.name.as_deref().unwrap_or("<unnamed>"))
        .collect::<Vec<_>>();
    if animation_names.len() != 3
        || animation_names[0] != "Survey"
        || animation_names[1] != "Walk"
        || animation_names[2] != "Run"
    {
        return Err(subsystem_error(format!(
            "unexpected Fox animation clips: {animation_names:?}"
        )));
    }
    let fox_image = fox_asset
        .images
        .first()
        .ok_or_else(|| subsystem_error("Fox GLB does not contain its expected albedo image"))?;
    let fox_texture =
        TextureData::from_imported_image(fox_image, TextureColorSpace::Srgb)
            .map_err(subsystem_error)?;

    let ground_asset = ground_asset();
    let mut asset_registry = AssetRegistry::new();
    let mut imported_asset_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);
    let mut mesh_cache = AssetCache::<MeshData>::new(ResourceKind::Mesh);
    let mut material_cache = AssetCache::<BlinnPhongMaterial>::new_material();
    let mut texture_cache = AssetCache::<TextureData>::new(ResourceKind::Texture);

    let fox_model_id = ResourceId::new();
    register_imported_model(
        &mut asset_registry,
        &mut imported_asset_cache,
        fox_model_id,
        "Khronos Fox",
        "assets/showcase/fox/Fox.glb",
        fox_asset.clone(),
    )?;
    let ground_model_id = ResourceId::new();
    register_imported_model(
        &mut asset_registry,
        &mut imported_asset_cache,
        ground_model_id,
        "Showcase Ground",
        "generated/showcase/ground.glb",
        ground_asset.clone(),
    )?;

    let fox_mesh_ids = register_imported_meshes(
        &fox_asset,
        "fox",
        &mut asset_registry,
        &mut mesh_cache,
    )?;
    let ground_mesh_ids = register_imported_meshes(
        &ground_asset,
        "ground",
        &mut asset_registry,
        &mut mesh_cache,
    )?;

    let fox_texture_id = register_texture(
        &mut asset_registry,
        &mut texture_cache,
        "Fox Albedo",
        "assets/showcase/fox/Fox.glb.image0",
        fox_texture,
    )?;
    let mut fox_material = BlinnPhongMaterial::new(
        [0.28, 0.28, 0.28],
        [1.0, 1.0, 1.0],
        [0.22, 0.22, 0.22],
        28.0,
    )
    .map_err(subsystem_error)?;
    fox_material.set_diffuse_texture(Some(fox_texture_id));
    let fox_material_id = register_material(
        &mut asset_registry,
        &mut material_cache,
        "Fox Textured",
        "generated/showcase/materials/fox.ron",
        fox_material,
    )?;
    let ground_material_id = register_material(
        &mut asset_registry,
        &mut material_cache,
        "Ground Matte",
        "generated/showcase/materials/ground.ron",
        BlinnPhongMaterial::new(
            [0.035, 0.045, 0.035],
            [0.16, 0.24, 0.14],
            [0.04, 0.04, 0.04],
            8.0,
        )
        .map_err(subsystem_error)?,
    )?;

    let mut scene = Scene::new("ZYNE Animated glTF Showcase").map_err(subsystem_error)?;
    let fox_entity = scene
        .spawn_entity(
            "Animated Fox",
            Transform3d::new(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.02, 0.02, 0.02],
            )
            .map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;
    let ground_entity = scene
        .spawn_entity(
            "Shadow Receiver Ground",
            Transform3d::new(
                [0.0, -0.035, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
            )
            .map_err(subsystem_error)?,
        )
        .map_err(subsystem_error)?;

    let mut fox_references = vec![fox_model_id];
    for mesh in &fox_asset.meshes {
        if let Some(ids) = fox_mesh_ids.get(&mesh.index) {
            fox_references.extend(ids.iter().copied());
        }
    }
    scene
        .set_entity_asset_references(fox_entity, &fox_references)
        .map_err(subsystem_error)?;
    let mut ground_references = vec![ground_model_id];
    for mesh in &ground_asset.meshes {
        if let Some(ids) = ground_mesh_ids.get(&mesh.index) {
            ground_references.extend(ids.iter().copied());
        }
    }
    scene
        .set_entity_asset_references(ground_entity, &ground_references)
        .map_err(subsystem_error)?;
    if !scene.set_entity_material_reference(fox_entity, Some(fox_material_id))
        || !scene.set_entity_material_reference(ground_entity, Some(ground_material_id))
    {
        return Err(subsystem_error("failed to assign showcase materials"));
    }

    let key_light_entity = scene
        .spawn_entity("Shadow Casting Key Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    let key_light = DirectionalLight::new(
        [0.35, -0.8, -0.55],
        [1.0, 0.96, 0.88],
        2.2,
    )
    .map_err(subsystem_error)?;
    scene.set_entity_directional_light(key_light_entity, Some(key_light));
    let fill_light_entity = scene
        .spawn_entity("Unshadowed Fill Light", Transform3d::identity())
        .map_err(subsystem_error)?;
    let fill_light = DirectionalLight::new(
        [-0.65, -0.25, 0.7],
        [0.55, 0.68, 1.0],
        0.38,
    )
    .map_err(subsystem_error)?;
    scene.set_entity_directional_light(fill_light_entity, Some(fill_light));

    let fox_node_bindings = build_node_bindings(&fox_asset, &fox_mesh_ids)?;
    let ground_node_bindings = build_node_bindings(&ground_asset, &ground_mesh_ids)?;
    let mut bindings = ImportedModelBindingRegistry::new();
    bindings
        .register(
            ImportedModelInstanceBinding::new(fox_entity, fox_model_id, fox_node_bindings),
            &fox_asset,
            &asset_registry,
        )
        .map_err(subsystem_error)?;
    bindings
        .register(
            ImportedModelInstanceBinding::new(
                ground_entity,
                ground_model_id,
                ground_node_bindings,
            ),
            &ground_asset,
            &asset_registry,
        )
        .map_err(subsystem_error)?;

    let mut poses = ImportedModelPoseRegistry::new();
    poses
        .register_bind_pose(fox_entity, &fox_asset)
        .map_err(subsystem_error)?;
    poses
        .register_bind_pose(ground_entity, &ground_asset)
        .map_err(subsystem_error)?;
    let mut animations = ImportedModelAnimationRegistry::new();
    animations
        .register(fox_entity, &fox_asset, 1, &mut poses)
        .map_err(subsystem_error)?;
    animations
        .set_looping(fox_entity, true)
        .map_err(subsystem_error)?;
    animations.play(fox_entity).map_err(subsystem_error)?;

    let imported_assets = HashMap::from([
        (fox_model_id, fox_asset),
        (ground_model_id, ground_asset),
    ]);
    let camera_controller =
        OrbitCameraController::new([0.0, 0.78, 0.0], 4.6, 16.0 / 9.0)
            .map_err(subsystem_error)?;

    Ok(AnimatedModelShowcaseEngine {
        camera_controller,
        scene,
        asset_registry,
        mesh_cache,
        material_cache,
        texture_cache,
        imported_asset_cache,
        imported_assets,
        bindings,
        animations,
        poses,
        fox_model_id,
        fox_entity,
    })
}

fn build_node_bindings(
    asset: &ImportedAsset,
    mesh_ids: &HashMap<usize, Vec<ResourceId>>,
) -> ZyneResult<Vec<ImportedModelNodeBinding>> {
    let mut bindings = Vec::new();
    for node in &asset.nodes {
        let Some(mesh_index) = node.mesh_index else {
            continue;
        };
        let primitive_mesh_ids = mesh_ids
            .get(&mesh_index)
            .cloned()
            .ok_or_else(|| subsystem_error(format!("missing converted mesh {mesh_index}")))?;
        bindings.push(ImportedModelNodeBinding::new(
            node.index,
            mesh_index,
            node.skin_index,
            primitive_mesh_ids,
        ));
    }
    if bindings.is_empty() {
        return Err(subsystem_error("imported model has no mesh-bearing nodes"));
    }
    Ok(bindings)
}

fn ground_asset() -> ImportedAsset {
    const IDENTITY: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    ImportedAsset {
        meshes: vec![ImportedMesh {
            index: 0,
            name: Some("Showcase Ground".to_owned()),
            primitives: vec![ImportedPrimitive {
                index: 0,
                material_index: None,
                positions: vec![
                    [-4.5, 0.0, -4.5],
                    [-4.5, 0.0, 4.5],
                    [4.5, 0.0, 4.5],
                    [4.5, 0.0, -4.5],
                ],
                normals: Some(vec![[0.0, 1.0, 0.0]; 4]),
                tex_coords_0: Some(vec![
                    [0.0, 0.0],
                    [0.0, 1.0],
                    [1.0, 1.0],
                    [1.0, 0.0],
                ]),
                joint_indices: None,
                joint_weights: None,
                indices: vec![0, 1, 2, 0, 2, 3],
            }],
        }],
        images: Vec::new(),
        nodes: vec![ImportedNode {
            index: 0,
            name: Some("Ground".to_owned()),
            parent_index: None,
            children: Vec::new(),
            local_transform: IDENTITY,
            mesh_index: Some(0),
            skin_index: None,
        }],
        skins: Vec::new(),
        animations: Vec::new(),
    }
}

fn register_imported_model(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<ImportedAsset>,
    id: ResourceId,
    name: &str,
    source_path: &str,
    asset: ImportedAsset,
) -> ZyneResult<()> {
    register_asset(registry, id, name, ResourceKind::Model, source_path)?;
    cache
        .begin_loading(registry, id)
        .map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, asset)
        .map_err(subsystem_error)?;
    Ok(())
}

fn register_imported_meshes(
    asset: &ImportedAsset,
    prefix: &str,
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
) -> ZyneResult<HashMap<usize, Vec<ResourceId>>> {
    let mut ids_by_mesh = HashMap::new();
    for mesh in &asset.meshes {
        let mut primitive_ids = Vec::new();
        for primitive in &mesh.primitives {
            let id = ResourceId::new();
            let data = imported_primitive_to_mesh_data(primitive).map_err(subsystem_error)?;
            let name = format!("{prefix} mesh {} primitive {}", mesh.index, primitive.index);
            let source_path = format!(
                "generated/showcase/{prefix}/mesh_{}_primitive_{}.mesh",
                mesh.index, primitive.index
            );
            register_mesh_data(registry, cache, id, &name, &source_path, data)?;
            primitive_ids.push(id);
        }
        ids_by_mesh.insert(mesh.index, primitive_ids);
    }
    Ok(ids_by_mesh)
}

fn register_mesh_data(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<MeshData>,
    id: ResourceId,
    name: &str,
    source_path: &str,
    data: MeshData,
) -> ZyneResult<()> {
    register_asset(registry, id, name, ResourceKind::Mesh, source_path)?;
    cache
        .begin_loading(registry, id)
        .map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, data)
        .map_err(subsystem_error)?;
    Ok(())
}

fn register_texture(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<TextureData>,
    name: &str,
    source_path: &str,
    data: TextureData,
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    register_asset(registry, id, name, ResourceKind::Texture, source_path)?;
    cache
        .begin_loading(registry, id)
        .map_err(subsystem_error)?;
    cache
        .complete_loading(registry, id, data)
        .map_err(subsystem_error)?;
    Ok(id)
}

fn register_material(
    registry: &mut AssetRegistry,
    cache: &mut AssetCache<BlinnPhongMaterial>,
    name: &str,
    source_path: &str,
    material: BlinnPhongMaterial,
) -> ZyneResult<ResourceId> {
    let id = ResourceId::new();
    register_asset(registry, id, name, ResourceKind::Material, source_path)?;
    cache
        .begin_loading(registry, id)
        .map_err(subsystem_error)?;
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
    source_path: &str,
) -> ZyneResult<()> {
    let metadata = AssetMetadata::new(
        id,
        name,
        kind,
        ProjectRelativePath::new(source_path).map_err(subsystem_error)?,
        ImporterSettings::new("zyne-animated-model-showcase", 1).map_err(subsystem_error)?,
    )
    .map_err(subsystem_error)?;
    registry.register(metadata).map_err(subsystem_error)
}

fn subsystem_error(error: impl std::fmt::Display) -> ZyneError {
    ZyneError::Subsystem(error.to_string())
}
