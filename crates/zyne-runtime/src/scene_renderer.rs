//! Scene-to-GPU mesh synchronization and render extraction.

use std::collections::{HashMap, HashSet};
use std::fmt;

use zyne_assets::{
    AssetCache, AssetRegistry, BlinnPhongMaterial, ImportedAsset, ResourceKind, TextureData,
};
use zyne_core::Engine;
use zyne_core::ResourceId;
use zyne_graphics::{
    DirectionalLightData, FrameOutcome, GpuMaterial, GpuMesh, GpuTexture, GraphicsContext,
    GraphicsError, JointPalette, JointPaletteError, LightingData, MeshData, MeshRenderBatch,
    PointLightData, SpotLightData, TextureColorSpace,
};
use zyne_math::Camera3d;
use zyne_scene::{Scene, SceneEntityId};

use crate::{
    ImportedModelAnimationError, ImportedModelAnimationRegistry, ImportedModelBindingRegistry,
    ImportedModelDrawResolutionError, ImportedModelInstanceBinding, ImportedModelPoseRegistry,
    SceneCharacterAnimationData, SceneCharacterAnimationError, SceneMaterialResolutionIssue,
    SceneTextureResolutionIssue,
};

/// Engine contract for applications that render a live ECS scene.
pub trait SceneEngine: Engine {
    /// Returns the mutable game scene as a read-only render snapshot.
    fn scene(&self) -> &Scene;

    /// Returns persistent metadata for the scene's asset references.
    fn asset_registry(&self) -> &AssetRegistry;

    /// Returns loaded CPU mesh data referenced by the scene.
    fn mesh_cache(&self) -> &AssetCache<MeshData>;
}

/// Borrowed animation resources exposed by a scene engine for one runtime update.
pub struct SceneAnimationData<'a> {
    scene: &'a Scene,
    bindings: &'a ImportedModelBindingRegistry,
    imported_asset_cache: &'a AssetCache<ImportedAsset>,
    animations: &'a mut ImportedModelAnimationRegistry,
    poses: &'a mut ImportedModelPoseRegistry,
}

impl<'a> SceneAnimationData<'a> {
    /// Creates an animation update view from the engine-owned scene resources.
    #[must_use]
    pub fn new(
        scene: &'a Scene,
        bindings: &'a ImportedModelBindingRegistry,
        imported_asset_cache: &'a AssetCache<ImportedAsset>,
        animations: &'a mut ImportedModelAnimationRegistry,
        poses: &'a mut ImportedModelPoseRegistry,
    ) -> Self {
        Self {
            scene,
            bindings,
            imported_asset_cache,
            animations,
            poses,
        }
    }

    /// Advances every registered live entity controller and removes stale poses.
    ///
    /// Imported assets are resolved through each entity's explicit model binding.
    /// Entities sharing one imported asset still retain independent playback clocks.
    ///
    /// # Errors
    ///
    /// Returns an animation error when a live controller has no usable model
    /// binding or loaded imported asset, the delta is invalid, or pose evaluation fails.
    pub fn update(&mut self, delta_seconds: f32) -> Result<(), ImportedModelAnimationError> {
        let live_entities = self.scene.entity_ids();
        let assets_by_entity = live_entities
            .iter()
            .filter_map(|entity_id| {
                self.animations.get(*entity_id)?;
                let binding = self.bindings.get(*entity_id)?;
                let asset = self.imported_asset_cache.get(binding.model_resource_id())?;
                Some((*entity_id, asset))
            })
            .collect::<Vec<_>>();

        self.animations
            .update_all(&live_entities, &assets_by_entity, self.poses, delta_seconds)
    }
}

/// Scene engine contract that opts into runtime-managed imported-model animation.
pub trait SceneAnimationEngine: SceneEngine {
    /// Returns disjoint borrowed access to scene animation resources.
    fn scene_animation_data(&mut self) -> SceneAnimationData<'_>;

    /// Advances animation after the variable-update callback and before rendering.
    ///
    /// # Errors
    ///
    /// Returns an animation error if a controller cannot resolve its imported
    /// asset or if playback/pose evaluation fails.
    fn update_scene_animations(
        &mut self,
        delta_seconds: f32,
    ) -> Result<(), ImportedModelAnimationError> {
        self.scene_animation_data().update(delta_seconds)
    }
}

/// Extended scene-engine contract for applications that render assigned materials.
pub trait SceneMaterialEngine: SceneEngine {
    /// Returns loaded CPU material data referenced by the scene.
    fn material_cache(&self) -> &AssetCache<BlinnPhongMaterial>;
}

/// Extended scene-engine contract for materials with diffuse texture references.
pub trait SceneTextureEngine: SceneMaterialEngine {
    /// Returns loaded CPU texture data referenced by scene materials.
    fn texture_cache(&self) -> &AssetCache<TextureData>;
}

/// Engine contract for rendering imported animated models in the application loop.
///
/// The imported asset map is a stable render lookup keyed by model resource ID.
/// The animation update path separately uses the typed imported-asset cache exposed
/// by the engine's `SceneAnimationData`.
pub trait SceneAnimatedModelEngine: SceneAnimationEngine + SceneTextureEngine {
    /// Returns whether an imported-model entity should contribute geometry to this frame.
    ///
    /// Returning false affects rendering only; animation, scene transforms, and physics
    /// continue to update normally.
    fn is_imported_model_render_visible(&self, _entity_id: SceneEntityId) -> bool {
        true
    }

    /// Returns imported CPU model data keyed by persistent model resource identity.
    fn imported_model_assets(&self) -> &HashMap<ResourceId, ImportedAsset>;

    /// Returns the validated scene-entity to imported-model bindings.
    fn imported_model_bindings(&self) -> &ImportedModelBindingRegistry;

    /// Returns the latest evaluated local-pose snapshot for each bound entity.
    fn imported_model_poses(&self) -> &ImportedModelPoseRegistry;
}

/// Engine contract for runtime-managed character state selection and animation playback.
///
/// The engine owns character movement and supplies one immutable movement
/// snapshot per live state-controlled entity for each variable update.
pub trait SceneCharacterAnimationEngine: SceneAnimatedModelEngine {
    /// Returns disjoint borrowed access to character animation runtime resources.
    fn scene_character_animation_data(&mut self) -> SceneCharacterAnimationData<'_>;

    /// Applies movement snapshots to character states, then advances animation playback.
    ///
    /// # Errors
    ///
    /// Returns an error when a state-controlled entity lacks movement/model data,
    /// a configured clip/controller is unavailable, or pose/playback evaluation fails.
    fn update_scene_character_animations(
        &mut self,
        delta_seconds: f32,
    ) -> Result<(), SceneCharacterAnimationError> {
        self.scene_character_animation_data().update(delta_seconds)
    }
}

/// GPU allocation paired with the CPU asset revision used to create it.
struct RevisionedGpu<T> {
    revision: u64,
    resource: T,
}

/// Collects imported primitive mesh resources from active instance bindings.
fn collect_imported_primitive_mesh_ids<'a>(
    bindings: impl IntoIterator<Item = &'a ImportedModelInstanceBinding>,
) -> Vec<ResourceId> {
    let mut mesh_ids = HashSet::new();
    for binding in bindings {
        for node in binding.nodes() {
            mesh_ids.extend(node.primitive_mesh_ids().iter().copied());
        }
    }
    let mut mesh_ids: Vec<_> = mesh_ids.into_iter().collect();
    mesh_ids.sort_unstable_by_key(|resource_id| *resource_id.as_uuid().as_bytes());
    mesh_ids
}

/// Returns only imported-model bindings whose entities still belong to the scene.
fn collect_active_imported_bindings<'a>(
    scene: &Scene,
    bindings: &'a ImportedModelBindingRegistry,
) -> Vec<&'a ImportedModelInstanceBinding> {
    scene
        .entity_ids()
        .into_iter()
        .filter_map(|entity_id| bindings.get(entity_id))
        .collect()
}

fn sync_revisioned_gpu<T, E>(
    cache: &mut HashMap<ResourceId, RevisionedGpu<T>>,
    resource_id: ResourceId,
    revision: u64,
    create: impl FnOnce() -> Result<T, E>,
) -> Result<bool, E> {
    if cache
        .get(&resource_id)
        .is_some_and(|cached| cached.revision == revision)
    {
        return Ok(false);
    }

    let resource = create()?;
    cache.insert(resource_id, RevisionedGpu { revision, resource });
    Ok(true)
}

/// Synchronizes a deduplicated set of revisioned GPU resources and prunes stale entries.
///
/// Cache reconciliation happens only after every required upload succeeds. If an
/// upload fails, existing allocations remain available for a later retry.
fn sync_revisioned_resources<T, E>(
    cache: &mut HashMap<ResourceId, RevisionedGpu<T>>,
    resources: impl IntoIterator<Item = (ResourceId, u64)>,
    create: impl FnMut(ResourceId) -> Result<T, E>,
) -> Result<usize, E> {
    sync_revisioned_resources_inner(cache, resources, create, true)
}

/// Synchronizes resources without pruning allocations owned by other scene paths.
fn sync_revisioned_resources_retaining_inactive<T, E>(
    cache: &mut HashMap<ResourceId, RevisionedGpu<T>>,
    resources: impl IntoIterator<Item = (ResourceId, u64)>,
    create: impl FnMut(ResourceId) -> Result<T, E>,
) -> Result<usize, E> {
    sync_revisioned_resources_inner(cache, resources, create, false)
}

fn sync_revisioned_resources_inner<T, E>(
    cache: &mut HashMap<ResourceId, RevisionedGpu<T>>,
    resources: impl IntoIterator<Item = (ResourceId, u64)>,
    mut create: impl FnMut(ResourceId) -> Result<T, E>,
    prune_inactive: bool,
) -> Result<usize, E> {
    let mut active = HashSet::new();
    let mut pending = Vec::new();

    for (resource_id, revision) in resources {
        if !active.insert(resource_id)
            || cache
                .get(&resource_id)
                .is_some_and(|cached| cached.revision == revision)
        {
            continue;
        }

        // Stage every replacement before mutating the live cache. A failed
        // upload drops staged resources and leaves all previous allocations intact.
        pending.push((resource_id, revision, create(resource_id)?));
    }

    let uploaded = pending.len();
    for (resource_id, revision, resource) in pending {
        cache.insert(resource_id, RevisionedGpu { revision, resource });
    }

    if prune_inactive {
        retain_active_resources(cache, &active);
    }
    Ok(uploaded)
}

/// Owns GPU mesh uploads referenced by a scene.
#[derive(Default)]
pub struct SceneMeshRenderer {
    meshes: HashMap<ResourceId, RevisionedGpu<GpuMesh>>,
    hidden_imported_entities: HashSet<SceneEntityId>,
}

/// Owns GPU material uploads referenced by a scene.
#[derive(Default)]
pub struct SceneMaterialRenderer {
    materials: HashMap<ResourceId, RevisionedGpu<GpuMaterial>>,
    textures: HashMap<ResourceId, RevisionedGpu<GpuTexture>>,
    material_textures: HashMap<ResourceId, Option<ResourceId>>,
}

impl SceneMaterialRenderer {
    /// Creates an empty scene material renderer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uploads referenced material assets that are not resident on the GPU yet.
    ///
    /// Shared material references are uploaded only once and reused by all entities.
    ///
    /// # Errors
    ///
    /// Returns an error if a scene assignment cannot be resolved or GPU material
    /// creation fails in the graphics backend.
    pub fn sync_materials(
        &mut self,
        graphics: &GraphicsContext,
        scene: &Scene,
        registry: &AssetRegistry,
        material_cache: &AssetCache<BlinnPhongMaterial>,
    ) -> Result<usize, SceneRenderError> {
        let mut uploaded = 0;
        let mut synchronized = HashSet::new();
        for (entity_id, resource_id) in collect_scene_material_references(scene) {
            if !synchronized.insert(resource_id) {
                continue;
            }
            let Some(metadata) = registry.find(resource_id) else {
                return Err(SceneRenderError::UnresolvedMaterial {
                    entity_id,
                    resource_id,
                    issue: SceneMaterialResolutionIssue::NotRegistered,
                });
            };
            if metadata.kind() != ResourceKind::Material {
                return Err(SceneRenderError::UnresolvedMaterial {
                    entity_id,
                    resource_id,
                    issue: SceneMaterialResolutionIssue::WrongResourceKind {
                        actual: metadata.kind(),
                    },
                });
            }
            let revision = material_cache
                .revision(resource_id)
                .ok_or(SceneRenderError::MissingAssetRevision { resource_id })?;
            if self
                .materials
                .get(&resource_id)
                .is_some_and(|cached| cached.revision == revision)
            {
                continue;
            }

            let material =
                material_cache
                    .get(resource_id)
                    .ok_or(SceneRenderError::UnresolvedMaterial {
                        entity_id,
                        resource_id,
                        issue: SceneMaterialResolutionIssue::NotLoaded,
                    })?;
            let diffuse_texture = material.diffuse_texture();
            let render_data = zyne_graphics::MaterialData::new(
                material.ambient(),
                material.diffuse(),
                material.specular(),
                material.shininess(),
            );
            let created = sync_revisioned_gpu(&mut self.materials, resource_id, revision, || {
                Ok::<_, SceneRenderError>(graphics.create_material(&render_data))
            })?;
            if created {
                self.material_textures.insert(resource_id, diffuse_texture);
            }
            uploaded += usize::from(created);
        }

        // Drop GPU allocations and texture mappings for materials no longer
        // assigned in the active scene. Do this only after every active
        // material has synchronized successfully.
        retain_active_resources(&mut self.materials, &synchronized);
        retain_active_resources(&mut self.material_textures, &synchronized);

        Ok(uploaded)
    }

    /// Uploads referenced diffuse textures once and reuses shared GPU allocations.
    ///
    /// Call after material synchronization so assignments are up to date.
    ///
    /// # Errors
    ///
    /// Returns an error when a diffuse reference cannot be resolved or GPU upload fails.
    pub fn sync_textures(
        &mut self,
        graphics: &GraphicsContext,
        scene: &Scene,
        registry: &AssetRegistry,
        _material_cache: &AssetCache<BlinnPhongMaterial>,
        texture_cache: &AssetCache<TextureData>,
    ) -> Result<usize, SceneRenderError> {
        let references = collect_scene_texture_references(scene, &self.material_textures);
        let mut synchronized = HashSet::new();
        let mut required = Vec::new();

        // Resolve the complete active set before mutating GPU residency. A
        // missing reference therefore cannot prune otherwise valid allocations.
        for (entity_id, material_id, resource_id) in references {
            if !synchronized.insert(resource_id) {
                continue;
            }
            let Some(metadata) = registry.find(resource_id) else {
                return Err(SceneRenderError::UnresolvedTexture {
                    entity_id,
                    material_id,
                    resource_id,
                    issue: SceneTextureResolutionIssue::NotRegistered,
                });
            };
            if metadata.kind() != ResourceKind::Texture {
                return Err(SceneRenderError::UnresolvedTexture {
                    entity_id,
                    material_id,
                    resource_id,
                    issue: SceneTextureResolutionIssue::WrongResourceKind {
                        actual: metadata.kind(),
                    },
                });
            }
            let revision = texture_cache
                .revision(resource_id)
                .ok_or(SceneRenderError::MissingAssetRevision { resource_id })?;
            if texture_cache.get(resource_id).is_none() {
                return Err(SceneRenderError::MissingCpuTexture { resource_id });
            }
            required.push((resource_id, revision));
        }

        sync_revisioned_resources(&mut self.textures, required, |resource_id| {
            let data = texture_cache
                .get(resource_id)
                .ok_or(SceneRenderError::MissingCpuTexture { resource_id })?;
            let color_space = match data.color_space() {
                zyne_assets::TextureColorSpace::Srgb => TextureColorSpace::Srgb,
                zyne_assets::TextureColorSpace::Linear => TextureColorSpace::Linear,
            };
            graphics
                .create_texture(data.width(), data.height(), color_space, data.pixels())
                .map_err(SceneRenderError::Graphics)
        })
    }

    /// Removes a GPU diffuse texture upload and returns whether one was resident.
    pub fn unload_texture(&mut self, resource_id: ResourceId) -> bool {
        remove_cached_resource(&mut self.textures, resource_id)
    }

    /// Removes a GPU material upload and returns whether one was resident.
    pub fn unload_material(&mut self, resource_id: ResourceId) -> bool {
        self.material_textures.remove(&resource_id);
        self.materials.remove(&resource_id).is_some()
    }

    /// Returns the number of GPU material uploads owned by this renderer.
    #[must_use]
    pub fn len(&self) -> usize {
        self.materials.len()
    }

    /// Returns whether this renderer has no uploaded materials.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty()
    }
}

impl SceneMeshRenderer {
    /// Replaces the imported-model entities omitted from subsequent render extraction.
    ///
    /// This is a render-only filter. It does not mutate the scene or animation state.
    pub fn set_hidden_imported_entities(
        &mut self,
        entities: impl IntoIterator<Item = SceneEntityId>,
    ) {
        self.hidden_imported_entities.clear();
        self.hidden_imported_entities.extend(entities);
    }

    /// Creates an empty scene mesh renderer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uploads referenced mesh assets that are not resident on the GPU yet.
    ///
    /// Only references registered as `ResourceKind::Mesh` are considered.
    /// Existing GPU uploads are retained and reused.
    ///
    /// # Errors
    ///
    /// Returns an error when a registered mesh has no loaded CPU data or GPU
    /// upload fails.
    pub fn sync_meshes(
        &mut self,
        graphics: &GraphicsContext,
        scene: &Scene,
        registry: &AssetRegistry,
        mesh_cache: &AssetCache<MeshData>,
    ) -> Result<usize, SceneRenderError> {
        let mut uploaded = 0;
        for (resource_id, _) in collect_scene_mesh_instances(scene, registry)? {
            let revision = mesh_cache
                .revision(resource_id)
                .ok_or(SceneRenderError::MissingAssetRevision { resource_id })?;
            let created = sync_revisioned_gpu(&mut self.meshes, resource_id, revision, || {
                let data = mesh_cache
                    .get(resource_id)
                    .ok_or(SceneRenderError::MissingCpuMesh { resource_id })?;
                graphics
                    .create_mesh(data)
                    .map_err(SceneRenderError::Graphics)
            })?;
            uploaded += usize::from(created);
        }
        Ok(uploaded)
    }

    /// Uploads converted primitive meshes referenced by active imported-model bindings.
    ///
    /// Imported primitive mesh IDs are not ordinary scene mesh references, so
    /// they must be synchronized explicitly before calling `render_imported_models`.
    /// Shared primitive resources are uploaded only once, even when multiple
    /// entities reference the same imported model.
    ///
    /// # Errors
    ///
    /// Returns an error when a bound primitive has no loaded CPU mesh data or
    /// its GPU upload fails.
    pub fn sync_imported_model_meshes(
        &mut self,
        graphics: &GraphicsContext,
        scene: &Scene,
        bindings: &ImportedModelBindingRegistry,
        mesh_cache: &AssetCache<MeshData>,
    ) -> Result<usize, SceneRenderError> {
        let active_bindings = collect_active_imported_bindings(scene, bindings);
        let required_meshes = collect_imported_primitive_mesh_ids(active_bindings);

        // Resolve every CPU-side dependency before issuing the first GPU upload.
        // This prevents a late missing asset from leaving a partially synchronized
        // imported model set. Stable ordering also makes upload behavior reproducible.
        let mut required_meshes = required_meshes
            .into_iter()
            .map(|resource_id| {
                let revision = mesh_cache
                    .revision(resource_id)
                    .ok_or(SceneRenderError::MissingAssetRevision { resource_id })?;
                if mesh_cache.get(resource_id).is_none() {
                    return Err(SceneRenderError::MissingCpuMesh { resource_id });
                }
                Ok((resource_id, revision))
            })
            .collect::<Result<Vec<_>, SceneRenderError>>()?;
        required_meshes.sort_unstable_by_key(|(resource_id, _)| *resource_id.as_uuid().as_bytes());

        sync_revisioned_resources_retaining_inactive(
            &mut self.meshes,
            required_meshes,
            |resource_id| {
                let data = mesh_cache
                    .get(resource_id)
                    .ok_or(SceneRenderError::MissingCpuMesh { resource_id })?;
                graphics
                    .create_mesh(data)
                    .map_err(SceneRenderError::Graphics)
            },
        )
    }

    /// Draws scene mesh instances using their persistent material assignments.
    ///
    /// Instances are grouped by mesh and material so shared combinations use
    /// one instanced indexed draw while different materials remain independent.
    ///
    /// # Errors
    ///
    /// Returns an error when a mesh or material has not been uploaded or the
    /// graphics context cannot render the frame.
    pub fn render_scene_with_materials(
        &self,
        materials: &SceneMaterialRenderer,
        graphics: &mut GraphicsContext,
        scene: &Scene,
        registry: &AssetRegistry,
        camera: Option<&Camera3d>,
    ) -> Result<FrameOutcome, SceneRenderError> {
        let mut draw_instances = Vec::new();
        for (mesh_id, material_id, matrix) in
            collect_scene_mesh_material_world_instances(scene, registry)?
        {
            if !self.meshes.contains_key(&mesh_id) {
                return Err(SceneRenderError::MissingGpuMesh {
                    resource_id: mesh_id,
                });
            }
            if let Some(resource_id) = material_id {
                if !materials.materials.contains_key(&resource_id) {
                    return Err(SceneRenderError::MissingGpuMaterial { resource_id });
                }
            }
            let texture_id =
                material_id.and_then(|id| materials.material_textures.get(&id).copied().flatten());
            if let Some(resource_id) = texture_id {
                if !materials.textures.contains_key(&resource_id) {
                    return Err(SceneRenderError::MissingGpuTexture { resource_id });
                }
            }
            draw_instances.push((mesh_id, material_id, texture_id, matrix));
        }
        let grouped = group_scene_draw_matrices(draw_instances);

        let mut groups: Vec<_> = grouped.into_iter().collect();
        groups.sort_unstable_by_key(|((mesh_id, material_id, texture_id), _)| {
            (
                *mesh_id.as_uuid().as_bytes(),
                material_id.map_or([0; 16], |id| *id.as_uuid().as_bytes()),
                texture_id.map_or([0; 16], |id| *id.as_uuid().as_bytes()),
            )
        });
        let batches: Vec<_> = groups
            .iter()
            .map(|((mesh_id, material_id, texture_id), matrices)| {
                let mesh = self
                    .meshes
                    .get(mesh_id)
                    .ok_or(SceneRenderError::MissingGpuMesh {
                        resource_id: *mesh_id,
                    })?;
                let material = material_id
                    .map(|resource_id| {
                        materials
                            .materials
                            .get(&resource_id)
                            .ok_or(SceneRenderError::MissingGpuMaterial { resource_id })
                    })
                    .transpose()?;
                let texture = texture_id
                    .map(|resource_id| {
                        materials
                            .textures
                            .get(&resource_id)
                            .ok_or(SceneRenderError::MissingGpuTexture { resource_id })
                    })
                    .transpose()?;
                match (material, texture) {
                    (Some(material), Some(texture)) => {
                        Ok(MeshRenderBatch::with_material_texture_and_matrices(
                            &mesh.resource,
                            matrices,
                            &material.resource,
                            &texture.resource,
                        ))
                    }
                    (Some(material), None) => Ok(MeshRenderBatch::with_material_and_matrices(
                        &mesh.resource,
                        matrices,
                        &material.resource,
                    )),
                    (None, Some(texture)) => Ok(MeshRenderBatch::with_texture_and_matrices(
                        &mesh.resource,
                        matrices,
                        &texture.resource,
                    )),
                    (None, None) => Ok(MeshRenderBatch::with_matrices(&mesh.resource, matrices)),
                }
            })
            .collect::<Result<_, SceneRenderError>>()?;

        let lighting = collect_scene_lighting(scene);
        graphics
            .render_frame_with_mesh_batches_and_lighting(camera, &batches, &lighting)
            .map_err(SceneRenderError::Graphics)
    }

    /// Removes a GPU mesh upload and returns whether one was resident.
    pub fn unload_mesh(&mut self, resource_id: ResourceId) -> bool {
        self.meshes.remove(&resource_id).is_some()
    }

    /// Returns the number of GPU mesh uploads owned by this renderer.
    #[must_use]
    pub fn len(&self) -> usize {
        self.meshes.len()
    }

    /// Returns whether this renderer has no uploaded meshes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }

    /// Synchronizes imported primitive meshes and renders their bound instances.
    ///
    /// This convenience entry point enforces the required upload-before-submit
    /// ordering. It returns the number of newly uploaded or refreshed primitive
    /// meshes together with the rendered frame outcome. Material and texture
    /// resources must already be synchronized when entity assignments use them.
    ///
    /// # Errors
    ///
    /// Returns an error if a primitive mesh cannot be synchronized, an imported
    /// model instance cannot be resolved, a referenced GPU material/texture is
    /// unavailable, or the graphics backend cannot render the frame.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_and_render_imported_models(
        &mut self,
        materials: &SceneMaterialRenderer,
        graphics: &mut GraphicsContext,
        scene: &Scene,
        imported_assets: &HashMap<ResourceId, ImportedAsset>,
        bindings: &ImportedModelBindingRegistry,
        poses: &ImportedModelPoseRegistry,
        mesh_cache: &AssetCache<MeshData>,
        camera: Option<&Camera3d>,
    ) -> Result<(usize, FrameOutcome), SceneRenderError> {
        let uploaded = self.sync_imported_model_meshes(graphics, scene, bindings, mesh_cache)?;
        let outcome = self.render_imported_models(
            materials,
            graphics,
            scene,
            imported_assets,
            bindings,
            poses,
            camera,
        )?;
        Ok((uploaded, outcome))
    }

    /// Renders imported model instances using their independent evaluated poses.
    ///
    /// Imported assets are keyed by their model resource ID. Each bound entity is
    /// resolved into primitive draws, and each primitive receives its own matrix
    /// and (when skinned) validated joint palette. Entity-level material assignments
    /// are retained; source glTF material indices are not inferred here.
    ///
    /// This entry point renders bound imported-model entities only. Ordinary scene
    /// mesh entities continue to use the existing scene rendering entry points.
    ///
    /// # Errors
    ///
    /// Returns an error when an imported asset, pose, GPU resource, or palette is
    /// unavailable/invalid, or when the graphics backend cannot render the frame.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub fn render_imported_models(
        &self,
        materials: &SceneMaterialRenderer,
        graphics: &mut GraphicsContext,
        scene: &Scene,
        imported_assets: &HashMap<ResourceId, ImportedAsset>,
        bindings: &ImportedModelBindingRegistry,
        poses: &ImportedModelPoseRegistry,
        camera: Option<&Camera3d>,
    ) -> Result<FrameOutcome, SceneRenderError> {
        struct PreparedDraw {
            mesh_id: ResourceId,
            matrices: [[[f32; 4]; 4]; 1],
            palette: Option<JointPalette>,
            material_id: Option<ResourceId>,
            texture_id: Option<ResourceId>,
        }

        let mut prepared = Vec::new();
        for entity_id in scene.entity_ids() {
            if self.hidden_imported_entities.contains(&entity_id) {
                continue;
            }
            let Some(binding) = bindings.get(entity_id) else {
                continue;
            };
            let imported = imported_assets.get(&binding.model_resource_id()).ok_or(
                SceneRenderError::MissingImportedModelAsset {
                    model_resource_id: binding.model_resource_id(),
                },
            )?;
            let pose = poses
                .get(entity_id)
                .ok_or(SceneRenderError::MissingImportedModelPose { entity_id })?;
            let entity_world = scene
                .entity_world_transform(entity_id)
                .ok_or(SceneRenderError::MissingSceneWorldTransform { entity_id })?;
            let draws = binding
                .resolve_primitive_draws(imported, pose)
                .map_err(|issue| SceneRenderError::ImportedModelDrawResolution {
                    entity_id,
                    issue,
                })?;
            let material_id = scene.entity_material_reference(entity_id);
            if let Some(resource_id) = material_id {
                if !materials.materials.contains_key(&resource_id) {
                    return Err(SceneRenderError::MissingGpuMaterial { resource_id });
                }
            }
            let texture_id =
                material_id.and_then(|id| materials.material_textures.get(&id).copied().flatten());
            if let Some(resource_id) = texture_id {
                if !materials.textures.contains_key(&resource_id) {
                    return Err(SceneRenderError::MissingGpuTexture { resource_id });
                }
            }

            for draw in draws {
                let mesh_id = draw.primitive_mesh_resource_id();
                if !self.meshes.contains_key(&mesh_id) {
                    return Err(SceneRenderError::MissingGpuMesh {
                        resource_id: mesh_id,
                    });
                }
                let matrix = multiply_affine_matrices(entity_world, *draw.node_global_transform());
                let palette = draw
                    .joint_palette()
                    .map(JointPalette::new)
                    .transpose()
                    .map_err(|issue| SceneRenderError::InvalidJointPalette { entity_id, issue })?;
                prepared.push(PreparedDraw {
                    mesh_id,
                    matrices: [matrix],
                    palette,
                    material_id,
                    texture_id,
                });
            }
        }

        let batches = prepared
            .iter()
            .map(|draw| {
                let mesh =
                    self.meshes
                        .get(&draw.mesh_id)
                        .ok_or(SceneRenderError::MissingGpuMesh {
                            resource_id: draw.mesh_id,
                        })?;
                let material = draw
                    .material_id
                    .map(|resource_id| {
                        materials
                            .materials
                            .get(&resource_id)
                            .ok_or(SceneRenderError::MissingGpuMaterial { resource_id })
                    })
                    .transpose()?;
                let texture = draw
                    .texture_id
                    .map(|resource_id| {
                        materials
                            .textures
                            .get(&resource_id)
                            .ok_or(SceneRenderError::MissingGpuTexture { resource_id })
                    })
                    .transpose()?;
                let batch = match (material, texture) {
                    (Some(material), Some(texture)) => {
                        MeshRenderBatch::with_material_texture_and_matrices(
                            &mesh.resource,
                            &draw.matrices,
                            &material.resource,
                            &texture.resource,
                        )
                    }
                    (Some(material), None) => MeshRenderBatch::with_material_and_matrices(
                        &mesh.resource,
                        &draw.matrices,
                        &material.resource,
                    ),
                    (None, Some(texture)) => MeshRenderBatch::with_texture_and_matrices(
                        &mesh.resource,
                        &draw.matrices,
                        &texture.resource,
                    ),
                    (None, None) => MeshRenderBatch::with_matrices(&mesh.resource, &draw.matrices),
                };
                Ok(match draw.palette.as_ref() {
                    Some(palette) => batch.with_joint_palette(palette),
                    None => batch,
                })
            })
            .collect::<Result<Vec<_>, SceneRenderError>>()?;

        let lighting = collect_scene_lighting(scene);
        graphics
            .render_frame_with_mesh_batches_and_lighting(camera, &batches, &lighting)
            .map_err(SceneRenderError::Graphics)
    }
    /// Draws every scene entity that references a resident mesh asset.
    ///
    /// Entities sharing one mesh are grouped into one instanced indexed draw.
    /// Meshes are submitted in deterministic resource-ID order.
    ///
    /// # Errors
    ///
    /// Returns an error when a referenced mesh has not been uploaded or the
    /// graphics context cannot render the frame.
    pub fn render_scene(
        &self,
        graphics: &mut GraphicsContext,
        scene: &Scene,
        registry: &AssetRegistry,
        camera: Option<&Camera3d>,
    ) -> Result<FrameOutcome, SceneRenderError> {
        let mut grouped: HashMap<ResourceId, Vec<[[f32; 4]; 4]>> = HashMap::new();
        for (resource_id, matrix) in collect_scene_mesh_world_instances(scene, registry)? {
            if !self.meshes.contains_key(&resource_id) {
                return Err(SceneRenderError::MissingGpuMesh { resource_id });
            }
            grouped.entry(resource_id).or_default().push(matrix);
        }

        let mut groups: Vec<_> = grouped.into_iter().collect();
        groups.sort_unstable_by_key(|(id, _)| *id.as_uuid().as_bytes());
        let batches: Vec<_> = groups
            .iter()
            .map(|(resource_id, transforms)| {
                self.meshes
                    .get(resource_id)
                    .map(|mesh| MeshRenderBatch::with_matrices(&mesh.resource, transforms))
                    .ok_or(SceneRenderError::MissingGpuMesh {
                        resource_id: *resource_id,
                    })
            })
            .collect::<Result<_, _>>()?;

        let lighting = collect_scene_lighting(scene);
        graphics
            .render_frame_with_mesh_batches_and_lighting(camera, &batches, &lighting)
            .map_err(SceneRenderError::Graphics)
    }
}

fn collect_scene_material_references(scene: &Scene) -> Vec<(SceneEntityId, ResourceId)> {
    scene
        .entity_ids()
        .into_iter()
        .filter_map(|entity_id| {
            scene
                .entity_material_reference(entity_id)
                .map(|resource_id| (entity_id, resource_id))
        })
        .collect()
}

fn collect_scene_texture_references(
    scene: &Scene,
    material_textures: &HashMap<ResourceId, Option<ResourceId>>,
) -> Vec<(SceneEntityId, ResourceId, ResourceId)> {
    let mut seen = HashSet::new();
    collect_scene_material_references(scene)
        .into_iter()
        .filter_map(|(entity_id, material_id)| {
            let texture_id = material_textures.get(&material_id).copied().flatten()?;
            seen.insert(texture_id)
                .then_some((entity_id, material_id, texture_id))
        })
        .collect()
}

fn remove_cached_resource<T>(cache: &mut HashMap<ResourceId, T>, resource_id: ResourceId) -> bool {
    cache.remove(&resource_id).is_some()
}

fn retain_active_resources<T>(
    cache: &mut HashMap<ResourceId, T>,
    active_resources: &HashSet<ResourceId>,
) {
    cache.retain(|resource_id, _| active_resources.contains(resource_id));
}

/// Errors produced while synchronizing or rendering scene meshes.
#[derive(Debug)]
pub enum SceneRenderError {
    /// A scene asset reference is absent from the persistent asset registry.
    UnregisteredAssetReference {
        entity_id: SceneEntityId,
        resource_id: ResourceId,
    },
    /// A referenced mesh is registered but its CPU cache value is not loaded.
    MissingCpuMesh { resource_id: ResourceId },
    /// A referenced asset has no content revision in its typed CPU cache.
    MissingAssetRevision { resource_id: ResourceId },
    /// A referenced mesh has not been uploaded to this renderer.
    MissingGpuMesh { resource_id: ResourceId },
    /// A scene material reference could not be resolved from the CPU asset cache.
    UnresolvedMaterial {
        entity_id: SceneEntityId,
        resource_id: ResourceId,
        issue: SceneMaterialResolutionIssue,
    },
    /// A referenced material has not been uploaded to this renderer.
    MissingGpuMaterial { resource_id: ResourceId },
    /// A referenced texture has no loaded CPU payload.
    MissingCpuTexture { resource_id: ResourceId },
    /// A referenced texture has not been uploaded to the GPU.
    MissingGpuTexture { resource_id: ResourceId },
    /// A diffuse texture reference could not be resolved.
    UnresolvedTexture {
        entity_id: SceneEntityId,
        material_id: ResourceId,
        resource_id: ResourceId,
        issue: SceneTextureResolutionIssue,
    },
    /// An imported model instance has no corresponding decoded source asset.
    MissingImportedModelAsset { model_resource_id: ResourceId },
    /// An imported model entity has no evaluated pose snapshot.
    MissingImportedModelPose { entity_id: SceneEntityId },
    /// An imported model entity has no scene world transform.
    MissingSceneWorldTransform { entity_id: SceneEntityId },
    /// Imported source data could not be resolved into primitive draws.
    ImportedModelDrawResolution {
        entity_id: SceneEntityId,
        issue: ImportedModelDrawResolutionError,
    },
    /// A resolved joint palette cannot be uploaded by the GPU skinning path.
    InvalidJointPalette {
        entity_id: SceneEntityId,
        issue: JointPaletteError,
    },
    /// The graphics backend rejected an upload or frame.
    Graphics(GraphicsError),
}

impl fmt::Display for SceneRenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnregisteredAssetReference {
                entity_id,
                resource_id,
            } => write!(
                formatter,
                "asset reference {resource_id} on entity {entity_id:?} is not registered"
            ),
            Self::MissingCpuMesh { resource_id } => {
                write!(
                    formatter,
                    "mesh asset {resource_id} is not loaded in the CPU cache"
                )
            }
            Self::MissingAssetRevision { resource_id } => write!(
                formatter,
                "asset {resource_id} has no content revision in its CPU cache"
            ),
            Self::MissingGpuMesh { resource_id } => {
                write!(
                    formatter,
                    "mesh asset {resource_id} has not been uploaded to the GPU"
                )
            }
            Self::UnresolvedMaterial {
                entity_id,
                resource_id,
                issue,
            } => write!(
                formatter,
                "material {resource_id} assigned to entity {entity_id:?} could not be resolved: {issue:?}"
            ),
            Self::MissingGpuMaterial { resource_id } => write!(
                formatter,
                "material asset {resource_id} has not been uploaded to the GPU"
            ),
            Self::MissingCpuTexture { resource_id } => write!(
                formatter,
                "texture asset {resource_id} is not loaded in the CPU cache"
            ),
            Self::MissingGpuTexture { resource_id } => write!(
                formatter,
                "texture asset {resource_id} has not been uploaded to the GPU"
            ),
            Self::UnresolvedTexture {
                entity_id,
                material_id,
                resource_id,
                issue,
            } => write!(
                formatter,
                "diffuse texture {resource_id} referenced by material {material_id} on entity {entity_id:?} could not be resolved: {issue:?}"
            ),
            Self::MissingImportedModelAsset { model_resource_id } => write!(
                formatter,
                "imported model asset {model_resource_id} is not available to the renderer"
            ),
            Self::MissingImportedModelPose { entity_id } => write!(
                formatter,
                "imported model entity {entity_id:?} has no evaluated pose"
            ),
            Self::MissingSceneWorldTransform { entity_id } => write!(
                formatter,
                "imported model entity {entity_id:?} has no scene world transform"
            ),
            Self::ImportedModelDrawResolution { entity_id, issue } => write!(
                formatter,
                "imported model entity {entity_id:?} could not resolve primitive draws: {issue}"
            ),
            Self::InvalidJointPalette { entity_id, issue } => write!(
                formatter,
                "imported model entity {entity_id:?} has an invalid GPU joint palette: {issue}"
            ),
            Self::Graphics(error) => write!(formatter, "scene rendering failed: {error}"),
        }
    }
}

impl std::error::Error for SceneRenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Graphics(error) => Some(error),
            Self::ImportedModelDrawResolution { issue, .. } => Some(issue),
            Self::InvalidJointPalette { issue, .. } => Some(issue),
            Self::UnregisteredAssetReference { .. }
            | Self::MissingCpuMesh { .. }
            | Self::MissingAssetRevision { .. }
            | Self::MissingGpuMesh { .. }
            | Self::UnresolvedMaterial { .. }
            | Self::MissingGpuMaterial { .. }
            | Self::MissingCpuTexture { .. }
            | Self::MissingGpuTexture { .. }
            | Self::UnresolvedTexture { .. }
            | Self::MissingImportedModelAsset { .. }
            | Self::MissingImportedModelPose { .. }
            | Self::MissingSceneWorldTransform { .. } => None,
        }
    }
}

/// Multiplies column-major affine matrices using column-vector semantics.
fn multiply_affine_matrices(left: [[f32; 4]; 4], right: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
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
#[cfg(test)]
mod active_imported_binding_tests {
    use zyne_assets::{
        AssetMetadata, AssetRegistry, ImportedAsset, ImportedMesh, ImportedNode, ImportedPrimitive,
        ImporterSettings, ProjectRelativePath, ResourceKind,
    };
    use zyne_core::ResourceId;
    use zyne_math::Transform3d;
    use zyne_scene::{Scene, SceneEntityId};

    use crate::{
        ImportedModelBindingRegistry, ImportedModelInstanceBinding, ImportedModelNodeBinding,
    };

    use super::collect_active_imported_bindings;

    fn register(registry: &mut AssetRegistry, id: ResourceId, kind: ResourceKind, path: &str) {
        registry
            .register(
                AssetMetadata::new(
                    id,
                    path,
                    kind,
                    ProjectRelativePath::new(path).unwrap(),
                    ImporterSettings::new("test", 1).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
    }

    #[test]
    fn ignores_despawned_and_unbound_entities_when_collecting_active_bindings() {
        let model_id = ResourceId::new();
        let mesh_id = ResourceId::new();
        let mut assets = AssetRegistry::new();
        register(
            &mut assets,
            model_id,
            ResourceKind::Model,
            "models/test.glb",
        );
        register(&mut assets, mesh_id, ResourceKind::Mesh, "meshes/test.mesh");

        let imported = ImportedAsset {
            meshes: vec![ImportedMesh {
                index: 0,
                name: None,
                primitives: vec![ImportedPrimitive {
                    index: 0,
                    material_index: None,
                    positions: vec![[0.0, 0.0, 0.0]; 3],
                    normals: None,
                    tex_coords_0: None,
                    joint_indices: None,
                    joint_weights: None,
                    indices: vec![0, 1, 2],
                }],
            }],
            nodes: vec![ImportedNode {
                index: 0,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ],
                mesh_index: Some(0),
                skin_index: None,
            }],
            ..ImportedAsset::default()
        };

        let mut scene = Scene::new("Active Imported Bindings").unwrap();
        let active_entity = scene
            .spawn_entity("Active", Transform3d::identity())
            .unwrap();
        let despawned_entity = scene
            .spawn_entity("Despawned", Transform3d::identity())
            .unwrap();
        let unbound_entity = scene
            .spawn_entity("Unbound", Transform3d::identity())
            .unwrap();

        let make_binding = |entity_id: SceneEntityId| {
            ImportedModelInstanceBinding::new(
                entity_id,
                model_id,
                vec![ImportedModelNodeBinding::new(0, 0, None, vec![mesh_id])],
            )
        };
        let mut bindings = ImportedModelBindingRegistry::new();
        bindings
            .register(make_binding(active_entity), &imported, &assets)
            .unwrap();
        bindings
            .register(make_binding(despawned_entity), &imported, &assets)
            .unwrap();
        scene.despawn_entity(despawned_entity);

        let active = collect_active_imported_bindings(&scene, &bindings);

        assert_eq!(active.len(), 1);
        assert_eq!(active[0].entity_id(), active_entity);
        assert_ne!(active[0].entity_id(), unbound_entity);
        assert_eq!(bindings.len(), 2);
    }
}

#[cfg(test)]
mod imported_mesh_collection_tests {
    use zyne_core::ResourceId;
    use zyne_scene::SceneEntityId;

    use crate::{ImportedModelInstanceBinding, ImportedModelNodeBinding};

    use super::collect_imported_primitive_mesh_ids;

    fn binding(mesh_ids: Vec<ResourceId>) -> ImportedModelInstanceBinding {
        ImportedModelInstanceBinding::new(
            SceneEntityId::new(),
            ResourceId::new(),
            vec![
                ImportedModelNodeBinding::new(0, 0, None, mesh_ids.clone()),
                ImportedModelNodeBinding::new(1, 1, None, mesh_ids),
            ],
        )
    }

    #[test]
    fn deduplicates_shared_primitive_resources_across_instances_and_nodes() {
        let shared = ResourceId::new();
        let first_only = ResourceId::new();
        let second_only = ResourceId::new();
        let first = binding(vec![shared, first_only]);
        let second = binding(vec![shared, second_only]);

        let collected = collect_imported_primitive_mesh_ids([&first, &second]);

        assert_eq!(collected.len(), 3);
        assert!(collected.contains(&shared));
        assert!(collected.contains(&first_only));
        assert!(collected.contains(&second_only));
    }

    #[test]
    fn returns_empty_collection_when_no_active_bindings_exist() {
        let collected = collect_imported_primitive_mesh_ids([]);

        assert_eq!(collected, Vec::<ResourceId>::new());
    }
}

#[cfg(test)]
mod imported_model_matrix_tests {
    use super::multiply_affine_matrices;

    #[test]
    fn composes_entity_and_node_translation_in_column_vector_order() {
        let entity_world = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [10.0, 20.0, 30.0, 1.0],
        ];
        let node_global = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [1.0, 2.0, 3.0, 1.0],
        ];

        let combined = multiply_affine_matrices(entity_world, node_global);

        assert_eq!(combined[3], [11.0, 22.0, 33.0, 1.0]);
    }

    #[test]
    fn composes_node_translation_through_entity_scale_and_rotation_basis() {
        let entity_world = [
            [0.0, 2.0, 0.0, 0.0],
            [-3.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 4.0, 0.0],
            [5.0, 6.0, 7.0, 1.0],
        ];
        let node_global = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];

        let combined = multiply_affine_matrices(entity_world, node_global);

        assert_eq!(combined[3], [-4.0, 10.0, 23.0, 1.0]);
        assert_eq!(combined[0], entity_world[0]);
        assert_eq!(combined[1], entity_world[1]);
        assert_eq!(combined[2], entity_world[2]);
    }

    #[test]
    fn matrix_composition_preserves_affine_shear() {
        let entity_world = [
            [1.0, 0.25, 0.0, 0.0],
            [0.5, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let node_global = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [2.0, 3.0, 4.0, 1.0],
        ];

        let combined = multiply_affine_matrices(entity_world, node_global);

        assert_eq!(combined[0], entity_world[0]);
        assert_eq!(combined[1], entity_world[1]);
        assert_eq!(combined[3], [3.5, 3.5, 4.0, 1.0]);
    }
}

fn collect_scene_lighting(scene: &Scene) -> LightingData {
    let mut lighting = LightingData::with_ambient([0.30, 0.30, 0.32]);
    for entity_id in scene.entity_ids() {
        let Some(transform) = scene.entity_transform(entity_id) else {
            continue;
        };
        let rotation = zyne_math::Transform3d::new([0.0; 3], transform.rotation(), [1.0; 3])
            .expect("scene transforms contain validated rotations")
            .to_matrix();

        if let Some(light) = scene.entity_directional_light(entity_id) {
            lighting.directional_lights.push(DirectionalLightData {
                direction: transform_direction(rotation, light.direction()),
                color: light.color(),
                intensity: light.intensity(),
            });
        }
        if let Some(light) = scene.entity_point_light(entity_id) {
            lighting.point_lights.push(PointLightData {
                position: transform.translation(),
                color: light.color(),
                intensity: light.intensity(),
                range: light.range(),
            });
        }
        if let Some(light) = scene.entity_spot_light(entity_id) {
            lighting.spot_lights.push(SpotLightData {
                position: transform.translation(),
                direction: transform_direction(rotation, light.direction()),
                color: light.color(),
                intensity: light.intensity(),
                range: light.range(),
                inner_angle: light.inner_angle(),
                outer_angle: light.outer_angle(),
            });
        }
    }
    lighting
}

fn transform_direction(matrix: [[f32; 4]; 4], direction: [f32; 3]) -> [f32; 3] {
    let transformed = [
        matrix[0][0] * direction[0] + matrix[1][0] * direction[1] + matrix[2][0] * direction[2],
        matrix[0][1] * direction[0] + matrix[1][1] * direction[1] + matrix[2][1] * direction[2],
        matrix[0][2] * direction[0] + matrix[1][2] * direction[1] + matrix[2][2] * direction[2],
    ];
    let length = transformed
        .iter()
        .map(|component| component * component)
        .sum::<f32>()
        .sqrt();
    if length > f32::EPSILON {
        transformed.map(|component| component / length)
    } else {
        direction
    }
}

fn collect_scene_mesh_instances(
    scene: &Scene,
    registry: &AssetRegistry,
) -> Result<Vec<(ResourceId, zyne_math::Transform3d)>, SceneRenderError> {
    validate_scene_asset_registry_references(scene, registry)?;
    let mut instances = Vec::new();
    for entity_id in scene.entity_ids() {
        let Some(transform) = scene.entity_transform(entity_id) else {
            continue;
        };
        let Some(references) = scene.entity_asset_references(entity_id) else {
            continue;
        };
        for resource_id in references {
            if registry
                .find(*resource_id)
                .is_some_and(|metadata| metadata.kind() == ResourceKind::Mesh)
            {
                instances.push((*resource_id, transform));
            }
        }
    }
    instances.sort_by_key(|(id, _)| *id.as_uuid().as_bytes());
    Ok(instances)
}

#[allow(clippy::type_complexity)]
fn collect_scene_mesh_world_instances(
    scene: &Scene,
    registry: &AssetRegistry,
) -> Result<Vec<(ResourceId, [[f32; 4]; 4])>, SceneRenderError> {
    validate_scene_asset_registry_references(scene, registry)?;
    let mut instances = Vec::new();
    for entity_id in scene.entity_ids() {
        let Some(matrix) = scene.entity_world_transform(entity_id) else {
            continue;
        };
        let Some(references) = scene.entity_asset_references(entity_id) else {
            continue;
        };
        for resource_id in references {
            if registry
                .find(*resource_id)
                .is_some_and(|metadata| metadata.kind() == ResourceKind::Mesh)
            {
                instances.push((*resource_id, matrix));
            }
        }
    }
    instances.sort_unstable_by_key(|(id, _)| *id.as_uuid().as_bytes());
    Ok(instances)
}

#[allow(clippy::type_complexity)]
fn group_scene_draw_matrices(
    instances: impl IntoIterator<
        Item = (
            ResourceId,
            Option<ResourceId>,
            Option<ResourceId>,
            [[f32; 4]; 4],
        ),
    >,
) -> HashMap<(ResourceId, Option<ResourceId>, Option<ResourceId>), Vec<[[f32; 4]; 4]>> {
    let mut grouped = HashMap::new();
    for (mesh_id, material_id, texture_id, matrix) in instances {
        grouped
            .entry((mesh_id, material_id, texture_id))
            .or_insert_with(Vec::new)
            .push(matrix);
    }
    grouped
}

#[allow(clippy::type_complexity)]
fn collect_scene_mesh_material_world_instances(
    scene: &Scene,
    registry: &AssetRegistry,
) -> Result<Vec<(ResourceId, Option<ResourceId>, [[f32; 4]; 4])>, SceneRenderError> {
    validate_scene_asset_registry_references(scene, registry)?;
    let mut instances = Vec::new();
    for entity_id in scene.entity_ids() {
        let Some(matrix) = scene.entity_world_transform(entity_id) else {
            continue;
        };
        let Some(references) = scene.entity_asset_references(entity_id) else {
            continue;
        };
        let material_id = scene.entity_material_reference(entity_id);
        for resource_id in references {
            if registry
                .find(*resource_id)
                .is_some_and(|metadata| metadata.kind() == ResourceKind::Mesh)
            {
                instances.push((*resource_id, material_id, matrix));
            }
        }
    }
    instances.sort_by_key(|(mesh_id, material_id, _)| {
        (
            *mesh_id.as_uuid().as_bytes(),
            material_id.map_or([0; 16], |id| *id.as_uuid().as_bytes()),
        )
    });
    Ok(instances)
}

fn validate_scene_asset_registry_references(
    scene: &Scene,
    registry: &AssetRegistry,
) -> Result<(), SceneRenderError> {
    for entity_id in scene.entity_ids() {
        let Some(references) = scene.entity_asset_references(entity_id) else {
            continue;
        };
        for &resource_id in references {
            if registry.find(resource_id).is_none() {
                return Err(SceneRenderError::UnregisteredAssetReference {
                    entity_id,
                    resource_id,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::type_complexity)]
fn group_scene_draw_instances(
    instances: impl IntoIterator<
        Item = (
            ResourceId,
            Option<ResourceId>,
            Option<ResourceId>,
            zyne_math::Transform3d,
        ),
    >,
) -> HashMap<(ResourceId, Option<ResourceId>, Option<ResourceId>), Vec<zyne_math::Transform3d>> {
    let mut grouped = HashMap::new();
    for (mesh_id, material_id, texture_id, transform) in instances {
        grouped
            .entry((mesh_id, material_id, texture_id))
            .or_insert_with(Vec::new)
            .push(transform);
    }
    grouped
}

#[cfg(test)]
#[allow(clippy::type_complexity)]
fn collect_scene_mesh_material_instances(
    scene: &Scene,
    registry: &AssetRegistry,
) -> Result<Vec<(ResourceId, Option<ResourceId>, zyne_math::Transform3d)>, SceneRenderError> {
    validate_scene_asset_registry_references(scene, registry)?;
    let mut instances = Vec::new();
    for entity_id in scene.entity_ids() {
        let Some(transform) = scene.entity_transform(entity_id) else {
            continue;
        };
        let Some(references) = scene.entity_asset_references(entity_id) else {
            continue;
        };
        let material_id = scene.entity_material_reference(entity_id);
        for resource_id in references {
            if registry
                .find(*resource_id)
                .is_some_and(|metadata| metadata.kind() == ResourceKind::Mesh)
            {
                instances.push((*resource_id, material_id, transform));
            }
        }
    }
    instances.sort_unstable_by_key(|(mesh_id, material_id, _)| {
        (
            *mesh_id.as_uuid().as_bytes(),
            material_id.map_or([0; 16], |id| *id.as_uuid().as_bytes()),
        )
    });
    Ok(instances)
}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AssetMetadata, AssetRegistry, ImporterSettings, ProjectRelativePath, ResourceKind,
    };
    use zyne_core::ResourceId;
    use zyne_math::Transform3d;
    use zyne_scene::Scene;

    use super::{
        RevisionedGpu, collect_scene_material_references, collect_scene_mesh_instances,
        collect_scene_mesh_material_instances, collect_scene_mesh_world_instances,
        collect_scene_texture_references, remove_cached_resource, retain_active_resources,
        sync_revisioned_gpu, sync_revisioned_resources,
        sync_revisioned_resources_retaining_inactive,
    };
    use std::collections::{HashMap, HashSet};

    fn register(registry: &mut AssetRegistry, id: ResourceId, kind: ResourceKind, path: &str) {
        registry
            .register(
                AssetMetadata::new(
                    id,
                    path,
                    kind,
                    ProjectRelativePath::new(path).unwrap(),
                    ImporterSettings::new("test", 1).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
    }

    #[test]
    fn material_reconciliation_tracks_reassignment_and_entity_despawn() {
        let mut scene = Scene::new("Material Cache Lifecycle").unwrap();
        let first = scene
            .spawn_entity("First", Transform3d::identity())
            .unwrap();
        let second = scene
            .spawn_entity("Second", Transform3d::identity())
            .unwrap();
        let first_material = ResourceId::new();
        let second_material = ResourceId::new();
        let stale_material = ResourceId::new();
        scene.set_entity_material_reference(first, Some(first_material));
        scene.set_entity_material_reference(second, Some(second_material));

        let mut cache = HashMap::from([
            (first_material, "first"),
            (second_material, "second"),
            (stale_material, "stale"),
        ]);
        let active = collect_scene_material_references(&scene)
            .into_iter()
            .map(|(_, material_id)| material_id)
            .collect();

        retain_active_resources(&mut cache, &active);
        assert_eq!(cache.len(), 2);
        assert!(cache.contains_key(&first_material));
        assert!(cache.contains_key(&second_material));
        assert!(!cache.contains_key(&stale_material));

        scene.set_entity_material_reference(first, None);
        scene.despawn_entity(second);
        let active = collect_scene_material_references(&scene)
            .into_iter()
            .map(|(_, material_id)| material_id)
            .collect();
        retain_active_resources(&mut cache, &active);

        assert!(cache.is_empty());
    }

    #[test]
    fn shared_texture_remains_until_its_final_active_material_reference_is_removed() {
        let mut scene = Scene::new("Shared Texture Lifecycle").unwrap();
        let first = scene
            .spawn_entity("First", Transform3d::identity())
            .unwrap();
        let second = scene
            .spawn_entity("Second", Transform3d::identity())
            .unwrap();
        let first_material = ResourceId::new();
        let second_material = ResourceId::new();
        let shared_texture = ResourceId::new();
        let orphan_texture = ResourceId::new();
        scene.set_entity_material_reference(first, Some(first_material));
        scene.set_entity_material_reference(second, Some(second_material));

        let material_textures = HashMap::from([
            (first_material, Some(shared_texture)),
            (second_material, Some(shared_texture)),
        ]);
        let mut textures = HashMap::from([
            (shared_texture, "shared GPU texture"),
            (orphan_texture, "orphan GPU texture"),
        ]);

        let active: HashSet<_> = collect_scene_texture_references(&scene, &material_textures)
            .into_iter()
            .map(|(_, _, texture_id)| texture_id)
            .collect();
        retain_active_resources(&mut textures, &active);
        assert_eq!(textures.len(), 1);
        assert!(textures.contains_key(&shared_texture));

        scene.set_entity_material_reference(first, None);
        let active: HashSet<_> = collect_scene_texture_references(&scene, &material_textures)
            .into_iter()
            .map(|(_, _, texture_id)| texture_id)
            .collect();
        assert_eq!(active, HashSet::from([shared_texture]));

        scene.despawn_entity(second);
        let active: HashSet<_> = collect_scene_texture_references(&scene, &material_textures)
            .into_iter()
            .map(|(_, _, texture_id)| texture_id)
            .collect();
        retain_active_resources(&mut textures, &active);
        assert!(textures.is_empty());
    }

    #[test]
    fn material_texture_reassignment_uses_only_the_current_scene_assignment() {
        let mut scene = Scene::new("Texture Reassignment").unwrap();
        let entity = scene
            .spawn_entity("Textured", Transform3d::identity())
            .unwrap();
        let old_material = ResourceId::new();
        let new_material = ResourceId::new();
        let old_texture = ResourceId::new();
        let new_texture = ResourceId::new();
        scene.set_entity_material_reference(entity, Some(old_material));

        let material_textures = HashMap::from([
            (old_material, Some(old_texture)),
            (new_material, Some(new_texture)),
        ]);
        let old_references = collect_scene_texture_references(&scene, &material_textures);
        assert_eq!(old_references.len(), 1);
        assert_eq!(old_references[0].2, old_texture);

        scene.set_entity_material_reference(entity, Some(new_material));
        let new_references = collect_scene_texture_references(&scene, &material_textures);
        assert_eq!(new_references.len(), 1);
        assert_eq!(new_references[0].1, new_material);
        assert_eq!(new_references[0].2, new_texture);
    }

    #[test]
    fn active_resource_reconciliation_removes_only_unreferenced_entries() {
        let retained = ResourceId::new();
        let shared = ResourceId::new();
        let stale = ResourceId::new();
        let mut cache = HashMap::from([
            (retained, "active material"),
            (shared, "shared texture"),
            (stale, "orphaned allocation"),
        ]);
        let active = HashSet::from([retained, shared]);

        retain_active_resources(&mut cache, &active);

        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&retained), Some(&"active material"));
        assert_eq!(cache.get(&shared), Some(&"shared texture"));
        assert!(!cache.contains_key(&stale));
    }

    #[test]
    fn revisioned_gpu_sync_skips_upload_when_revision_is_unchanged() {
        let id = ResourceId::new();
        let mut cache = HashMap::from([(
            id,
            RevisionedGpu {
                revision: 4,
                resource: "existing",
            },
        )]);
        let mut create_called = false;

        let created = sync_revisioned_gpu(&mut cache, id, 4, || {
            create_called = true;
            Ok::<_, &'static str>("replacement")
        })
        .unwrap();

        assert!(!created);
        assert!(!create_called);
        assert_eq!(cache.get(&id).unwrap().resource, "existing");
        assert_eq!(cache.get(&id).unwrap().revision, 4);
    }

    #[test]
    fn revisioned_gpu_sync_replaces_resource_when_revision_changes() {
        let id = ResourceId::new();
        let mut cache = HashMap::from([(
            id,
            RevisionedGpu {
                revision: 4,
                resource: "old",
            },
        )]);

        let created =
            sync_revisioned_gpu(&mut cache, id, 5, || Ok::<_, &'static str>("new")).unwrap();

        assert!(created);
        assert_eq!(cache.get(&id).unwrap().resource, "new");
        assert_eq!(cache.get(&id).unwrap().revision, 5);
    }

    #[test]
    fn revisioned_gpu_sync_preserves_old_resource_when_upload_fails() {
        let id = ResourceId::new();
        let mut cache = HashMap::from([(
            id,
            RevisionedGpu {
                revision: 4,
                resource: "valid-old-resource",
            },
        )]);

        let result = sync_revisioned_gpu(&mut cache, id, 5, || {
            Err::<&str, _>("simulated upload failure")
        });

        assert_eq!(result, Err("simulated upload failure"));
        assert_eq!(cache.get(&id).unwrap().resource, "valid-old-resource");
        assert_eq!(cache.get(&id).unwrap().revision, 4);
    }

    #[test]
    fn revisioned_gpu_sync_keeps_cache_empty_when_first_upload_fails() {
        let id = ResourceId::new();
        let mut cache = HashMap::new();

        let result = sync_revisioned_gpu(&mut cache, id, 1, || {
            Err::<&str, _>("simulated upload failure")
        });

        assert_eq!(result, Err("simulated upload failure"));
        assert!(!cache.contains_key(&id));
    }

    #[test]
    fn texture_sync_deduplicates_shared_ids_and_reuses_unchanged_gpu_allocations() {
        let shared = ResourceId::new();
        let mut cache = HashMap::new();
        let mut upload_count = 0;

        let uploaded = sync_revisioned_resources(&mut cache, [(shared, 3), (shared, 3)], |_| {
            upload_count += 1;
            Ok::<_, &'static str>("shared GPU texture")
        })
        .unwrap();

        assert_eq!(uploaded, 1);
        assert_eq!(upload_count, 1);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&shared).unwrap().revision, 3);

        let uploaded = sync_revisioned_resources(&mut cache, [(shared, 3)], |_| {
            upload_count += 1;
            Ok::<_, &'static str>("unneeded replacement")
        })
        .unwrap();

        assert_eq!(uploaded, 0);
        assert_eq!(upload_count, 1);
        assert_eq!(cache.get(&shared).unwrap().resource, "shared GPU texture");
    }

    #[test]
    fn texture_sync_replaces_changed_revision_and_prunes_after_last_reference() {
        let shared = ResourceId::new();
        let orphan = ResourceId::new();
        let mut cache = HashMap::from([
            (
                shared,
                RevisionedGpu {
                    revision: 1,
                    resource: "old shared texture",
                },
            ),
            (
                orphan,
                RevisionedGpu {
                    revision: 1,
                    resource: "orphan texture",
                },
            ),
        ]);

        let uploaded = sync_revisioned_resources(&mut cache, [(shared, 2)], |_| {
            Ok::<_, &'static str>("updated shared texture")
        })
        .unwrap();

        assert_eq!(uploaded, 1);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&shared).unwrap().revision, 2);
        assert_eq!(
            cache.get(&shared).unwrap().resource,
            "updated shared texture"
        );
        assert!(!cache.contains_key(&orphan));

        let uploaded =
            sync_revisioned_resources::<&str, &'static str>(&mut cache, std::iter::empty(), |_| {
                unreachable!("no active texture should be uploaded")
            })
            .unwrap();

        assert_eq!(uploaded, 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn texture_sync_keeps_shared_allocation_until_final_reference_is_removed() {
        let shared = ResourceId::new();
        let mut cache = HashMap::new();
        let mut upload_count = 0;

        let uploaded = sync_revisioned_resources(&mut cache, [(shared, 1), (shared, 1)], |_| {
            upload_count += 1;
            Ok::<_, &'static str>("one shared allocation")
        })
        .unwrap();
        assert_eq!(uploaded, 1);
        assert_eq!(cache.len(), 1);

        let uploaded = sync_revisioned_resources(&mut cache, [(shared, 1)], |_| {
            upload_count += 1;
            Ok::<_, &'static str>("duplicate allocation")
        })
        .unwrap();
        assert_eq!(uploaded, 0);
        assert_eq!(cache.len(), 1);
        assert_eq!(upload_count, 1);

        sync_revisioned_resources::<&str, &'static str>(&mut cache, std::iter::empty(), |_| {
            unreachable!("no active texture should be uploaded")
        })
        .unwrap();
        assert!(cache.is_empty());
    }

    #[test]
    fn texture_sync_failure_preserves_old_allocation_and_skips_pruning() {
        let retained = ResourceId::new();
        let stale = ResourceId::new();
        let mut cache = HashMap::from([
            (
                retained,
                RevisionedGpu {
                    revision: 4,
                    resource: "valid old allocation",
                },
            ),
            (
                stale,
                RevisionedGpu {
                    revision: 1,
                    resource: "still resident until successful reconciliation",
                },
            ),
        ]);

        let result = sync_revisioned_resources(&mut cache, [(retained, 5)], |_| {
            Err::<&str, _>("simulated GPU upload failure")
        });

        assert_eq!(result, Err("simulated GPU upload failure"));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&retained).unwrap().revision, 4);
        assert_eq!(
            cache.get(&retained).unwrap().resource,
            "valid old allocation"
        );
        assert!(cache.contains_key(&stale));
    }

    #[test]
    fn resource_sync_stages_all_uploads_before_committing_replacements() {
        let first = ResourceId::new();
        let second = ResourceId::new();
        let mut cache = HashMap::from([
            (
                first,
                RevisionedGpu {
                    revision: 1,
                    resource: "first old allocation",
                },
            ),
            (
                second,
                RevisionedGpu {
                    revision: 1,
                    resource: "second old allocation",
                },
            ),
        ]);
        let mut attempts = Vec::new();

        let result = sync_revisioned_resources_retaining_inactive(
            &mut cache,
            [(first, 2), (second, 2)],
            |resource_id| {
                attempts.push(resource_id);
                if resource_id == second {
                    Err("simulated second GPU upload failure")
                } else {
                    Ok("first staged replacement")
                }
            },
        );

        assert_eq!(result, Err("simulated second GPU upload failure"));
        assert_eq!(attempts, vec![first, second]);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&first).unwrap().revision, 1);
        assert_eq!(cache.get(&first).unwrap().resource, "first old allocation");
        assert_eq!(cache.get(&second).unwrap().revision, 1);
        assert_eq!(
            cache.get(&second).unwrap().resource,
            "second old allocation"
        );
    }

    #[test]
    fn imported_resource_sync_reuses_unchanged_revisions_and_refreshes_changed_ones() {
        let imported = ResourceId::new();
        let unrelated = ResourceId::new();
        let mut cache = HashMap::from([
            (
                imported,
                RevisionedGpu {
                    revision: 3,
                    resource: "existing imported primitive",
                },
            ),
            (
                unrelated,
                RevisionedGpu {
                    revision: 9,
                    resource: "ordinary scene mesh",
                },
            ),
        ]);
        let mut upload_count = 0;

        let uploaded =
            sync_revisioned_resources_retaining_inactive(&mut cache, [(imported, 3)], |_| {
                upload_count += 1;
                Ok::<_, &'static str>("unneeded upload")
            })
            .unwrap();

        assert_eq!(uploaded, 0);
        assert_eq!(upload_count, 0);
        assert_eq!(
            cache.get(&imported).unwrap().resource,
            "existing imported primitive"
        );
        assert_eq!(
            cache.get(&unrelated).unwrap().resource,
            "ordinary scene mesh"
        );

        let uploaded =
            sync_revisioned_resources_retaining_inactive(&mut cache, [(imported, 4)], |_| {
                upload_count += 1;
                Ok::<_, &'static str>("refreshed imported primitive")
            })
            .unwrap();

        assert_eq!(uploaded, 1);
        assert_eq!(upload_count, 1);
        assert_eq!(cache.get(&imported).unwrap().revision, 4);
        assert_eq!(
            cache.get(&imported).unwrap().resource,
            "refreshed imported primitive"
        );
        assert_eq!(
            cache.get(&unrelated).unwrap().resource,
            "ordinary scene mesh"
        );
    }

    #[test]
    fn imported_resource_sync_keeps_unrelated_scene_mesh_allocations() {
        let imported = ResourceId::new();
        let ordinary_scene_mesh = ResourceId::new();
        let mut cache = HashMap::from([(
            ordinary_scene_mesh,
            RevisionedGpu {
                revision: 7,
                resource: "ordinary scene mesh",
            },
        )]);

        let uploaded =
            sync_revisioned_resources_retaining_inactive(&mut cache, [(imported, 1)], |_| {
                Ok::<_, &'static str>("imported primitive mesh")
            })
            .unwrap();

        assert_eq!(uploaded, 1);
        assert_eq!(cache.len(), 2);
        assert_eq!(
            cache.get(&ordinary_scene_mesh).unwrap().resource,
            "ordinary scene mesh"
        );
        assert_eq!(
            cache.get(&imported).unwrap().resource,
            "imported primitive mesh"
        );
    }

    #[test]
    fn explicit_texture_unload_removes_only_the_requested_gpu_allocation() {
        let first = ResourceId::new();
        let second = ResourceId::new();
        let mut cache = HashMap::from([(first, "first"), (second, "second")]);

        assert!(remove_cached_resource(&mut cache, first));
        assert!(!remove_cached_resource(&mut cache, first));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get(&second), Some(&"second"));
    }

    #[test]
    fn extracts_mesh_instances_and_ignores_non_mesh_references() {
        let mut scene = Scene::new("Mesh Extraction").unwrap();
        let first = scene
            .spawn_entity(
                "First",
                Transform3d::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        let second = scene
            .spawn_entity(
                "Second",
                Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();

        let mesh_id = ResourceId::new();
        let texture_id = ResourceId::new();
        let mut registry = AssetRegistry::new();
        register(&mut registry, mesh_id, ResourceKind::Mesh, "mesh.glb");
        register(
            &mut registry,
            texture_id,
            ResourceKind::Texture,
            "texture.png",
        );

        scene
            .set_entity_asset_references(first, &[mesh_id, texture_id])
            .unwrap();
        scene
            .set_entity_asset_references(second, &[mesh_id])
            .unwrap();

        let instances = collect_scene_mesh_instances(&scene, &registry).unwrap();
        assert_eq!(instances.len(), 2);
        assert!(instances.iter().all(|(id, _)| *id == mesh_id));
        assert!(instances.iter().any(|(_, transform)| {
            transform
                .translation()
                .iter()
                .zip([1.0, 0.0, 0.0])
                .all(|(actual, expected)| (actual - expected).abs() < 1.0e-6)
        }));
        assert!(instances.iter().any(|(_, transform)| {
            transform
                .translation()
                .iter()
                .zip([2.0, 0.0, 0.0])
                .all(|(actual, expected)| (actual - expected).abs() < 1.0e-6)
        }));
    }

    #[test]
    fn extracts_hierarchy_world_matrix_without_decomposing_shear() {
        let mut scene = Scene::new("Hierarchy Matrix Extraction").unwrap();
        let parent = scene
            .spawn_entity(
                "Parent",
                Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [2.0, 1.0, 1.0]).unwrap(),
            )
            .unwrap();
        let child = scene
            .spawn_entity(
                "Child",
                Transform3d::new(
                    [0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.382_683_43, 0.923_879_5],
                    [1.0; 3],
                )
                .unwrap(),
            )
            .unwrap();
        scene.set_entity_parent(child, Some(parent)).unwrap();

        let mesh_id = ResourceId::new();
        let mut registry = AssetRegistry::new();
        register(&mut registry, mesh_id, ResourceKind::Mesh, "hierarchy.mesh");
        scene
            .set_entity_asset_references(child, &[mesh_id])
            .unwrap();

        let instances = collect_scene_mesh_world_instances(&scene, &registry).unwrap();
        assert_eq!(instances.len(), 1);
        assert_eq!(instances[0].0, mesh_id);
        let matrix = instances[0].1;
        let column_dot =
            matrix[0][0] * matrix[1][0] + matrix[0][1] * matrix[1][1] + matrix[0][2] * matrix[1][2];
        assert!(
            column_dot.abs() > 0.1,
            "composed non-uniform scale and rotation should preserve shear"
        );
        assert!((matrix[3][0] - 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn extracts_mesh_instances_with_distinct_material_assignments() {
        let mut scene = Scene::new("Mesh Material Extraction").unwrap();
        let first = scene
            .spawn_entity("First", Transform3d::identity())
            .unwrap();
        let second = scene
            .spawn_entity("Second", Transform3d::identity())
            .unwrap();
        let mesh_id = ResourceId::new();
        let first_material = ResourceId::new();
        let second_material = ResourceId::new();
        let mut registry = AssetRegistry::new();
        register(&mut registry, mesh_id, ResourceKind::Mesh, "shared.mesh");
        scene
            .set_entity_asset_references(first, &[mesh_id])
            .unwrap();
        scene
            .set_entity_asset_references(second, &[mesh_id])
            .unwrap();
        scene.set_entity_material_reference(first, Some(first_material));
        scene.set_entity_material_reference(second, Some(second_material));

        let instances = collect_scene_mesh_material_instances(&scene, &registry).unwrap();

        assert_eq!(instances.len(), 2);
        assert!(instances.iter().all(|(id, _, _)| *id == mesh_id));
        let materials: Vec<_> = instances
            .iter()
            .filter_map(|(_, material_id, _)| *material_id)
            .collect();
        assert_eq!(materials.len(), 2);
        assert!(materials.contains(&first_material));
        assert!(materials.contains(&second_material));
    }

    #[test]
    fn draw_grouping_keeps_distinct_texture_bindings_separate() {
        use super::group_scene_draw_instances;

        let mesh_id = ResourceId::new();
        let material_id = ResourceId::new();
        let first_texture = ResourceId::new();
        let second_texture = ResourceId::new();
        let first_transform =
            Transform3d::new([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let second_transform =
            Transform3d::new([2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();

        let grouped = group_scene_draw_instances([
            (
                mesh_id,
                Some(material_id),
                Some(first_texture),
                first_transform,
            ),
            (
                mesh_id,
                Some(material_id),
                Some(first_texture),
                second_transform,
            ),
            (
                mesh_id,
                Some(material_id),
                Some(second_texture),
                Transform3d::identity(),
            ),
        ]);

        assert_eq!(grouped.len(), 2);
        assert_eq!(
            grouped
                .get(&(mesh_id, Some(material_id), Some(first_texture)))
                .map(Vec::len),
            Some(2)
        );
        assert_eq!(
            grouped
                .get(&(mesh_id, Some(material_id), Some(second_texture)))
                .map(Vec::len),
            Some(1)
        );
    }

    #[test]
    fn draw_grouping_preserves_checker_fallback_as_distinct_binding() {
        use super::group_scene_draw_instances;

        let mesh_id = ResourceId::new();
        let material_id = ResourceId::new();
        let texture_id = ResourceId::new();
        let grouped = group_scene_draw_instances([
            (mesh_id, Some(material_id), None, Transform3d::identity()),
            (
                mesh_id,
                Some(material_id),
                Some(texture_id),
                Transform3d::identity(),
            ),
        ]);

        assert_eq!(grouped.len(), 2);
        assert!(grouped.contains_key(&(mesh_id, Some(material_id), None)));
        assert!(grouped.contains_key(&(mesh_id, Some(material_id), Some(texture_id))));
    }

    #[test]
    fn directional_shadow_owner_follows_scene_creation_order() {
        use zyne_scene::DirectionalLight;

        let mut scene = Scene::new("Directional Shadow Order").unwrap();
        let key = scene
            .spawn_entity("Key Light", Transform3d::identity())
            .unwrap();
        let fill = scene
            .spawn_entity("Fill Light", Transform3d::identity())
            .unwrap();
        scene.set_entity_directional_light(
            key,
            Some(DirectionalLight::new([0.0, -1.0, 0.0], [1.0; 3], 2.0).unwrap()),
        );
        scene.set_entity_directional_light(
            fill,
            Some(DirectionalLight::new([1.0, -1.0, 0.0], [1.0; 3], 0.5).unwrap()),
        );

        let lighting = super::collect_scene_lighting(&scene);

        assert_eq!(lighting.directional_lights.len(), 2);
        assert_eq!(lighting.directional_lights[0].direction, [0.0, -1.0, 0.0]);
        let expected_fill_direction = [
            std::f32::consts::FRAC_1_SQRT_2,
            -std::f32::consts::FRAC_1_SQRT_2,
            0.0,
        ];
        assert!(
            lighting.directional_lights[1]
                .direction
                .iter()
                .zip(expected_fill_direction)
                .all(|(actual, expected)| (actual - expected).abs() < 1.0e-6)
        );
    }

    #[test]
    fn extracts_world_space_directional_point_and_spot_lights() {
        use zyne_scene::{DirectionalLight, PointLight, SpotLight};

        let mut scene = Scene::new("Lighting Extraction").unwrap();
        let entity = scene
            .spawn_entity(
                "Light",
                Transform3d::new(
                    [3.0, 4.0, 5.0],
                    [
                        0.0,
                        std::f32::consts::FRAC_1_SQRT_2,
                        0.0,
                        std::f32::consts::FRAC_1_SQRT_2,
                    ],
                    [1.0; 3],
                )
                .unwrap(),
            )
            .unwrap();
        scene.set_entity_directional_light(
            entity,
            Some(DirectionalLight::new([0.0, 0.0, -1.0], [1.0; 3], 2.0).unwrap()),
        );
        scene.set_entity_point_light(entity, Some(PointLight::new([1.0; 3], 3.0, 8.0).unwrap()));
        scene.set_entity_spot_light(
            entity,
            Some(
                SpotLight::new(
                    [0.0, 0.0, -1.0],
                    [1.0; 3],
                    4.0,
                    10.0,
                    15.0_f32.to_radians(),
                    25.0_f32.to_radians(),
                )
                .unwrap(),
            ),
        );

        let lighting = super::collect_scene_lighting(&scene);
        assert_eq!(lighting.directional_lights.len(), 1);
        assert_eq!(lighting.point_lights.len(), 1);
        assert_eq!(lighting.spot_lights.len(), 1);
        assert_eq!(lighting.point_lights[0].position, [3.0, 4.0, 5.0]);
        assert!((lighting.directional_lights[0].direction[0] + 1.0).abs() < 1.0e-5);
        assert!(lighting.directional_lights[0].direction[2].abs() < 1.0e-5);
        assert!((lighting.spot_lights[0].direction[0] + 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn scene_without_lights_uses_ambient_only_lighting_snapshot() {
        let scene = Scene::new("Ambient Only").unwrap();
        let lighting = super::collect_scene_lighting(&scene);
        assert_eq!(lighting.ambient_color, [0.30, 0.30, 0.32]);
        assert_eq!(lighting.directional_lights.as_slice(), &[]);
        assert_eq!(lighting.point_lights.as_slice(), &[]);
        assert_eq!(lighting.spot_lights.as_slice(), &[]);
    }

    #[test]
    fn reports_unregistered_scene_asset_references_instead_of_silently_ignoring_them() {
        let mut scene = Scene::new("Unregistered Mesh").unwrap();
        let entity = scene.spawn_entity("Prop", Transform3d::identity()).unwrap();
        let missing_id = ResourceId::new();
        scene
            .set_entity_asset_references(entity, &[missing_id])
            .unwrap();

        let error = collect_scene_mesh_instances(&scene, &AssetRegistry::new()).unwrap_err();
        assert!(matches!(
            error,
            super::SceneRenderError::UnregisteredAssetReference {
                entity_id,
                resource_id,
            } if entity_id == entity && resource_id == missing_id
        ));
        assert!(error.to_string().contains(&missing_id.to_string()));
    }
}
