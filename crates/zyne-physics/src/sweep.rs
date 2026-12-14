//! Stateless swept-AABB queries against scene solid colliders.
//!
//! Query geometry is axis-aligned and uses the transformed world-space AABBs
//! exposed by scene collider snapshots. This is a conservative broad-phase
//! representation for rotated colliders, not mesh or triangle collision.

use std::cmp::Ordering;

use zyne_math::Aabb3;
use zyne_scene::{ColliderKind, CollisionFilter, Scene, SceneEntityId};

use crate::PhysicsError;

/// A caller-owned AABB swept along a finite world-space displacement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweptAabbQuery {
    center: [f32; 3],
    half_extents: [f32; 3],
    displacement: [f32; 3],
    filter: CollisionFilter,
    ignored_entity: Option<SceneEntityId>,
}

impl SweptAabbQuery {
    /// Creates a query. Geometric values are validated when the query is run.
    #[must_use]
    pub const fn new(
        center: [f32; 3],
        half_extents: [f32; 3],
        displacement: [f32; 3],
        filter: CollisionFilter,
    ) -> Self {
        Self {
            center,
            half_extents,
            displacement,
            filter,
            ignored_entity: None,
        }
    }

    /// Excludes one scene entity, typically the character being followed.
    #[must_use]
    pub const fn ignoring(mut self, entity_id: SceneEntityId) -> Self {
        self.ignored_entity = Some(entity_id);
        self
    }
}

/// Invalid input or collider data encountered by a swept-AABB query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SweptAabbError {
    /// The starting center contains a non-finite component.
    NonFiniteCenter,
    /// A half extent is non-finite or negative.
    InvalidHalfExtents,
    /// The requested displacement contains a non-finite component.
    NonFiniteDisplacement,
    /// The start or expanded collider bounds overflowed.
    InvalidBounds,
    /// A scene collider could not be transformed safely.
    Physics(PhysicsError),
}

impl std::fmt::Display for SweptAabbError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteCenter => formatter.write_str("swept AABB center must be finite"),
            Self::InvalidHalfExtents => {
                formatter.write_str("swept AABB half extents must be finite and non-negative")
            }
            Self::NonFiniteDisplacement => {
                formatter.write_str("swept AABB displacement must be finite")
            }
            Self::InvalidBounds => formatter.write_str("swept AABB bounds overflowed"),
            Self::Physics(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for SweptAabbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Physics(error) => Some(error),
            _ => None,
        }
    }
}

/// The nearest solid collider intersected by a swept-AABB query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweptAabbHit {
    entity_id: SceneEntityId,
    fraction: f32,
    position: [f32; 3],
    normal: [f32; 3],
}

impl SweptAabbHit {
    /// Returns the persistent identity of the hit entity.
    #[must_use]
    pub const fn entity_id(self) -> SceneEntityId {
        self.entity_id
    }

    /// Returns the normalized time of impact along the displacement, in 0..=1.
    #[must_use]
    pub const fn fraction(self) -> f32 {
        self.fraction
    }

    /// Returns the swept AABB center at the time of impact.
    #[must_use]
    pub const fn position(self) -> [f32; 3] {
        self.position
    }

    /// Returns the deterministic axis-aligned contact normal.
    #[must_use]
    pub const fn normal(self) -> [f32; 3] {
        self.normal
    }
}

fn point_inside_strict(point: [f32; 3], bounds: Aabb3) -> bool {
    point.iter().enumerate().all(|(axis, coordinate)| {
        *coordinate > bounds.min()[axis] && *coordinate < bounds.max()[axis]
    })
}

fn initial_overlap_normal(point: [f32; 3], bounds: Aabb3) -> [f32; 3] {
    let mut selected_axis = 0;
    let mut selected_distance = f32::INFINITY;
    let mut selected_sign = 1.0;

    for (axis, coordinate) in point.iter().enumerate() {
        let to_min = *coordinate - bounds.min()[axis];
        let to_max = bounds.max()[axis] - *coordinate;
        if to_min < selected_distance {
            selected_axis = axis;
            selected_distance = to_min;
            selected_sign = -1.0;
        }
        if to_max < selected_distance {
            selected_axis = axis;
            selected_distance = to_max;
            selected_sign = 1.0;
        }
    }

    let mut normal = [0.0; 3];
    normal[selected_axis] = selected_sign;
    normal
}

fn segment_aabb(start: [f32; 3], displacement: [f32; 3], bounds: Aabb3) -> Option<(f32, [f32; 3])> {
    if point_inside_strict(start, bounds) {
        return Some((0.0, initial_overlap_normal(start, bounds)));
    }

    let mut enter = 0.0_f32;
    let mut exit = 1.0_f32;
    let mut normal_axis = None;

    for axis in 0..3 {
        let delta = displacement[axis];
        if delta == 0.0 {
            if start[axis] < bounds.min()[axis] || start[axis] > bounds.max()[axis] {
                return None;
            }
            continue;
        }

        let first = (bounds.min()[axis] - start[axis]) / delta;
        let second = (bounds.max()[axis] - start[axis]) / delta;
        let (axis_enter, axis_exit, sign) = if first <= second {
            (first, second, -1.0)
        } else {
            (second, first, 1.0)
        };

        let is_boundary_entry =
            axis_enter.total_cmp(&enter).is_eq() && normal_axis.is_none() && axis_enter >= 0.0;
        if axis_enter > enter {
            enter = axis_enter;
            normal_axis = Some((axis, sign));
        } else if is_boundary_entry {
            // Stable X/Y/Z tie-breaking for simultaneous boundary contact.
            normal_axis = Some((axis, sign));
        }
        exit = exit.min(axis_exit);
        if enter > exit {
            return None;
        }
    }

    if enter > 1.0 || exit < 0.0 {
        return None;
    }
    let (axis, sign) = normal_axis?;
    let mut normal = [0.0; 3];
    normal[axis] = sign;
    Some((enter.max(0.0), normal))
}

/// Sweeps a caller-owned AABB through the scene without mutating scene or
/// physics state. Only compatible solid colliders participate; triggers and
/// the optional ignored entity are skipped.
///
/// The moving AABB is represented by its center and half extents. Obstacles
/// are expanded by those half extents (Minkowski sum), then the center segment
/// is tested against each expanded world-space AABB. Rotated collider shapes
/// are represented by their enclosing world-space AABB.
///
/// Equal-time hits are resolved by persistent entity UUID order.
///
/// # Errors
///
/// Returns an error for non-finite query values, negative half extents, bounds
/// overflow, or a scene collider that cannot be transformed safely.
pub fn sweep_aabb(
    scene: &Scene,
    query: SweptAabbQuery,
) -> Result<Option<SweptAabbHit>, SweptAabbError> {
    if !query.center.iter().all(|value| value.is_finite()) {
        return Err(SweptAabbError::NonFiniteCenter);
    }
    if !query
        .half_extents
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
    {
        return Err(SweptAabbError::InvalidHalfExtents);
    }
    if !query.displacement.iter().all(|value| value.is_finite()) {
        return Err(SweptAabbError::NonFiniteDisplacement);
    }

    let mut start_min = [0.0; 3];
    let mut start_max = [0.0; 3];
    for axis in 0..3 {
        start_min[axis] = query.center[axis] - query.half_extents[axis];
        start_max[axis] = query.center[axis] + query.half_extents[axis];
    }
    Aabb3::new(start_min, start_max).map_err(|_| SweptAabbError::InvalidBounds)?;

    let mut nearest: Option<SweptAabbHit> = None;
    for snapshot in scene.collider_snapshots() {
        if snapshot.collider.kind() != ColliderKind::Solid
            || query.ignored_entity == Some(snapshot.entity_id)
            || !query
                .filter
                .is_compatible_with(snapshot.collider.collision_filter())
        {
            continue;
        }

        let obstacle = snapshot
            .collider
            .local_bounds()
            .transformed(snapshot.transform)
            .map_err(|source| {
                SweptAabbError::Physics(PhysicsError {
                    entity_id: snapshot.entity_id,
                    source,
                })
            })?;

        let mut expanded_min = [0.0; 3];
        let mut expanded_max = [0.0; 3];
        for axis in 0..3 {
            expanded_min[axis] = obstacle.min()[axis] - query.half_extents[axis];
            expanded_max[axis] = obstacle.max()[axis] + query.half_extents[axis];
        }
        let expanded =
            Aabb3::new(expanded_min, expanded_max).map_err(|_| SweptAabbError::InvalidBounds)?;

        let Some((fraction, normal)) = segment_aabb(query.center, query.displacement, expanded)
        else {
            continue;
        };

        let position =
            std::array::from_fn(|axis| query.center[axis] + query.displacement[axis] * fraction);
        let candidate = SweptAabbHit {
            entity_id: snapshot.entity_id,
            fraction,
            position,
            normal,
        };

        let replace = match nearest {
            None => true,
            Some(current) => match candidate.fraction.total_cmp(&current.fraction) {
                Ordering::Less => true,
                Ordering::Equal => candidate.entity_id.as_uuid() < current.entity_id.as_uuid(),
                Ordering::Greater => false,
            },
        };
        if replace {
            nearest = Some(candidate);
        }
    }

    Ok(nearest)
}

#[cfg(test)]
mod tests {
    use super::{SweptAabbError, SweptAabbQuery, sweep_aabb};
    use zyne_math::{Aabb3, Transform3d};
    use zyne_scene::{Collider3d, ColliderKind, CollisionFilter, Scene, SceneEntityId};

    fn add_box(
        scene: &mut Scene,
        id: u128,
        position: [f32; 3],
        scale: [f32; 3],
        kind: ColliderKind,
        filter: CollisionFilter,
    ) -> SceneEntityId {
        let entity_id = SceneEntityId::from_uuid(uuid::Uuid::from_u128(id));
        let transform = Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], scale).unwrap();
        scene
            .spawn_entity_with_id(entity_id, "Collider", transform)
            .unwrap();
        scene.set_entity_collider(
            entity_id,
            Some(Collider3d::with_filter(
                Aabb3::new([-0.5; 3], [0.5; 3]).unwrap(),
                kind,
                filter,
            )),
        );
        entity_id
    }

    fn query(displacement: [f32; 3]) -> SweptAabbQuery {
        SweptAabbQuery::new(
            [0.0; 3],
            [0.25; 3],
            displacement,
            CollisionFilter::default(),
        )
    }

    #[test]
    fn returns_no_hit_for_an_empty_scene_and_zero_displacement() {
        let scene = Scene::new("Empty").unwrap();
        assert_eq!(sweep_aabb(&scene, query([0.0; 3])).unwrap(), None);
    }

    #[test]
    fn detects_a_thin_wall_without_tunnelling() {
        let mut scene = Scene::new("Thin wall").unwrap();
        let wall = add_box(
            &mut scene,
            10,
            [5.0, 0.0, 0.0],
            [0.1, 4.0, 4.0],
            ColliderKind::Solid,
            CollisionFilter::default(),
        );
        let hit = sweep_aabb(&scene, query([10.0, 0.0, 0.0]))
            .unwrap()
            .unwrap();
        assert_eq!(hit.entity_id(), wall);
        assert!((hit.fraction() - 0.47).abs() < 1.0e-5);
        assert_eq!(hit.normal(), [-1.0, 0.0, 0.0]);
        assert!((hit.position()[0] - 4.7).abs() < 1.0e-5);
    }

    #[test]
    fn ignores_triggers_and_the_requested_entity() {
        let mut scene = Scene::new("Ignored").unwrap();
        let trigger = add_box(
            &mut scene,
            1,
            [2.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Trigger,
            CollisionFilter::default(),
        );
        let followed = add_box(
            &mut scene,
            2,
            [4.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Solid,
            CollisionFilter::default(),
        );
        let wall = add_box(
            &mut scene,
            3,
            [7.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Solid,
            CollisionFilter::default(),
        );
        let hit = sweep_aabb(&scene, query([10.0, 0.0, 0.0]).ignoring(followed))
            .unwrap()
            .unwrap();
        assert_eq!(hit.entity_id(), wall);
        assert_ne!(hit.entity_id(), trigger);
    }

    #[test]
    fn respects_mutual_collision_filters() {
        let mut scene = Scene::new("Filters").unwrap();
        add_box(
            &mut scene,
            1,
            [3.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Solid,
            CollisionFilter::new(0b0010, 0b0010),
        );
        assert_eq!(sweep_aabb(&scene, query([6.0, 0.0, 0.0])).unwrap(), None);
    }

    #[test]
    fn chooses_nearest_hit_and_breaks_equal_time_ties_by_uuid() {
        let mut scene = Scene::new("Nearest").unwrap();
        let higher = add_box(
            &mut scene,
            20,
            [4.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Solid,
            CollisionFilter::default(),
        );
        let lower = add_box(
            &mut scene,
            10,
            [4.0, 0.0, 0.0],
            [1.0; 3],
            ColliderKind::Solid,
            CollisionFilter::default(),
        );
        let hit = sweep_aabb(&scene, query([8.0, 0.0, 0.0])).unwrap().unwrap();
        assert_eq!(hit.entity_id(), lower);
        assert_ne!(hit.entity_id(), higher);
    }

    #[test]
    fn rejects_invalid_query_values() {
        let scene = Scene::new("Invalid").unwrap();
        assert_eq!(
            sweep_aabb(
                &scene,
                SweptAabbQuery::new(
                    [f32::NAN, 0.0, 0.0],
                    [0.0; 3],
                    [1.0; 3],
                    CollisionFilter::default(),
                ),
            ),
            Err(SweptAabbError::NonFiniteCenter)
        );
        assert_eq!(
            sweep_aabb(
                &scene,
                SweptAabbQuery::new(
                    [0.0; 3],
                    [-1.0, 0.0, 0.0],
                    [1.0; 3],
                    CollisionFilter::default(),
                ),
            ),
            Err(SweptAabbError::InvalidHalfExtents)
        );
        assert_eq!(
            sweep_aabb(
                &scene,
                SweptAabbQuery::new(
                    [0.0; 3],
                    [0.0; 3],
                    [f32::INFINITY, 0.0, 0.0],
                    CollisionFilter::default(),
                ),
            ),
            Err(SweptAabbError::NonFiniteDisplacement)
        );
    }
}
