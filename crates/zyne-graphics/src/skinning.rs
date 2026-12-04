use std::{error::Error, fmt};

use bytemuck::{Pod, Zeroable};

/// Maximum number of joints supported by one GPU-skinned draw batch.
pub const MAX_JOINT_PALETTE_JOINTS: usize = 128;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct JointGpuTransform {
    pub(crate) position: [[f32; 4]; 4],
    pub(crate) normal: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct JointPaletteGpu {
    pub(crate) joint_count: [u32; 4],
    pub(crate) joints: [JointGpuTransform; MAX_JOINT_PALETTE_JOINTS],
}

impl JointPaletteGpu {
    pub(crate) fn empty() -> Self {
        Self::zeroed()
    }
}

/// A validated CPU-side palette ready for upload to the GPU skinning path.
///
/// Matrices use column-major storage and column-vector multiplication. Normal
/// matrices are precomputed as inverse-transposes so non-uniform joint scale
/// does not distort lighting.
#[derive(Debug, Clone, PartialEq)]
pub struct JointPalette {
    joints: Vec<JointGpuTransform>,
}

impl JointPalette {
    /// Builds a palette from mesh-local joint matrices in skin joint order.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty palette, more than 128 joints, non-finite
    /// matrices, or a singular linear transform that cannot produce a normal
    /// matrix.
    pub fn new(matrices: &[[[f32; 4]; 4]]) -> Result<Self, JointPaletteError> {
        if matrices.is_empty() {
            return Err(JointPaletteError::Empty);
        }
        if matrices.len() > MAX_JOINT_PALETTE_JOINTS {
            return Err(JointPaletteError::TooMany {
                actual: matrices.len(),
                maximum: MAX_JOINT_PALETTE_JOINTS,
            });
        }

        let mut joints = Vec::with_capacity(matrices.len());
        for (joint_index, matrix) in matrices.iter().copied().enumerate() {
            if !matrix.iter().flatten().all(|value| value.is_finite()) {
                return Err(JointPaletteError::NonFiniteMatrix { joint_index });
            }
            let normal = inverse_transpose_3x3(matrix)
                .ok_or(JointPaletteError::SingularNormalTransform { joint_index })?;
            joints.push(JointGpuTransform {
                position: matrix,
                normal,
            });
        }
        Ok(Self { joints })
    }

    /// Returns the number of joints in this palette.
    #[must_use]
    pub fn len(&self) -> usize {
        self.joints.len()
    }

    /// Returns whether this palette contains no joints.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.joints.is_empty()
    }

    pub(crate) fn to_gpu(&self) -> JointPaletteGpu {
        let mut gpu = JointPaletteGpu::empty();
        gpu.joint_count[0] = u32::try_from(self.joints.len())
            .expect("joint palette length is bounded by its public capacity");
        gpu.joints[..self.joints.len()].copy_from_slice(&self.joints);
        gpu
    }
}

/// Errors returned while validating a GPU joint palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JointPaletteError {
    /// A skinned draw must provide at least one joint.
    Empty,
    /// The palette exceeds the renderer's fixed joint capacity.
    TooMany { actual: usize, maximum: usize },
    /// A matrix contains a NaN or infinity.
    NonFiniteMatrix { joint_index: usize },
    /// The matrix's linear transform is singular or too ill-conditioned.
    SingularNormalTransform { joint_index: usize },
}

impl fmt::Display for JointPaletteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("joint palette must contain at least one joint"),
            Self::TooMany { actual, maximum } => write!(
                formatter,
                "joint palette contains {actual} joints; maximum supported is {maximum}"
            ),
            Self::NonFiniteMatrix { joint_index } => {
                write!(
                    formatter,
                    "joint {joint_index} matrix contains a non-finite value"
                )
            }
            Self::SingularNormalTransform { joint_index } => write!(
                formatter,
                "joint {joint_index} matrix has a singular normal transform"
            ),
        }
    }
}

impl Error for JointPaletteError {}

#[allow(clippy::cast_possible_truncation)]
fn inverse_transpose_3x3(matrix: [[f32; 4]; 4]) -> Option<[[f32; 4]; 3]> {
    let column = |index: usize| {
        [
            f64::from(matrix[index][0]),
            f64::from(matrix[index][1]),
            f64::from(matrix[index][2]),
        ]
    };
    let a = column(0);
    let b = column(1);
    let c = column(2);
    let scale = a
        .iter()
        .chain(&b)
        .chain(&c)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !scale.is_finite() || scale == 0.0 {
        return None;
    }

    let a = a.map(|value| value / scale);
    let b = b.map(|value| value / scale);
    let c = c.map(|value| value / scale);
    let cross = |left: [f64; 3], right: [f64; 3]| {
        [
            left[1] * right[2] - left[2] * right[1],
            left[2] * right[0] - left[0] * right[2],
            left[0] * right[1] - left[1] * right[0],
        ]
    };
    let dot = |left: [f64; 3], right: [f64; 3]| {
        left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
    };
    let determinant = dot(a, cross(b, c));
    if !determinant.is_finite() || determinant.abs() <= 1.0e-12 {
        return None;
    }

    let divisor = determinant * scale;
    let columns = [cross(b, c), cross(c, a), cross(a, b)];
    let mut result = [[0.0_f32; 4]; 3];
    for (column_index, values) in columns.into_iter().enumerate() {
        for (output, value) in result[column_index].iter_mut().zip(values) {
            let value = value / divisor;
            if value.abs() > f64::from(f32::MAX) {
                return None;
            }
            *output = value as f32;
            if !output.is_finite() {
                return None;
            }
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{JointPalette, JointPaletteError, MAX_JOINT_PALETTE_JOINTS};

    fn identity() -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    #[test]
    fn gpu_palette_layout_matches_wgsl_storage_contract() {
        use super::{JointGpuTransform, JointPaletteGpu};
        use std::mem::size_of;

        assert_eq!(size_of::<JointGpuTransform>(), 112);
        assert_eq!(
            size_of::<JointPaletteGpu>(),
            16 + 112 * MAX_JOINT_PALETTE_JOINTS
        );
    }

    #[test]
    fn creates_identity_palette_and_preserves_joint_count() {
        let palette = JointPalette::new(&[identity()]).unwrap();
        assert_eq!(palette.len(), 1);
        assert!(!palette.is_empty());
        let gpu = palette.to_gpu();
        assert_eq!(gpu.joint_count[0], 1);
        assert_eq!(gpu.joints[0].position, identity());
        assert_eq!(
            gpu.joints[0].normal,
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ]
        );
    }

    #[test]
    fn computes_inverse_transpose_for_non_uniform_joint_scale() {
        let matrix = [
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 4.0, 0.0, 0.0],
            [0.0, 0.0, 0.5, 0.0],
            [3.0, 2.0, 1.0, 1.0],
        ];
        let palette = JointPalette::new(&[matrix]).unwrap();
        let normal = palette.to_gpu().joints[0].normal;
        assert_eq!(normal[0][0], 0.5);
        assert_eq!(normal[1][1], 0.25);
        assert_eq!(normal[2][2], 2.0);
    }

    #[test]
    fn rejects_empty_oversized_non_finite_and_singular_palettes() {
        assert_eq!(JointPalette::new(&[]), Err(JointPaletteError::Empty));
        let too_many = vec![identity(); MAX_JOINT_PALETTE_JOINTS + 1];
        assert!(matches!(
            JointPalette::new(&too_many),
            Err(JointPaletteError::TooMany { .. })
        ));
        let mut non_finite = identity();
        non_finite[0][0] = f32::NAN;
        assert_eq!(
            JointPalette::new(&[non_finite]),
            Err(JointPaletteError::NonFiniteMatrix { joint_index: 0 })
        );
        let mut singular = identity();
        singular[1] = [0.0; 4];
        assert_eq!(
            JointPalette::new(&[singular]),
            Err(JointPaletteError::SingularNormalTransform { joint_index: 0 })
        );
    }
}
