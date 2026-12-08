//! Integration coverage for scene-to-imported-animation runtime updates.

use zyne_assets::{
    AnimationInterpolation, AnimationTargetPath, AssetCache, AssetMetadata, AssetRegistry,
    ImportedAnimation, ImportedAnimationChannel, ImportedAnimationOutputs, ImportedAsset,
    ImportedMesh, ImportedNode, ImportedPrimitive, ImportedVector3Keyframe, ImporterSettings,
    ProjectRelativePath, ResourceKind,
};
use zyne_core::ResourceId;
use zyne_math::Transform3d;
use zyne_runtime::{
    ImportedModelAnimationRegistry, ImportedModelBindingRegistry, ImportedModelInstanceBinding,
    ImportedModelNodeBinding, ImportedModelPoseRegistry, SceneAnimationData,
};
use zyne_scene::{Scene, SceneEntityId};

fn register_asset(
    registry: &mut AssetRegistry,
    id: ResourceId,
    name: &str,
    kind: ResourceKind,
    path: &str,
) {
    registry
        .register(
            AssetMetadata::new(
                id,
                name,
                kind,
                ProjectRelativePath::new(path).unwrap(),
                ImporterSettings::new("integration-test", 1).unwrap(),
            )
            .unwrap(),
        )
        .unwrap();
}

fn animated_asset() -> ImportedAsset {
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    ImportedAsset {
        meshes: vec![ImportedMesh {
            index: 0,
            name: Some("Triangle".to_owned()),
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
            name: Some("AnimatedNode".to_owned()),
            parent_index: None,
            children: Vec::new(),
            local_transform: identity,
            mesh_index: Some(0),
            skin_index: None,
        }],
        animations: vec![ImportedAnimation {
            index: 0,
            name: Some("Move".to_owned()),
            channels: vec![ImportedAnimationChannel {
                index: 0,
                sampler_index: 0,
                target_node_index: 0,
                target_path: AnimationTargetPath::Translation,
                interpolation: AnimationInterpolation::Linear,
                key_times: vec![0.0, 1.0],
                outputs: ImportedAnimationOutputs::Vector3(vec![
                    ImportedVector3Keyframe {
                        in_tangent: None,
                        value: [0.0, 0.0, 0.0],
                        out_tangent: None,
                    },
                    ImportedVector3Keyframe {
                        in_tangent: None,
                        value: [10.0, 0.0, 0.0],
                        out_tangent: None,
                    },
                ]),
            }],
        }],
        ..ImportedAsset::default()
    }
}

fn register_instance(
    entity_id: SceneEntityId,
    model_id: ResourceId,
    mesh_id: ResourceId,
    imported: &ImportedAsset,
    assets: &AssetRegistry,
    bindings: &mut ImportedModelBindingRegistry,
) {
    bindings
        .register(
            ImportedModelInstanceBinding::new(
                entity_id,
                model_id,
                vec![ImportedModelNodeBinding::new(0, 0, None, vec![mesh_id])],
            ),
            imported,
            assets,
        )
        .unwrap();
}

#[test]
fn scene_animation_data_resolves_shared_assets_updates_independent_instances_and_prunes_despawned_entities()
 {
    let imported = animated_asset();
    let model_id = ResourceId::new();
    let mesh_id = ResourceId::new();

    let mut assets = AssetRegistry::new();
    register_asset(
        &mut assets,
        model_id,
        "Animated model",
        ResourceKind::Model,
        "models/animated.glb",
    );
    register_asset(
        &mut assets,
        mesh_id,
        "Animated mesh",
        ResourceKind::Mesh,
        "meshes/animated.mesh",
    );

    let mut imported_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);
    imported_cache.begin_loading(&assets, model_id).unwrap();
    imported_cache
        .complete_loading(&assets, model_id, imported.clone())
        .unwrap();

    let mut scene = Scene::new("Scene animation integration").unwrap();
    let first = scene
        .spawn_entity("First", Transform3d::identity())
        .unwrap();
    let second = scene
        .spawn_entity("Second", Transform3d::identity())
        .unwrap();

    let mut bindings = ImportedModelBindingRegistry::new();
    register_instance(first, model_id, mesh_id, &imported, &assets, &mut bindings);
    register_instance(second, model_id, mesh_id, &imported, &assets, &mut bindings);

    let mut poses = ImportedModelPoseRegistry::new();
    poses.register_bind_pose(first, &imported).unwrap();
    poses.register_bind_pose(second, &imported).unwrap();

    let mut animations = ImportedModelAnimationRegistry::new();
    animations
        .register(first, &imported, 0, &mut poses)
        .unwrap();
    animations
        .register(second, &imported, 0, &mut poses)
        .unwrap();
    animations.set_speed(second, 2.0).unwrap();
    animations.play(first).unwrap();
    animations.play(second).unwrap();

    SceneAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
    )
    .update(0.25)
    .unwrap();

    assert!((poses.get(first).unwrap().local_transforms()[0][3][0] - 2.5).abs() < 1.0e-5);
    assert!((poses.get(second).unwrap().local_transforms()[0][3][0] - 5.0).abs() < 1.0e-5);
    assert_eq!(
        animations.get(first).unwrap().playback().time_seconds(),
        0.25
    );
    assert_eq!(
        animations.get(second).unwrap().playback().time_seconds(),
        0.5
    );

    scene.despawn_entity(second);
    SceneAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
    )
    .update(0.25)
    .unwrap();

    assert!(animations.get(second).is_none());
    assert!(poses.get(second).is_none());
    assert!(animations.get(first).is_some());
    assert!(poses.get(first).is_some());
}

#[test]
fn scene_animation_data_rejects_live_controller_without_model_binding_or_loaded_asset() {
    let imported = animated_asset();
    let mut scene = Scene::new("Missing scene animation asset").unwrap();
    let entity = scene
        .spawn_entity("Animated entity", Transform3d::identity())
        .unwrap();

    let mut poses = ImportedModelPoseRegistry::new();
    poses.register_bind_pose(entity, &imported).unwrap();
    let mut animations = ImportedModelAnimationRegistry::new();
    animations
        .register(entity, &imported, 0, &mut poses)
        .unwrap();

    let bindings = ImportedModelBindingRegistry::new();
    let imported_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);

    let result = SceneAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
    )
    .update(0.25);

    assert_eq!(
        result,
        Err(
            zyne_runtime::ImportedModelAnimationError::AnimationAssetNotProvided {
                entity_id: entity,
            }
        )
    );
}
