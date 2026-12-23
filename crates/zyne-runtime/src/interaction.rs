//! Renderer- and input-independent proximity interaction contracts.

use std::cmp::Ordering;
use zyne_scene::{Scene, SceneEntityId};

/// A validated world-space proximity query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionQuery {
    origin: [f32; 3],
    maximum_distance: f32,
}

impl InteractionQuery {
    /// Creates a query with a finite origin and finite, non-negative distance.
    ///
    /// # Errors
    /// Returns an error when the origin or maximum distance is invalid.
    pub fn new(origin: [f32; 3], maximum_distance: f32) -> Result<Self, InteractionQueryError> {
        if !origin.iter().all(|component| component.is_finite()) {
            return Err(InteractionQueryError::NonFiniteOrigin);
        }
        if !maximum_distance.is_finite() || maximum_distance < 0.0 {
            return Err(InteractionQueryError::InvalidMaximumDistance);
        }
        Ok(Self {
            origin,
            maximum_distance,
        })
    }

    #[must_use]
    pub const fn origin(self) -> [f32; 3] {
        self.origin
    }

    #[must_use]
    pub const fn maximum_distance(self) -> f32 {
        self.maximum_distance
    }
}

/// A game-owned candidate and its current availability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteractionCandidate {
    entity_id: SceneEntityId,
    available: bool,
}

impl InteractionCandidate {
    #[must_use]
    pub const fn new(entity_id: SceneEntityId, available: bool) -> Self {
        Self {
            entity_id,
            available,
        }
    }

    #[must_use]
    pub const fn entity_id(self) -> SceneEntityId {
        self.entity_id
    }

    #[must_use]
    pub const fn is_available(self) -> bool {
        self.available
    }
}

/// The nearest eligible target selected for a proximity query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionTarget {
    entity_id: SceneEntityId,
    distance: f32,
}

impl InteractionTarget {
    #[must_use]
    pub const fn entity_id(self) -> SceneEntityId {
        self.entity_id
    }

    #[must_use]
    pub const fn distance(self) -> f32 {
        self.distance
    }
}

/// Invalid input supplied while constructing an interaction query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionQueryError {
    NonFiniteOrigin,
    InvalidMaximumDistance,
}

impl std::fmt::Display for InteractionQueryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteOrigin => formatter.write_str("interaction query origin must be finite"),
            Self::InvalidMaximumDistance => {
                formatter.write_str("interaction maximum distance must be finite and non-negative")
            }
        }
    }
}

impl std::error::Error for InteractionQueryError {}

/// Failure to dispatch an interaction against a selected target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionDispatchError {
    MissingTarget(SceneEntityId),
}

impl std::fmt::Display for InteractionDispatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingTarget(entity_id) => {
                write!(
                    formatter,
                    "interaction target {entity_id:?} is no longer live"
                )
            }
        }
    }
}

impl std::error::Error for InteractionDispatchError {}

/// Selects the nearest available, live candidate within the inclusive range.
///
/// Game code owns candidate eligibility. Despawned, unavailable, or unresolvable
/// candidates are ignored. World positions use composed scene transforms.
/// Equal distances are resolved by ascending persistent UUID bytes, independent
/// of candidate input order and scene creation order. This function is read-only.
#[must_use]
pub fn select_interaction_target(
    scene: &Scene,
    query: InteractionQuery,
    candidates: &[InteractionCandidate],
) -> Option<InteractionTarget> {
    let origin = query.origin.map(f64::from);
    let maximum_distance = f64::from(query.maximum_distance);
    let mut nearest: Option<(SceneEntityId, f64)> = None;

    for candidate in candidates {
        if !candidate.available {
            continue;
        }
        let Some(world_transform) = scene.entity_world_transform(candidate.entity_id) else {
            continue;
        };
        let position = [
            world_transform[3][0],
            world_transform[3][1],
            world_transform[3][2],
        ];
        if !position.iter().all(|component| component.is_finite()) {
            continue;
        }

        let delta = [
            f64::from(position[0]) - origin[0],
            f64::from(position[1]) - origin[1],
            f64::from(position[2]) - origin[2],
        ];
        let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if distance > maximum_distance {
            continue;
        }

        let is_better = match nearest {
            None => true,
            Some((nearest_id, nearest_distance)) => match distance.total_cmp(&nearest_distance) {
                Ordering::Less => true,
                Ordering::Greater => false,
                Ordering::Equal => {
                    candidate.entity_id.as_uuid().as_bytes() < nearest_id.as_uuid().as_bytes()
                }
            },
        };
        if is_better {
            nearest = Some((candidate.entity_id, distance));
        }
    }

    nearest.map(|(entity_id, distance)| InteractionTarget {
        entity_id,
        distance: distance as f32,
    })
}

/// Revalidates a target immediately before invoking game-owned action logic.
///
/// The action runs synchronously only if the target is still live. The runtime
/// does not prescribe the action's gameplay meaning or resulting mutations.
///
/// # Errors
/// Returns MissingTarget without invoking the action for a stale identity.
pub fn dispatch_interaction<R>(
    scene: &mut Scene,
    target: SceneEntityId,
    action: impl FnOnce(&mut Scene, SceneEntityId) -> R,
) -> Result<R, InteractionDispatchError> {
    if !scene.contains_entity(target) {
        return Err(InteractionDispatchError::MissingTarget(target));
    }
    Ok(action(scene, target))
}

#[cfg(test)]
mod tests {
    use super::{
        InteractionCandidate, InteractionDispatchError, InteractionQuery, InteractionQueryError,
        dispatch_interaction, select_interaction_target,
    };
    use zyne_math::Transform3d;
    use zyne_scene::{Scene, SceneEntityId};

    fn spawn_at(scene: &mut Scene, name: &str, position: [f32; 3]) -> SceneEntityId {
        let transform = Transform3d::new(position, [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        scene.spawn_entity(name, transform).unwrap()
    }

    fn query(distance: f32) -> InteractionQuery {
        InteractionQuery::new([0.0; 3], distance).unwrap()
    }

    #[test]
    fn empty_or_unavailable_candidate_sets_return_no_target() {
        let mut scene = Scene::new("No candidates").unwrap();
        let id = spawn_at(&mut scene, "Unavailable", [1.0, 0.0, 0.0]);
        assert_eq!(select_interaction_target(&scene, query(5.0), &[]), None);
        assert_eq!(
            select_interaction_target(&scene, query(5.0), &[InteractionCandidate::new(id, false)]),
            None
        );
    }

    #[test]
    fn selects_single_and_nearest_available_candidates() {
        let mut scene = Scene::new("Nearest").unwrap();
        let farther = spawn_at(&mut scene, "Farther", [4.0, 0.0, 0.0]);
        let nearer = spawn_at(&mut scene, "Nearer", [2.0, 0.0, 0.0]);
        let candidates = [
            InteractionCandidate::new(farther, true),
            InteractionCandidate::new(nearer, true),
        ];
        let target = select_interaction_target(&scene, query(5.0), &candidates).unwrap();
        assert_eq!(target.entity_id(), nearer);
        assert_eq!(target.distance(), 2.0);
    }

    #[test]
    fn equal_distance_uses_uuid_order_not_candidate_order() {
        let mut scene = Scene::new("UUID tie").unwrap();
        let first = spawn_at(&mut scene, "First", [1.0, 0.0, 0.0]);
        let second = spawn_at(&mut scene, "Second", [-1.0, 0.0, 0.0]);
        let expected = if first.as_uuid().as_bytes() < second.as_uuid().as_bytes() {
            first
        } else {
            second
        };
        let forward = [
            InteractionCandidate::new(first, true),
            InteractionCandidate::new(second, true),
        ];
        let reverse = [
            InteractionCandidate::new(second, true),
            InteractionCandidate::new(first, true),
        ];
        let selected = select_interaction_target(&scene, query(2.0), &forward).unwrap();
        let reversed = select_interaction_target(&scene, query(2.0), &reverse).unwrap();
        assert_eq!(selected.entity_id(), expected);
        assert_eq!(selected, reversed);
    }

    #[test]
    fn exact_distance_boundary_is_inclusive_and_outside_is_excluded() {
        let mut scene = Scene::new("Boundary").unwrap();
        let boundary = spawn_at(&mut scene, "Boundary", [3.0, 4.0, 0.0]);
        let outside = spawn_at(&mut scene, "Outside", [3.0, 4.0, 0.1]);
        let candidates = [
            InteractionCandidate::new(outside, true),
            InteractionCandidate::new(boundary, true),
        ];
        let target = select_interaction_target(&scene, query(5.0), &candidates).unwrap();
        assert_eq!(target.entity_id(), boundary);
        assert_eq!(target.distance(), 5.0);
    }

    #[test]
    fn unavailable_nearest_and_despawned_candidates_are_ignored() {
        let mut scene = Scene::new("Ignored candidates").unwrap();
        let unavailable = spawn_at(&mut scene, "Unavailable", [0.5, 0.0, 0.0]);
        let despawned = spawn_at(&mut scene, "Despawned", [0.75, 0.0, 0.0]);
        let live = spawn_at(&mut scene, "Live", [2.0, 0.0, 0.0]);
        assert!(scene.despawn_entity(despawned));
        let candidates = [
            InteractionCandidate::new(unavailable, false),
            InteractionCandidate::new(despawned, true),
            InteractionCandidate::new(live, true),
        ];
        let target = select_interaction_target(&scene, query(5.0), &candidates).unwrap();
        assert_eq!(target.entity_id(), live);
    }

    #[test]
    fn invalid_query_values_return_typed_errors() {
        assert_eq!(
            InteractionQuery::new([0.0, f32::NAN, 0.0], 5.0),
            Err(InteractionQueryError::NonFiniteOrigin)
        );
        assert_eq!(
            InteractionQuery::new([f32::INFINITY, 0.0, 0.0], 5.0),
            Err(InteractionQueryError::NonFiniteOrigin)
        );
        for distance in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                InteractionQuery::new([0.0; 3], distance),
                Err(InteractionQueryError::InvalidMaximumDistance)
            );
        }
    }

    #[test]
    fn zero_distance_selects_only_coincident_entity() {
        let mut scene = Scene::new("Zero range").unwrap();
        let coincident = spawn_at(&mut scene, "Coincident", [0.0; 3]);
        let nearby = spawn_at(&mut scene, "Nearby", [f32::EPSILON, 0.0, 0.0]);
        let candidates = [
            InteractionCandidate::new(nearby, true),
            InteractionCandidate::new(coincident, true),
        ];
        let target = select_interaction_target(&scene, query(0.0), &candidates).unwrap();
        assert_eq!(target.entity_id(), coincident);
        assert_eq!(target.distance(), 0.0);
    }

    #[test]
    fn selection_does_not_mutate_scene() {
        let mut scene = Scene::new("Read only").unwrap();
        let id = spawn_at(&mut scene, "Target", [2.0, 0.0, 0.0]);
        let count = scene.entity_count();
        let before = scene.entity_world_transform(id);
        let _ =
            select_interaction_target(&scene, query(5.0), &[InteractionCandidate::new(id, true)]);
        assert_eq!(scene.entity_count(), count);
        assert_eq!(scene.entity_world_transform(id), before);
    }

    #[test]
    fn dispatch_rejects_stale_target_without_invoking_action() {
        let mut scene = Scene::new("Stale target").unwrap();
        let id = spawn_at(&mut scene, "Target", [1.0, 0.0, 0.0]);
        assert!(scene.despawn_entity(id));
        let mut invoked = false;
        let result = dispatch_interaction(&mut scene, id, |_, _| invoked = true);
        assert_eq!(result, Err(InteractionDispatchError::MissingTarget(id)));
        assert!(!invoked);
    }

    #[test]
    fn dispatch_invokes_game_owned_action_for_live_target() {
        let mut scene = Scene::new("Live target").unwrap();
        let id = spawn_at(&mut scene, "Target", [1.0, 0.0, 0.0]);
        let despawned =
            dispatch_interaction(&mut scene, id, |scene, target| scene.despawn_entity(target))
                .unwrap();
        assert!(despawned);
        assert!(!scene.contains_entity(id));
    }
}
