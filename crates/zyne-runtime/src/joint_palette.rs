//! Renderer-neutral CPU evaluation of glTF skin joint palettes.

use std::fmt;

use zyne_assets::{ImportedNode, ImportedSkin};

/// Errors returned when a skin cannot be evaluated against a node pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointPaletteEvaluationError {
    /// The supplied local-transform array does not match the node count.
    LocalTransformCountMismatch { expected: usize, actual: usize },
    /// A node's stored source index does not match its position in the array.
    NodeIndexMismatch {
        array_index: usize,
        node_index: usize,
    },
    /// A node references a parent outside the node array.
    ParentOutOfRange {
        node_index: usize,
        parent_index: usize,
    },
    /// The node hierarchy contains a cycle.
    HierarchyCycle { node_index: usize },
    /// The mesh node is outside the node array.
    MeshNodeOutOfRange {
        node_index: usize,
        node_count: usize,
    },
    /// A skin contains no joints.
    EmptySkin,
    /// The skin has a different number of inverse-bind matrices than joints.
    InverseBindMatrixCountMismatch { joints: usize, matrices: usize },
    /// A skin joint references a node outside the node array.
    JointNodeOutOfRange {
        joint_index: usize,
        node_index: usize,
        node_count: usize,
    },
    /// A local transform or inverse-bind matrix contains a non-finite component.
    NonFiniteInputMatrix {
        node_index: Option<usize>,
        matrix_index: Option<usize>,
    },
    /// A previously validated node global transform was not available.
    GlobalTransformUnavailable { node_index: usize },
    /// The mesh node's global transform cannot be inverted.
    SingularMeshTransform,
    /// Matrix arithmetic produced a non-finite result.
    NonFiniteResult,
}

impl fmt::Display for JointPaletteEvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "joint palette evaluation failed: {self:?}")
    }
}

impl std::error::Error for JointPaletteEvaluationError {}


/// Evaluates every imported node's global matrix from a complete local pose.
///
/// Matrices use the importer's column-major layout and multiply column vectors.
/// Parent relationships are resolved independently of source array traversal order.
/// All affine components are preserved; no TRS decomposition is performed.
///
/// # Errors
///
/// Returns an error for mismatched node data, invalid parent references,
/// hierarchy cycles, non-finite input matrices, or non-finite composed results.
pub fn evaluate_node_global_transforms(
    nodes: &[ImportedNode],
    local_transforms: &[[[f32; 4]; 4]],
) -> Result<Vec<[[f32; 4]; 4]>, JointPaletteEvaluationError> {
    use JointPaletteEvaluationError as Error;

    if local_transforms.len() != nodes.len() {
        return Err(Error::LocalTransformCountMismatch {
            expected: nodes.len(),
            actual: local_transforms.len(),
        });
    }

    for (array_index, node) in nodes.iter().enumerate() {
        if node.index != array_index {
            return Err(Error::NodeIndexMismatch {
                array_index,
                node_index: node.index,
            });
        }
        if let Some(parent_index) = node.parent_index {
            if parent_index >= nodes.len() {
                return Err(Error::ParentOutOfRange {
                    node_index: array_index,
                    parent_index,
                });
            }
        }
        if !matrix_is_finite(&local_transforms[array_index]) {
            return Err(Error::NonFiniteInputMatrix {
                node_index: Some(array_index),
                matrix_index: None,
            });
        }
    }

    let mut globals = vec![None; nodes.len()];
    for start in 0..nodes.len() {
        if globals[start].is_some() {
            continue;
        }

        let mut chain = Vec::new();
        let mut current = start;
        while globals[current].is_none() {
            chain.push(current);
            match nodes[current].parent_index {
                Some(parent) => {
                    if chain.contains(&parent) {
                        return Err(Error::HierarchyCycle { node_index: parent });
                    }
                    current = parent;
                }
                None => break,
            }
        }

        while let Some(node_index) = chain.pop() {
            let local = local_transforms[node_index];
            let global = if let Some(parent_index) = nodes[node_index].parent_index {
                let parent_global =
                    globals[parent_index]
                        .as_ref()
                        .ok_or(Error::GlobalTransformUnavailable {
                            node_index: parent_index,
                        })?;
                multiply(parent_global, &local)
            } else {
                local
            };
            if !matrix_is_finite(&global) {
                return Err(Error::NonFiniteResult);
            }
            globals[node_index] = Some(global);
        }
    }

    globals
        .into_iter()
        .enumerate()
        .map(|(node_index, global)| {
            global.ok_or(Error::GlobalTransformUnavailable { node_index })
        })
        .collect()
}

/// Builds skin matrices in the skin's joint order from a complete local node pose.
///
/// Matrices use the importer's column-major layout and multiply column vectors.
/// The returned mesh-local palette is
/// `inverse(global_mesh) * global_joint * inverse_bind`; callers apply the
/// mesh node's global transform separately as the model transform.
///
/// `local_transforms` must be in source-node order and contain the evaluated
/// local matrix for every node. Supplying matrices rather than decomposed TRS
/// preserves valid affine transforms (including shear) from imported nodes.
///
/// # Errors
///
/// Returns an error for mismatched or invalid node data, hierarchy cycles,
/// invalid skin references, malformed inverse-bind data, singular mesh
/// transforms, or non-finite matrix results. No partial palette is returned.
pub fn evaluate_joint_palette(
    nodes: &[ImportedNode],
    local_transforms: &[[[f32; 4]; 4]],
    skin: &ImportedSkin,
    mesh_node_index: usize,
) -> Result<Vec<[[f32; 4]; 4]>, JointPaletteEvaluationError> {
    use JointPaletteEvaluationError as Error;

    validate_inputs(nodes, local_transforms, skin, mesh_node_index)?;

    let globals = evaluate_node_global_transforms(nodes, local_transforms)?;
    let mesh_global = &globals[mesh_node_index];
    let inverse_mesh = inverse(mesh_global).ok_or(Error::SingularMeshTransform)?;

    skin.joints
        .iter()
        .zip(&skin.inverse_bind_matrices)
        .map(|(&joint_node_index, inverse_bind)| {
            let joint_global = &globals[joint_node_index];
            let mesh_local_joint = multiply(&inverse_mesh, joint_global);
            let palette_matrix = multiply(&mesh_local_joint, inverse_bind);
            if matrix_is_finite(&palette_matrix) {
                Ok(palette_matrix)
            } else {
                Err(Error::NonFiniteResult)
            }
        })
        .collect()
}

fn validate_inputs(
    nodes: &[ImportedNode],
    local_transforms: &[[[f32; 4]; 4]],
    skin: &ImportedSkin,
    mesh_node_index: usize,
) -> Result<(), JointPaletteEvaluationError> {
    use JointPaletteEvaluationError as Error;

    if local_transforms.len() != nodes.len() {
        return Err(Error::LocalTransformCountMismatch {
            expected: nodes.len(),
            actual: local_transforms.len(),
        });
    }
    if mesh_node_index >= nodes.len() {
        return Err(Error::MeshNodeOutOfRange {
            node_index: mesh_node_index,
            node_count: nodes.len(),
        });
    }
    if skin.joints.is_empty() {
        return Err(Error::EmptySkin);
    }
    if skin.inverse_bind_matrices.len() != skin.joints.len() {
        return Err(Error::InverseBindMatrixCountMismatch {
            joints: skin.joints.len(),
            matrices: skin.inverse_bind_matrices.len(),
        });
    }

    for (array_index, node) in nodes.iter().enumerate() {
        if node.index != array_index {
            return Err(Error::NodeIndexMismatch {
                array_index,
                node_index: node.index,
            });
        }
        if let Some(parent_index) = node.parent_index {
            if parent_index >= nodes.len() {
                return Err(Error::ParentOutOfRange {
                    node_index: array_index,
                    parent_index,
                });
            }
        }
        if !matrix_is_finite(&local_transforms[array_index]) {
            return Err(Error::NonFiniteInputMatrix {
                node_index: Some(array_index),
                matrix_index: None,
            });
        }
    }
    for (matrix_index, matrix) in skin.inverse_bind_matrices.iter().enumerate() {
        if !matrix_is_finite(matrix) {
            return Err(Error::NonFiniteInputMatrix {
                node_index: None,
                matrix_index: Some(matrix_index),
            });
        }
    }
    for (joint_index, &node_index) in skin.joints.iter().enumerate() {
        if node_index >= nodes.len() {
            return Err(Error::JointNodeOutOfRange {
                joint_index,
                node_index,
                node_count: nodes.len(),
            });
        }
    }
    Ok(())
}

fn matrix_is_finite(matrix: &[[f32; 4]; 4]) -> bool {
    matrix.iter().flatten().all(|value| value.is_finite())
}

/// Multiplies column-major matrices that operate on column vectors.
fn multiply(left: &[[f32; 4]; 4], right: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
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

/// Inverts a column-major matrix using pivoted Gauss-Jordan elimination.
fn inverse(matrix: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut augmented = [[0.0_f64; 8]; 4];
    for row in 0..4 {
        for column in 0..4 {
            augmented[row][column] = f64::from(matrix[column][row]);
        }
        augmented[row][row + 4] = 1.0;
    }

    for pivot_column in 0..4 {
        let pivot_row = (pivot_column..4).max_by(|&left, &right| {
            augmented[left][pivot_column]
                .abs()
                .total_cmp(&augmented[right][pivot_column].abs())
        })?;
        let pivot = augmented[pivot_row][pivot_column];
        if !pivot.is_finite() || pivot == 0.0 {
            return None;
        }
        augmented.swap(pivot_column, pivot_row);

        let divisor = augmented[pivot_column][pivot_column];
        for value in &mut augmented[pivot_column] {
            *value /= divisor;
        }
        for row in 0..4 {
            if row == pivot_column {
                continue;
            }
            let factor = augmented[row][pivot_column];
            let pivot_values = augmented[pivot_column];
            for (value, pivot_value) in augmented[row].iter_mut().zip(pivot_values) {
                *value -= factor * pivot_value;
            }
        }
    }

    let mut result = [[0.0_f32; 4]; 4];
    for row in 0..4 {
        for column in 0..4 {
            let wide_value = augmented[row][column + 4];
            if !wide_value.is_finite() || wide_value.abs() > f64::from(f32::MAX) {
                return None;
            }
            // The explicit range check above makes this narrowing conversion safe.
            #[allow(clippy::cast_possible_truncation)]
            let value = wide_value as f32;
            if !value.is_finite() {
                return None;
            }
            result[column][row] = value;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use zyne_assets::{ImportedNode, ImportedSkin};

    use super::{JointPaletteEvaluationError as Error, evaluate_joint_palette};

    fn matrix(translation: [f32; 3]) -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [translation[0], translation[1], translation[2], 1.0],
        ]
    }

    fn node(index: usize, parent_index: Option<usize>) -> ImportedNode {
        ImportedNode {
            index,
            name: None,
            parent_index,
            children: Vec::new(),
            local_transform: matrix([0.0; 3]),
            mesh_index: None,
            skin_index: None,
        }
    }

    fn skin(joints: Vec<usize>, inverse_bind_matrices: Vec<[[f32; 4]; 4]>) -> ImportedSkin {
        ImportedSkin {
            index: 0,
            name: None,
            joints,
            skeleton_root: None,
            inverse_bind_matrices,
        }
    }

    #[test]
    fn evaluates_node_globals_for_out_of_order_parent_chains_and_preserves_shear() {
        let nodes = [
            node(0, Some(2)),
            node(1, Some(0)),
            node(2, None),
        ];
        let mut locals = [
            matrix([0.0, 3.0, 0.0]),
            matrix([0.0, 0.0, 4.0]),
            matrix([2.0, 0.0, 0.0]),
        ];
        locals[0][1][0] = 0.25;

        let globals = super::evaluate_node_global_transforms(&nodes, &locals)
            .expect("out-of-order hierarchy should evaluate");

        assert_eq!(globals[0][3], [2.0, 3.0, 0.0, 1.0]);
        assert_eq!(globals[1][3], [2.0, 3.0, 4.0, 1.0]);
        assert_eq!(globals[0][1][0], 0.25);
    }

    #[test]
    fn node_global_evaluation_rejects_cycles_and_invalid_parent_indices() {
        let cycle = [node(0, Some(1)), node(1, Some(0))];
        assert_eq!(
            super::evaluate_node_global_transforms(&cycle, &[matrix([0.0; 3]); 2]),
            Err(Error::HierarchyCycle { node_index: 0 })
        );

        let invalid_parent = [node(0, Some(4))];
        assert_eq!(
            super::evaluate_node_global_transforms(&invalid_parent, &[matrix([0.0; 3])]),
            Err(Error::ParentOutOfRange {
                node_index: 0,
                parent_index: 4
            })
        );
    }

    #[test]
    fn builds_identity_palette_for_identity_mesh_joint_and_bind_pose() {
        let nodes = [node(0, None), node(1, None)];
        let result = evaluate_joint_palette(
            &nodes,
            &[matrix([0.0; 3]); 2],
            &skin(vec![1], vec![matrix([0.0; 3])]),
            0,
        )
        .expect("identity palette should evaluate");
        assert_eq!(result, vec![matrix([0.0; 3])]);
    }

    #[test]
    fn combines_parent_local_transforms_in_source_hierarchy_order() {
        let nodes = [
            node(0, None),
            node(1, Some(0)),
            node(2, Some(1)),
            node(3, None),
        ];
        let locals = [
            matrix([2.0, 0.0, 0.0]),
            matrix([0.0, 3.0, 0.0]),
            matrix([0.0, 0.0, 4.0]),
            matrix([0.0; 3]),
        ];
        let result =
            evaluate_joint_palette(&nodes, &locals, &skin(vec![2], vec![matrix([0.0; 3])]), 3)
                .expect("hierarchy palette should evaluate");
        assert_eq!(result[0][3], [2.0, 3.0, 4.0, 1.0]);
    }

    #[test]
    fn converts_joint_global_transform_into_mesh_local_space() {
        let nodes = [node(0, None), node(1, None)];
        let locals = [matrix([5.0, 0.0, 0.0]), matrix([8.0, 2.0, 0.0])];
        let result =
            evaluate_joint_palette(&nodes, &locals, &skin(vec![1], vec![matrix([0.0; 3])]), 0)
                .expect("mesh-local palette should evaluate");
        assert_eq!(result[0][3], [3.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn applies_inverse_bind_matrix_after_mesh_local_joint_transform() {
        let nodes = [node(0, None), node(1, None)];
        let result = evaluate_joint_palette(
            &nodes,
            &[matrix([5.0, 0.0, 0.0]), matrix([8.0, 0.0, 0.0])],
            &skin(vec![1], vec![matrix([-6.0, 0.0, 0.0])]),
            0,
        )
        .expect("bind matrix should evaluate");
        assert_eq!(result[0][3], [-3.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn preserves_affine_local_matrices_without_trs_decomposition() {
        let mut shear = matrix([0.0; 3]);
        shear[1][0] = 0.25;
        let nodes = [node(0, None), node(1, None)];
        let result = evaluate_joint_palette(
            &nodes,
            &[matrix([0.0; 3]), shear],
            &skin(vec![1], vec![matrix([0.0; 3])]),
            0,
        )
        .expect("affine palette should evaluate");
        assert_eq!(result[0][1][0], 0.25);
    }

    #[test]
    fn rejects_malformed_node_skin_and_matrix_inputs() {
        let nodes = [node(0, None)];
        assert_eq!(
            evaluate_joint_palette(&nodes, &[], &skin(vec![0], vec![matrix([0.0; 3])]), 0),
            Err(Error::LocalTransformCountMismatch {
                expected: 1,
                actual: 0
            })
        );
        assert_eq!(
            evaluate_joint_palette(
                &nodes,
                &[matrix([0.0; 3])],
                &skin(vec![1], vec![matrix([0.0; 3])]),
                0
            ),
            Err(Error::JointNodeOutOfRange {
                joint_index: 0,
                node_index: 1,
                node_count: 1
            })
        );
        assert_eq!(
            evaluate_joint_palette(&nodes, &[matrix([0.0; 3])], &skin(vec![0], vec![]), 0),
            Err(Error::InverseBindMatrixCountMismatch {
                joints: 1,
                matrices: 0
            })
        );
        let mut invalid = matrix([0.0; 3]);
        invalid[0][0] = f32::NAN;
        assert_eq!(
            evaluate_joint_palette(
                &nodes,
                &[invalid],
                &skin(vec![0], vec![matrix([0.0; 3])]),
                0
            ),
            Err(Error::NonFiniteInputMatrix {
                node_index: Some(0),
                matrix_index: None
            })
        );
    }

    #[test]
    fn rejects_cycles_invalid_parents_and_singular_mesh_transforms() {
        let mut cycle = [node(0, Some(1)), node(1, Some(0))];
        assert_eq!(
            evaluate_joint_palette(
                &cycle,
                &[matrix([0.0; 3]); 2],
                &skin(vec![1], vec![matrix([0.0; 3])]),
                0
            ),
            Err(Error::HierarchyCycle { node_index: 0 })
        );

        cycle[0].parent_index = Some(3);
        assert_eq!(
            evaluate_joint_palette(
                &cycle,
                &[matrix([0.0; 3]); 2],
                &skin(vec![1], vec![matrix([0.0; 3])]),
                0
            ),
            Err(Error::ParentOutOfRange {
                node_index: 0,
                parent_index: 3
            })
        );

        let mut singular = matrix([0.0; 3]);
        singular[2][2] = 0.0;
        assert_eq!(
            evaluate_joint_palette(
                &[node(0, None)],
                &[singular],
                &skin(vec![0], vec![matrix([0.0; 3])]),
                0
            ),
            Err(Error::SingularMeshTransform)
        );
    }
}
