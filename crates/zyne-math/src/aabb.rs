//! Validated axis-aligned bounding boxes in 3D space.

use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

use crate::Transform3d;

/// Errors produced when an axis-aligned bounding box is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aabb3Error {
    /// A minimum or maximum component is not finite.
    NonFiniteComponent,
    /// At least one minimum component is greater than its maximum.
    InvertedBounds,
    /// Transforming the box produced a non-finite world-space component.
    NonFiniteTransformedBounds,
}

impl std::fmt::Display for Aabb3Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteComponent => formatter.write_str("AABB components must be finite"),
            Self::InvertedBounds => {
                formatter.write_str("AABB minimum components must not exceed maximum components")
            }
            Self::NonFiniteTransformedBounds => {
                formatter.write_str("transformed AABB components must be finite")
            }
        }
    }
}

impl std::error::Error for Aabb3Error {}

/// An axis-aligned bounding box whose bounds are expressed in 3D engine units.
///
/// The minimum and maximum are inclusive. Zero-sized extents are valid.
/// Intersection treats touching faces, edges, and corners as overlapping.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Aabb3 {
    min: [f32; 3],
    max: [f32; 3],
}

impl Aabb3 {
    /// Creates an AABB after validating finite, ordered bounds.
    ///
    /// # Errors
    ///
    /// Returns Aabb3Error::NonFiniteComponent when a component is not
    /// finite, or Aabb3Error::InvertedBounds when a minimum exceeds its
    /// corresponding maximum.
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Result<Self, Aabb3Error> {
        if !min.iter().chain(max.iter()).all(|component| component.is_finite()) {
            return Err(Aabb3Error::NonFiniteComponent);
        }
        if min.iter().zip(max.iter()).any(|(minimum, maximum)| minimum > maximum) {
            return Err(Aabb3Error::InvertedBounds);
        }

        Ok(Self { min, max })
    }

    /// Returns the inclusive minimum corner.
    #[must_use]
    pub const fn min(&self) -> [f32; 3] {
        self.min
    }

    /// Returns the inclusive maximum corner.
    #[must_use]
    pub const fn max(&self) -> [f32; 3] {
        self.max
    }

    /// Returns whether this box intersects other.
    ///
    /// Touching faces, edges, and corners count as an intersection.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.min[axis] <= other.max[axis] && self.max[axis] >= other.min[axis])
    }

    /// Transforms this box into an axis-aligned world-space bounding box.
    ///
    /// All eight corners are transformed, then enclosed by a new AABB. This
    /// supports rotation, non-uniform scale, and negative scale. The supplied
    /// transform is interpreted as local-to-world using ZYNE's T * R * S
    /// column-vector convention.
    ///
    /// # Errors
    ///
    /// Returns Aabb3Error::NonFiniteTransformedBounds if finite input
    /// values overflow while applying the transform.
    pub fn transformed(self, transform: Transform3d) -> Result<Self, Aabb3Error> {
        let matrix = transform.to_matrix();
        let [min_x, min_y, min_z] = self.min;
        let [max_x, max_y, max_z] = self.max;
        let corners = [
            [min_x, min_y, min_z],
            [min_x, min_y, max_z],
            [min_x, max_y, min_z],
            [min_x, max_y, max_z],
            [max_x, min_y, min_z],
            [max_x, min_y, max_z],
            [max_x, max_y, min_z],
            [max_x, max_y, max_z],
        ];

        let mut world_min = [f32::INFINITY; 3];
        let mut world_max = [f32::NEG_INFINITY; 3];

        for [x, y, z] in corners {
            let world = [
                matrix[0][0] * x + matrix[1][0] * y + matrix[2][0] * z + matrix[3][0],
                matrix[0][1] * x + matrix[1][1] * y + matrix[2][1] * z + matrix[3][1],
                matrix[0][2] * x + matrix[1][2] * y + matrix[2][2] * z + matrix[3][2],
            ];
            if !world.iter().all(|component| component.is_finite()) {
                return Err(Aabb3Error::NonFiniteTransformedBounds);
            }
            for axis in 0..3 {
                world_min[axis] = world_min[axis].min(world[axis]);
                world_max[axis] = world_max[axis].max(world[axis]);
            }
        }

        Self::new(world_min, world_max).map_err(|_| Aabb3Error::NonFiniteTransformedBounds)
    }
}

impl<'de> Deserialize<'de> for Aabb3 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Aabb3Document {
            min: [f32; 3],
            max: [f32; 3],
        }

        let document = Aabb3Document::deserialize(deserializer)?;
        Self::new(document.min, document.max).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::{Aabb3, Aabb3Error};
    use crate::Transform3d;

    fn unit_box() -> Aabb3 {
        Aabb3::new([-1.0; 3], [1.0; 3]).expect("unit box should be valid")
    }

    #[test]
    fn creates_valid_box_and_exposes_bounds() {
        let bounds = Aabb3::new([-1.0, -2.0, -3.0], [1.0, 2.0, 3.0])
            .expect("ordered finite bounds should be valid");

        assert_eq!(bounds.min(), [-1.0, -2.0, -3.0]);
        assert_eq!(bounds.max(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn accepts_zero_sized_extents() {
        let point = Aabb3::new([2.0; 3], [2.0; 3]).expect("zero-sized bounds should be valid");

        assert_eq!(point.min(), point.max());
        assert!(point.intersects(&point));
    }

    #[test]
    fn rejects_non_finite_and_inverted_bounds() {
        assert_eq!(
            Aabb3::new([f32::NAN, 0.0, 0.0], [1.0; 3]),
            Err(Aabb3Error::NonFiniteComponent)
        );
        assert_eq!(
            Aabb3::new([0.0; 3], [f32::INFINITY, 1.0, 1.0]),
            Err(Aabb3Error::NonFiniteComponent)
        );
        assert_eq!(
            Aabb3::new([1.0, 0.0, 0.0], [0.0, 1.0, 1.0]),
            Err(Aabb3Error::InvertedBounds)
        );
    }

    #[test]
    fn intersection_is_symmetric_and_includes_touching_boundaries() {
        let first = Aabb3::new([0.0; 3], [1.0; 3]).unwrap();
        let touching = Aabb3::new([1.0, 0.25, 0.25], [2.0; 3]).unwrap();
        let separated = Aabb3::new([1.01, 0.0, 0.0], [2.0; 3]).unwrap();

        assert!(first.intersects(&touching));
        assert!(touching.intersects(&first));
        assert!(!first.intersects(&separated));
        assert!(!separated.intersects(&first));
    }

    #[test]
    fn identity_and_translation_transforms_preserve_expected_bounds() {
        let bounds = unit_box();
        assert_eq!(
            bounds.transformed(Transform3d::identity()).unwrap(),
            bounds
        );

        let translated =
            Transform3d::new([3.0, 4.0, 5.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();
        let world = bounds.transformed(translated).unwrap();

        assert_eq!(world.min(), [2.0, 3.0, 4.0]);
        assert_eq!(world.max(), [4.0, 5.0, 6.0]);
    }

    #[test]
    fn rotation_encloses_all_transformed_corners() {
        let half_angle = std::f32::consts::FRAC_PI_4;
        let rotation = Transform3d::new(
            [0.0; 3],
            [0.0, 0.0, half_angle.sin(), half_angle.cos()],
            [1.0; 3],
        )
        .unwrap();
        let bounds = Aabb3::new([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]).unwrap();

        let world = bounds.transformed(rotation).unwrap();
        let root_two = std::f32::consts::SQRT_2;

        assert!((world.min()[0] + root_two * 0.5).abs() < 1.0e-5);
        assert!((world.max()[0] - root_two).abs() < 1.0e-5);
        assert!(world.min()[1].abs() < 1.0e-5);
        assert!((world.max()[1] - 3.0 * root_two * 0.5).abs() < 1.0e-5);
        assert_eq!(world.min()[2], 0.0);
        assert_eq!(world.max()[2], 1.0);
    }

    #[test]
    fn non_uniform_and_negative_scale_produce_ordered_world_bounds() {
        let transform =
            Transform3d::new([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], [-2.0, 3.0, 0.5])
                .unwrap();
        let world = unit_box().transformed(transform).unwrap();

        assert_eq!(world.min(), [-1.0, -1.0, 2.5]);
        assert_eq!(world.max(), [3.0, 5.0, 3.5]);
    }

    #[test]
    fn reports_overflow_during_world_transform() {
        let bounds = Aabb3::new([f32::MAX; 3], [f32::MAX; 3]).unwrap();
        let transform =
            Transform3d::new([f32::MAX; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap();

        assert_eq!(
            bounds.transformed(transform),
            Err(Aabb3Error::NonFiniteTransformedBounds)
        );
    }

    #[test]
    fn serialized_box_round_trips_and_deserialization_validates_bounds() {
        let bounds = unit_box();
        let encoded = toml::to_string(&bounds).unwrap();
        let decoded: Aabb3 = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, bounds);

        let invalid = encoded.replace("min = [-1.0, -1.0, -1.0]", "min = [2.0, -1.0, -1.0]");
        assert_ne!(invalid, encoded);
        assert!(toml::from_str::<Aabb3>(&invalid).is_err());
    }
}
