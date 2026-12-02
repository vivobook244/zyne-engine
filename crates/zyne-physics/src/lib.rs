//! Deterministic AABB overlap detection and trigger transition events.
//!
//! This crate reports broad-phase AABB overlaps only. It does not move bodies
//! or resolve solid contacts.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use zyne_math::Aabb3Error;
use zyne_scene::{ColliderKind, Scene, SceneEntityId};

/// Identifies an unordered pair of persistent scene entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColliderPair {
    first: SceneEntityId,
    second: SceneEntityId,
}

impl ColliderPair {
    fn new(left: SceneEntityId, right: SceneEntityId) -> Self {
        if left.as_uuid() <= right.as_uuid() {
            Self {
                first: left,
                second: right,
            }
        } else {
            Self {
                first: right,
                second: left,
            }
        }
    }

    /// Returns the first entity in stable UUID order.
    #[must_use]
    pub const fn first(self) -> SceneEntityId {
        self.first
    }

    /// Returns the second entity in stable UUID order.
    #[must_use]
    pub const fn second(self) -> SceneEntityId {
        self.second
    }
}

impl Ord for ColliderPair {
    fn cmp(&self, other: &Self) -> Ordering {
        self.first
            .as_uuid()
            .cmp(&other.first.as_uuid())
            .then_with(|| self.second.as_uuid().cmp(&other.second.as_uuid()))
    }
}

impl PartialOrd for ColliderPair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Describes whether an overlap is a solid contact candidate or trigger overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapKind {
    /// Both colliders are solid; no physical response is performed.
    SolidContact,
    /// At least one collider is a trigger.
    Trigger,
}

/// Describes a change in an overlapping pair between fixed simulation steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapTransition {
    /// The pair began overlapping during this step.
    Enter,
    /// The pair remained overlapping from the previous step.
    Stay,
    /// The pair stopped overlapping or one of its colliders was removed.
    Exit,
}

/// A deterministic overlap transition for a pair of scene entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapEvent {
    pair: ColliderPair,
    kind: OverlapKind,
    transition: OverlapTransition,
}

impl OverlapEvent {
    /// Returns the stable unordered entity pair.
    #[must_use]
    pub const fn pair(self) -> ColliderPair {
        self.pair
    }

    /// Returns the overlap classification.
    #[must_use]
    pub const fn kind(self) -> OverlapKind {
        self.kind
    }

    /// Returns the transition observed on this fixed step.
    #[must_use]
    pub const fn transition(self) -> OverlapTransition {
        self.transition
    }
}

/// Failure while calculating a collider's world-space bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicsError {
    entity_id: SceneEntityId,
    source: Aabb3Error,
}

impl PhysicsError {
    /// Returns the entity whose collider could not be transformed.
    #[must_use]
    pub const fn entity_id(self) -> SceneEntityId {
        self.entity_id
    }

    /// Returns the underlying AABB transformation error.
    #[must_use]
    pub const fn source(self) -> Aabb3Error {
        self.source
    }
}

impl std::fmt::Display for PhysicsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "failed to transform collider bounds for entity {:?}: {}",
            self.entity_id, self.source
        )
    }
}

impl std::error::Error for PhysicsError {}

/// Stateful overlap detector intended to be stepped once per fixed update.
///
/// Each step reads the scene's current collider snapshot, transforms local
/// bounds into world-space AABBs, and emits transitions in stable pair order.
/// Removed colliders and despawned entities produce an `Exit` event on the
/// next step. Events are transient and are replaced on every call to
/// [`PhysicsWorld::step`].
#[derive(Debug, Default)]
pub struct PhysicsWorld {
    active_pairs: BTreeMap<ColliderPair, OverlapKind>,
    events: Vec<OverlapEvent>,
}

#[derive(Debug, Clone, Copy)]
struct WorldCollider {
    entity_id: SceneEntityId,
    bounds: zyne_math::Aabb3,
    kind: ColliderKind,
    filter: zyne_scene::CollisionFilter,
}

fn find_overlaps(
    world_colliders: &mut [WorldCollider],
) -> (BTreeMap<ColliderPair, OverlapKind>, usize) {
    world_colliders.sort_by(|left, right| {
        left.bounds.min()[0]
            .total_cmp(&right.bounds.min()[0])
            .then_with(|| left.entity_id.as_uuid().cmp(&right.entity_id.as_uuid()))
    });

    let mut current_pairs = BTreeMap::new();
    let mut narrow_phase_checks = 0;

    for left_index in 0..world_colliders.len() {
        let left = world_colliders[left_index];
        let left_max_x = left.bounds.max()[0];

        for right in world_colliders.iter().skip(left_index + 1) {
            if right.bounds.min()[0] > left_max_x {
                break;
            }
            if !left.filter.is_compatible_with(right.filter) {
                continue;
            }

            narrow_phase_checks += 1;
            if !left.bounds.intersects(&right.bounds) {
                continue;
            }

            let kind = if left.kind == ColliderKind::Trigger || right.kind == ColliderKind::Trigger
            {
                OverlapKind::Trigger
            } else {
                OverlapKind::SolidContact
            };
            current_pairs.insert(ColliderPair::new(left.entity_id, right.entity_id), kind);
        }
    }

    (current_pairs, narrow_phase_checks)
}

impl PhysicsWorld {
    /// Creates an empty overlap detector.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates all collider pairs in the scene and updates transition state.
    ///
    /// At least one trigger is required for a `Trigger` overlap; solid-solid
    /// pairs are reported as `SolidContact` candidates. Touching AABB
    /// boundaries count as overlap, following [`Aabb3::intersects`].
    ///
    /// # Errors
    ///
    /// Returns an error if any collider's local bounds overflow while being
    /// transformed to world space. On error, the previous active-pair state
    /// and event list remain unchanged.
    pub fn step(&mut self, scene: &Scene) -> Result<&[OverlapEvent], PhysicsError> {
        let mut world_colliders = Vec::new();
        for snapshot in scene.collider_snapshots() {
            let bounds = snapshot
                .collider
                .local_bounds()
                .transformed(snapshot.transform)
                .map_err(|source| PhysicsError {
                    entity_id: snapshot.entity_id,
                    source,
                })?;
            world_colliders.push(WorldCollider {
                entity_id: snapshot.entity_id,
                bounds,
                kind: snapshot.collider.kind(),
                filter: snapshot.collider.collision_filter(),
            });
        }

        let (current_pairs, _) = find_overlaps(&mut world_colliders);

        let mut next_events = Vec::with_capacity(current_pairs.len() + self.active_pairs.len());
        for (&pair, &kind) in &current_pairs {
            let transition = if self.active_pairs.contains_key(&pair) {
                OverlapTransition::Stay
            } else {
                OverlapTransition::Enter
            };
            next_events.push(OverlapEvent {
                pair,
                kind,
                transition,
            });
        }
        for (&pair, &kind) in &self.active_pairs {
            if !current_pairs.contains_key(&pair) {
                next_events.push(OverlapEvent {
                    pair,
                    kind,
                    transition: OverlapTransition::Exit,
                });
            }
        }

        next_events.sort_by_key(|event| event.pair);
        self.active_pairs = current_pairs;
        self.events = next_events;
        Ok(&self.events)
    }

    /// Returns the events generated by the most recent successful step.
    #[must_use]
    pub fn events(&self) -> &[OverlapEvent] {
        &self.events
    }

    /// Clears all active overlap state and the most recent events.
    pub fn clear(&mut self) {
        self.active_pairs.clear();
        self.events.clear();
    }

    /// Returns the number of currently overlapping pairs.
    #[must_use]
    pub fn active_pair_count(&self) -> usize {
        self.active_pairs.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{OverlapKind, OverlapTransition, PhysicsWorld};
    use std::collections::BTreeMap;
    use zyne_math::{Aabb3, Transform3d};
    use zyne_scene::{Collider3d, ColliderKind, CollisionFilter, Scene, SceneEntityId};

    fn bounds() -> Aabb3 {
        Aabb3::new([-0.5; 3], [0.5; 3]).expect("test bounds should be valid")
    }

    fn add_collider(
        scene: &mut Scene,
        id: u128,
        name: &str,
        x: f32,
        kind: ColliderKind,
    ) -> SceneEntityId {
        add_collider_with_filter(scene, id, name, x, kind, CollisionFilter::default())
    }

    fn add_collider_with_filter(
        scene: &mut Scene,
        id: u128,
        name: &str,
        x: f32,
        kind: ColliderKind,
        filter: CollisionFilter,
    ) -> SceneEntityId {
        let entity_id = SceneEntityId::from_uuid(uuid::Uuid::from_u128(id));
        let transform = Transform3d::new([x, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
            .expect("test transform should be valid");
        scene
            .spawn_entity_with_id(entity_id, name, transform)
            .expect("test entity should spawn");
        scene.set_entity_collider(
            entity_id,
            Some(Collider3d::with_filter(bounds(), kind, filter)),
        );
        entity_id
    }

    fn brute_force_pairs(scene: &Scene) -> BTreeMap<super::ColliderPair, OverlapKind> {
        let snapshots = scene.collider_snapshots();
        let mut pairs = BTreeMap::new();
        for left_index in 0..snapshots.len() {
            for right_index in (left_index + 1)..snapshots.len() {
                let left = snapshots[left_index];
                let right = snapshots[right_index];
                if !left
                    .collider
                    .collision_filter()
                    .is_compatible_with(right.collider.collision_filter())
                {
                    continue;
                }
                let left_bounds = left
                    .collider
                    .local_bounds()
                    .transformed(left.transform)
                    .unwrap();
                let right_bounds = right
                    .collider
                    .local_bounds()
                    .transformed(right.transform)
                    .unwrap();
                if !left_bounds.intersects(&right_bounds) {
                    continue;
                }
                let kind = if left.collider.kind() == ColliderKind::Trigger
                    || right.collider.kind() == ColliderKind::Trigger
                {
                    OverlapKind::Trigger
                } else {
                    OverlapKind::SolidContact
                };
                pairs.insert(
                    super::ColliderPair::new(left.entity_id, right.entity_id),
                    kind,
                );
            }
        }
        pairs
    }

    #[test]
    fn sweep_and_prune_matches_brute_force_for_deterministic_scenes() {
        for seed in 0_u32..12 {
            let mut scene = Scene::new("Generated parity").unwrap();
            for index in 0_u32..48 {
                let id = u128::from(seed * 100 + index + 1);
                let x = f32::from(u8::try_from((index * 17 + seed * 11) % 31).unwrap()) * 0.4 - 5.0;
                let y = f32::from(u8::try_from((index * 7 + seed * 3) % 19).unwrap()) * 0.35 - 3.0;
                let z = f32::from(u8::try_from((index * 13 + seed * 5) % 23).unwrap()) * 0.3 - 3.0;
                let transform =
                    Transform3d::new([x, y, z], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
                let entity = SceneEntityId::from_uuid(uuid::Uuid::from_u128(id));
                scene
                    .spawn_entity_with_id(entity, "Generated", transform)
                    .unwrap();
                let layers = 1_u32 << (index % 4);
                let mask = if index % 5 == 0 {
                    u32::MAX
                } else {
                    1_u32 << ((index + seed) % 4)
                };
                let kind = if index % 3 == 0 {
                    ColliderKind::Trigger
                } else {
                    ColliderKind::Solid
                };
                scene.set_entity_collider(
                    entity,
                    Some(Collider3d::with_filter(
                        bounds(),
                        kind,
                        CollisionFilter::new(layers, mask),
                    )),
                );
            }

            let expected = brute_force_pairs(&scene);
            let mut physics = PhysicsWorld::new();
            physics.step(&scene).unwrap();
            assert_eq!(physics.active_pairs, expected, "seed {seed}");
        }
    }

    #[test]
    fn sweep_and_prune_handles_empty_singleton_and_separated_scenes() {
        let mut physics = PhysicsWorld::new();
        let mut empty = Scene::new("Empty").unwrap();
        assert_eq!(physics.step(&empty).unwrap(), []);

        add_collider(&mut empty, 1, "Only", 0.0, ColliderKind::Solid);
        assert!(physics.step(&empty).unwrap().is_empty());

        add_collider(&mut empty, 2, "Far", 4.0, ColliderKind::Solid);
        assert!(physics.step(&empty).unwrap().is_empty());
    }

    #[test]
    fn sweep_and_prune_preserves_face_edge_and_corner_touching() {
        let mut scene = Scene::new("Touching boundaries").unwrap();
        let base = add_collider(&mut scene, 1, "Base", 0.0, ColliderKind::Trigger);
        let face = add_collider(&mut scene, 2, "Face", 1.0, ColliderKind::Solid);
        let edge = add_collider(&mut scene, 3, "Edge", 1.0, ColliderKind::Solid);
        let corner = add_collider(&mut scene, 4, "Corner", 1.0, ColliderKind::Solid);

        let transform_at =
            |position| Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(face, transform_at([1.0, 0.0, 0.0])));
        assert!(scene.set_entity_transform(edge, transform_at([1.0, 1.0, 0.0])));
        assert!(scene.set_entity_transform(corner, transform_at([1.0, 1.0, 1.0])));

        let mut physics = PhysicsWorld::new();
        let events = physics.step(&scene).unwrap();
        let pairs = events.iter().map(|event| event.pair()).collect::<Vec<_>>();
        assert!(pairs.contains(&super::ColliderPair::new(base, face)));
        assert!(pairs.contains(&super::ColliderPair::new(base, edge)));
        assert!(pairs.contains(&super::ColliderPair::new(base, corner)));
    }

    #[test]
    fn sweep_and_prune_tie_breaks_equal_min_x_by_persistent_uuid() {
        let mut colliders = vec![
            super::WorldCollider {
                entity_id: SceneEntityId::from_uuid(uuid::Uuid::from_u128(9)),
                bounds: bounds(),
                kind: ColliderKind::Solid,
                filter: CollisionFilter::default(),
            },
            super::WorldCollider {
                entity_id: SceneEntityId::from_uuid(uuid::Uuid::from_u128(2)),
                bounds: bounds(),
                kind: ColliderKind::Solid,
                filter: CollisionFilter::default(),
            },
            super::WorldCollider {
                entity_id: SceneEntityId::from_uuid(uuid::Uuid::from_u128(5)),
                bounds: bounds(),
                kind: ColliderKind::Solid,
                filter: CollisionFilter::default(),
            },
        ];

        let _ = super::find_overlaps(&mut colliders);
        let ids = colliders
            .iter()
            .map(|collider| collider.entity_id.as_uuid().as_u128())
            .collect::<Vec<_>>();
        assert_eq!(ids, vec![2, 5, 9]);
    }

    #[test]
    fn sweep_and_prune_is_independent_of_scene_creation_order() {
        let create_scene = |order: &[u128]| {
            let mut scene = Scene::new("Creation order").unwrap();
            for id in order {
                add_collider(&mut scene, *id, "Collider", 0.0, ColliderKind::Trigger);
            }
            scene
        };
        let mut first = PhysicsWorld::new();
        let mut second = PhysicsWorld::new();
        let first_scene = create_scene(&[1, 2, 3, 4]);
        let second_scene = create_scene(&[4, 2, 1, 3]);
        first.step(&first_scene).unwrap();
        second.step(&second_scene).unwrap();
        assert_eq!(first.active_pairs, second.active_pairs);
    }

    #[test]
    fn sweep_and_prune_reduces_narrow_phase_checks_for_sparse_scenes() {
        let mut colliders = Vec::new();
        for index in 0_u128..100 {
            let entity_id = SceneEntityId::from_uuid(uuid::Uuid::from_u128(index + 1));
            let transform = Transform3d::new(
                [f32::from(u8::try_from(index).unwrap()) * 3.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [1.0; 3],
            )
            .unwrap();
            colliders.push(super::WorldCollider {
                entity_id,
                bounds: bounds().transformed(transform).unwrap(),
                kind: ColliderKind::Solid,
                filter: CollisionFilter::default(),
            });
        }

        let (_, narrow_phase_checks) = super::find_overlaps(&mut colliders);
        let brute_force_checks = 100 * 99 / 2;
        assert_eq!(narrow_phase_checks, 0);
        assert!(narrow_phase_checks < brute_force_checks);
    }

    #[test]
    fn reports_enter_stay_and_exit_for_trigger_pairs() {
        let mut scene = Scene::new("Trigger transitions").unwrap();
        let first = add_collider(&mut scene, 1, "Trigger", 0.0, ColliderKind::Trigger);
        let second = add_collider(&mut scene, 2, "Player", 0.5, ColliderKind::Solid);
        let mut physics = PhysicsWorld::new();

        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].pair().first(), first);
        assert_eq!(events[0].pair().second(), second);
        assert_eq!(events[0].kind(), OverlapKind::Trigger);
        assert_eq!(events[0].transition(), OverlapTransition::Enter);

        assert_eq!(
            physics.step(&scene).unwrap()[0].transition(),
            OverlapTransition::Stay
        );

        let moved = Transform3d::new([4.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        assert!(scene.set_entity_transform(second, moved));
        assert_eq!(
            physics.step(&scene).unwrap()[0].transition(),
            OverlapTransition::Exit
        );
        assert_eq!(physics.active_pair_count(), 0);
    }

    #[test]
    fn collision_filters_require_mutual_layer_and_mask_acceptance() {
        let mut scene = Scene::new("Collision filters").unwrap();
        add_collider_with_filter(
            &mut scene,
            1,
            "A",
            0.0,
            ColliderKind::Solid,
            CollisionFilter::new(0b0011, 0b0100),
        );
        add_collider_with_filter(
            &mut scene,
            2,
            "B",
            0.0,
            ColliderKind::Solid,
            CollisionFilter::new(0b0100, 0b0001),
        );
        let mut physics = PhysicsWorld::new();
        assert_eq!(physics.step(&scene).unwrap().len(), 1);

        let second = SceneEntityId::from_uuid(uuid::Uuid::from_u128(2));
        scene.set_entity_collider(
            second,
            Some(Collider3d::with_filter(
                bounds(),
                ColliderKind::Solid,
                CollisionFilter::new(0b0100, 0b1000),
            )),
        );
        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].transition(), OverlapTransition::Exit);
    }

    #[test]
    fn multi_bit_layers_work_and_zero_layer_or_mask_disables_pairs() {
        let mut scene = Scene::new("Layer bitsets").unwrap();
        add_collider_with_filter(
            &mut scene,
            1,
            "A",
            0.0,
            ColliderKind::Solid,
            CollisionFilter::new(0b0110, 0b1000),
        );
        add_collider_with_filter(
            &mut scene,
            2,
            "B",
            0.0,
            ColliderKind::Solid,
            CollisionFilter::new(0b1000, 0b0010),
        );
        let mut physics = PhysicsWorld::new();
        assert_eq!(physics.step(&scene).unwrap().len(), 1);

        let second = SceneEntityId::from_uuid(uuid::Uuid::from_u128(2));
        scene.set_entity_collider(
            second,
            Some(Collider3d::with_filter(
                bounds(),
                ColliderKind::Solid,
                CollisionFilter::new(0, u32::MAX),
            )),
        );
        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].transition(), OverlapTransition::Exit);

        scene.set_entity_collider(
            second,
            Some(Collider3d::with_filter(
                bounds(),
                ColliderKind::Solid,
                CollisionFilter::new(0b1000, 0),
            )),
        );
        assert_eq!(physics.step(&scene).unwrap(), &[]);
    }

    #[test]
    fn changing_filter_away_and_back_emits_exit_then_enter() {
        let mut scene = Scene::new("Filter transitions").unwrap();
        let first = add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Trigger);
        let second = add_collider(&mut scene, 2, "B", 0.0, ColliderKind::Solid);
        let mut physics = PhysicsWorld::new();
        assert_eq!(
            physics.step(&scene).unwrap()[0].transition(),
            OverlapTransition::Enter
        );

        scene.set_entity_collider(
            second,
            Some(Collider3d::with_filter(
                bounds(),
                ColliderKind::Solid,
                CollisionFilter::new(0b0010, 0),
            )),
        );
        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].pair().first(), first);
        assert_eq!(events[0].transition(), OverlapTransition::Exit);

        scene.set_entity_collider(second, Some(Collider3d::new(bounds(), ColliderKind::Solid)));
        assert_eq!(
            physics.step(&scene).unwrap()[0].transition(),
            OverlapTransition::Enter
        );
    }

    #[test]
    fn solid_pairs_are_reported_as_contact_candidates() {
        let mut scene = Scene::new("Solid contacts").unwrap();
        add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Solid);
        add_collider(&mut scene, 2, "B", 0.5, ColliderKind::Solid);
        let mut physics = PhysicsWorld::new();

        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind(), OverlapKind::SolidContact);
        assert_eq!(events[0].transition(), OverlapTransition::Enter);
    }

    #[test]
    fn trigger_pairs_include_two_triggers_and_touching_bounds() {
        let mut scene = Scene::new("Touching triggers").unwrap();
        add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Trigger);
        add_collider(&mut scene, 2, "B", 1.0, ColliderKind::Trigger);
        let mut physics = PhysicsWorld::new();

        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind(), OverlapKind::Trigger);
    }

    #[test]
    fn despawned_or_removed_colliders_emit_exit() {
        let mut scene = Scene::new("Removed collider").unwrap();
        let first = add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Trigger);
        let second = add_collider(&mut scene, 2, "B", 0.0, ColliderKind::Solid);
        let mut physics = PhysicsWorld::new();
        physics.step(&scene).unwrap();

        assert!(scene.despawn_entity(second));
        let events = physics.step(&scene).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].transition(), OverlapTransition::Exit);
        assert_eq!(events[0].pair().first(), first);
        assert_eq!(events[0].pair().second(), second);
    }

    #[test]
    fn orders_events_by_persistent_pair_identity() {
        let mut scene = Scene::new("Stable ordering").unwrap();
        add_collider(&mut scene, 3, "C", 0.0, ColliderKind::Trigger);
        add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Trigger);
        add_collider(&mut scene, 2, "B", 0.0, ColliderKind::Trigger);
        let mut physics = PhysicsWorld::new();

        let events = physics.step(&scene).unwrap();
        let pairs = events.iter().map(|event| event.pair()).collect::<Vec<_>>();
        assert!(pairs.windows(2).all(|window| window[0] < window[1]));
    }

    #[test]
    fn failed_step_preserves_previous_state_and_events() {
        let mut scene = Scene::new("Overflow").unwrap();
        let entity = SceneEntityId::from_uuid(uuid::Uuid::from_u128(1));
        let transform = Transform3d::new([f32::MAX; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        scene
            .spawn_entity_with_id(entity, "Overflow", transform)
            .unwrap();
        scene.set_entity_collider(
            entity,
            Some(Collider3d::new(
                Aabb3::new([f32::MAX; 3], [f32::MAX; 3]).unwrap(),
                ColliderKind::Trigger,
            )),
        );
        let mut physics = PhysicsWorld::new();
        let before = physics.events().to_vec();

        assert!(physics.step(&scene).is_err());
        assert_eq!(physics.events(), before);
        assert_eq!(physics.active_pair_count(), 0);
    }

    #[test]
    fn clear_resets_active_pairs_and_events() {
        let mut scene = Scene::new("Clear").unwrap();
        add_collider(&mut scene, 1, "A", 0.0, ColliderKind::Trigger);
        add_collider(&mut scene, 2, "B", 0.0, ColliderKind::Solid);
        let mut physics = PhysicsWorld::new();
        physics.step(&scene).unwrap();
        assert_eq!(physics.active_pair_count(), 1);

        physics.clear();
        assert_eq!(physics.active_pair_count(), 0);
        assert_eq!(physics.events(), &[]);
    }
}
