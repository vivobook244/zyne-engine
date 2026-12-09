//! Integration coverage for scene-to-imported-animation runtime updates.

use std::collections::HashMap;

use zyne_assets::{
    AnimationInterpolation, AnimationTargetPath, AssetCache, AssetMetadata, AssetRegistry,
    ImportedAnimation, ImportedAnimationChannel, ImportedAnimationOutputs, ImportedAsset,
    ImportedMesh, ImportedNode, ImportedPrimitive, ImportedVector3Keyframe, ImporterSettings,
    ProjectRelativePath, ResourceKind,
};
use zyne_core::ResourceId;
use zyne_math::Transform3d;
use zyne_runtime::{
    CharacterAnimationClipSet, CharacterAnimationStateConfig, CharacterAnimationStateRegistry,
    CharacterMovementSnapshot, ImportedModelAnimationRegistry, ImportedModelBindingRegistry,
    ImportedModelInstanceBinding, ImportedModelNodeBinding, ImportedModelPoseRegistry,
    SceneAnimationData, SceneCharacterAnimationData, SceneCharacterAnimationError,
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

#[test]
#[allow(clippy::too_many_lines)] // Keep the two-stage frame rollback regression in one readable scenario.
fn scene_character_animation_update_rolls_back_all_entities_when_later_entity_fails() {
    let mut imported = animated_asset();
    let template = imported.animations[0].clone();
    imported.animations = (0..5)
        .map(|index| {
            let mut animation = template.clone();
            animation.index = index;
            animation
        })
        .collect();

    let model_id = ResourceId::new();
    let mesh_id = ResourceId::new();
    let mut assets = AssetRegistry::new();
    register_asset(
        &mut assets,
        model_id,
        "Character model",
        ResourceKind::Model,
        "models/character.glb",
    );
    register_asset(
        &mut assets,
        mesh_id,
        "Character mesh",
        ResourceKind::Mesh,
        "meshes/character.mesh",
    );

    let mut imported_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);
    imported_cache.begin_loading(&assets, model_id).unwrap();
    imported_cache
        .complete_loading(&assets, model_id, imported.clone())
        .unwrap();

    let mut scene = Scene::new("Transactional character animation").unwrap();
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
    animations.play(first).unwrap();
    animations.play(second).unwrap();

    let mut states = CharacterAnimationStateRegistry::new();
    for entity in [first, second] {
        states
            .register(
                entity,
                &imported,
                CharacterAnimationStateConfig::default(),
                CharacterAnimationClipSet::new(0, 1, 2, 3, 4),
            )
            .unwrap();
    }

    let movement_snapshots = HashMap::from([(
        first,
        CharacterMovementSnapshot {
            horizontal_speed: 1.0,
            grounded: true,
            vertical_velocity: 0.0,
            jump_requested: false,
        },
    )]);
    let first_pose_before = poses.get(first).unwrap().clone();
    let second_pose_before = poses.get(second).unwrap().clone();
    let first_controller_before = *animations.get(first).unwrap();
    let second_controller_before = *animations.get(second).unwrap();

    let result = SceneCharacterAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
        &mut states,
        &movement_snapshots,
    )
    .update(0.25);

    assert!(matches!(
        result,
        Err(SceneCharacterAnimationError::MissingMovementSnapshot { entity_id })
            if entity_id == second
    ));
    assert_eq!(states.get(first).unwrap().active_state(), None);
    assert_eq!(states.get(second).unwrap().active_state(), None);
    assert_eq!(animations.get(first), Some(&first_controller_before));
    assert_eq!(animations.get(second), Some(&second_controller_before));
    assert_eq!(poses.get(first), Some(&first_pose_before));
    assert_eq!(poses.get(second), Some(&second_pose_before));

    // Both state transitions succeed in the staged registries, but playback
    // advancement fails. The original state, controllers, and poses must still
    // remain untouched.
    let complete_snapshots = HashMap::from([
        (
            first,
            CharacterMovementSnapshot {
                horizontal_speed: 1.0,
                grounded: true,
                vertical_velocity: 0.0,
                jump_requested: false,
            },
        ),
        (
            second,
            CharacterMovementSnapshot {
                horizontal_speed: 0.0,
                grounded: true,
                vertical_velocity: 0.0,
                jump_requested: false,
            },
        ),
    ]);
    let result = SceneCharacterAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
        &mut states,
        &complete_snapshots,
    )
    .update(f32::NAN);

    assert!(matches!(
        result,
        Err(SceneCharacterAnimationError::Animation(
            zyne_runtime::ImportedModelAnimationError::Playback(_)
        ))
    ));
    assert_eq!(states.get(first).unwrap().active_state(), None);
    assert_eq!(states.get(second).unwrap().active_state(), None);
    assert_eq!(animations.get(first), Some(&first_controller_before));
    assert_eq!(animations.get(second), Some(&second_controller_before));
    assert_eq!(poses.get(first), Some(&first_pose_before));
    assert_eq!(poses.get(second), Some(&second_pose_before));
}

#[test]
#[allow(clippy::too_many_lines)]
fn scene_character_animation_update_prunes_despawned_state_and_preserves_live_entities() {
    let mut imported = animated_asset();
    let template = imported.animations[0].clone();
    imported.animations = (0..5)
        .map(|index| {
            let mut animation = template.clone();
            animation.index = index;
            animation
        })
        .collect();

    let model_id = ResourceId::new();
    let mesh_id = ResourceId::new();
    let mut assets = AssetRegistry::new();
    register_asset(
        &mut assets,
        model_id,
        "Character model",
        ResourceKind::Model,
        "models/character.glb",
    );
    register_asset(
        &mut assets,
        mesh_id,
        "Character mesh",
        ResourceKind::Mesh,
        "meshes/character.mesh",
    );

    let mut imported_cache = AssetCache::<ImportedAsset>::new(ResourceKind::Model);
    imported_cache.begin_loading(&assets, model_id).unwrap();
    imported_cache
        .complete_loading(&assets, model_id, imported.clone())
        .unwrap();

    let mut scene = Scene::new("Character animation lifecycle").unwrap();
    let despawned = scene
        .spawn_entity("Despawned character", Transform3d::identity())
        .unwrap();
    let live = scene
        .spawn_entity("Live character", Transform3d::identity())
        .unwrap();

    let mut bindings = ImportedModelBindingRegistry::new();
    register_instance(
        despawned,
        model_id,
        mesh_id,
        &imported,
        &assets,
        &mut bindings,
    );
    register_instance(live, model_id, mesh_id, &imported, &assets, &mut bindings);

    let mut poses = ImportedModelPoseRegistry::new();
    poses.register_bind_pose(despawned, &imported).unwrap();
    poses.register_bind_pose(live, &imported).unwrap();

    let mut animations = ImportedModelAnimationRegistry::new();
    animations
        .register(despawned, &imported, 0, &mut poses)
        .unwrap();
    animations.register(live, &imported, 0, &mut poses).unwrap();

    let mut states = CharacterAnimationStateRegistry::new();
    for entity in [despawned, live] {
        states
            .register(
                entity,
                &imported,
                CharacterAnimationStateConfig::default(),
                CharacterAnimationClipSet::new(0, 1, 2, 3, 4),
            )
            .unwrap();
    }

    let movement_snapshots = HashMap::from([
        (
            despawned,
            CharacterMovementSnapshot {
                horizontal_speed: 1.0,
                grounded: true,
                vertical_velocity: 0.0,
                jump_requested: false,
            },
        ),
        (
            live,
            CharacterMovementSnapshot {
                horizontal_speed: 0.0,
                grounded: true,
                vertical_velocity: 0.0,
                jump_requested: false,
            },
        ),
    ]);

    SceneCharacterAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
        &mut states,
        &movement_snapshots,
    )
    .update(0.1)
    .unwrap();

    assert_eq!(
        states.get(despawned).unwrap().active_state(),
        Some(zyne_runtime::CharacterAnimationState::Walk)
    );
    assert_eq!(
        states.get(live).unwrap().active_state(),
        Some(zyne_runtime::CharacterAnimationState::Idle)
    );

    scene.despawn_entity(despawned);
    let live_snapshots = HashMap::from([(
        live,
        CharacterMovementSnapshot {
            horizontal_speed: 0.0,
            grounded: true,
            vertical_velocity: 0.0,
            jump_requested: false,
        },
    )]);

    SceneCharacterAnimationData::new(
        &scene,
        &bindings,
        &imported_cache,
        &mut animations,
        &mut poses,
        &mut states,
        &live_snapshots,
    )
    .update(0.1)
    .unwrap();

    assert!(states.get(despawned).is_none());
    assert!(animations.get(despawned).is_none());
    assert!(poses.get(despawned).is_none());
    assert_eq!(
        states.get(live).unwrap().active_state(),
        Some(zyne_runtime::CharacterAnimationState::Idle)
    );
    assert!(animations.get(live).is_some());
    assert!(poses.get(live).is_some());
}
