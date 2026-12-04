//! glTF 2.0 and GLB 2.0 import into renderer-neutral CPU data.

use std::fmt;
use std::path::Path;

use gltf::image::Format as ImageFormat;
use gltf::mesh::Mode;

/// A successfully imported glTF asset containing CPU-side mesh and image data.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedAsset {
    /// Meshes in source-document order.
    pub meshes: Vec<ImportedMesh>,
    /// Images in source-document order.
    pub images: Vec<ImportedImage>,
    /// Nodes in source-document order, preserving the source hierarchy.
    pub nodes: Vec<ImportedNode>,
    /// Skin definitions in source-document order.
    pub skins: Vec<ImportedSkin>,
    /// Animation clips in source-document order.
    pub animations: Vec<ImportedAnimation>,
}

/// A glTF node with its local transform and source hierarchy references.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedNode {
    /// Source-document node index.
    pub index: usize,
    /// Optional source name.
    pub name: Option<String>,
    /// Parent node index, when this node is not a hierarchy root.
    pub parent_index: Option<usize>,
    /// Child node indices in source order.
    pub children: Vec<usize>,
    /// Local transform matrix in column-major order.
    pub local_transform: [[f32; 4]; 4],
    /// Source mesh index attached to this node, if any.
    pub mesh_index: Option<usize>,
    /// Source skin index attached to this node, if any.
    pub skin_index: Option<usize>,
}

/// A glTF skin definition referencing source node indices.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedSkin {
    /// Source-document skin index.
    pub index: usize,
    /// Optional source name.
    pub name: Option<String>,
    /// Joint node indices in source order.
    pub joints: Vec<usize>,
    /// Optional skeleton root node index.
    pub skeleton_root: Option<usize>,
    /// Inverse bind matrices in joint order and column-major layout.
    pub inverse_bind_matrices: Vec<[[f32; 4]; 4]>,
}

/// An immutable glTF animation clip with source identity and channel order.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedAnimation {
    /// Source-document animation index.
    pub index: usize,
    /// Optional source name.
    pub name: Option<String>,
    /// Animated channels in source order.
    pub channels: Vec<ImportedAnimationChannel>,
}

/// A channel targeting one node property through a source sampler.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedAnimationChannel {
    /// Source channel index within the animation.
    pub index: usize,
    /// Source sampler index within the animation.
    pub sampler_index: usize,
    /// Source node index targeted by this channel.
    pub target_node_index: usize,
    /// Node property targeted by this channel.
    pub target_path: AnimationTargetPath,
    /// Interpolation mode from the source sampler.
    pub interpolation: AnimationInterpolation,
    /// Input key times in seconds, in source order.
    pub key_times: Vec<f32>,
    /// Typed output values in key-time order.
    pub outputs: ImportedAnimationOutputs,
}

/// A supported node property animation target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationTargetPath {
    /// Local translation vector.
    Translation,
    /// Local rotation quaternion.
    Rotation,
    /// Local scale vector.
    Scale,
}

/// A glTF sampler interpolation mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationInterpolation {
    /// Linear interpolation between keyframes.
    Linear,
    /// Hold the previous keyframe until the next key time.
    Step,
    /// Cubic spline interpolation with per-key in/out tangents.
    CubicSpline,
}

/// Typed animation output values. Translation and scale share the same vector shape.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportedAnimationOutputs {
    /// Translation or scale vector keyframes.
    Vector3(Vec<ImportedVector3Keyframe>),
    /// Rotation quaternion keyframes.
    Rotation(Vec<ImportedRotationKeyframe>),
}

/// A vector keyframe. Cubic spline channels retain both source tangents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImportedVector3Keyframe {
    /// Incoming cubic-spline tangent, absent for linear and step interpolation.
    pub in_tangent: Option<[f32; 3]>,
    /// Translation or scale value at this key time.
    pub value: [f32; 3],
    /// Outgoing cubic-spline tangent, absent for linear and step interpolation.
    pub out_tangent: Option<[f32; 3]>,
}

/// A quaternion keyframe. Cubic spline channels retain both source tangents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImportedRotationKeyframe {
    /// Incoming cubic-spline tangent, absent for linear and step interpolation.
    pub in_tangent: Option<[f32; 4]>,
    /// Rotation quaternion at this key time.
    pub value: [f32; 4],
    /// Outgoing cubic-spline tangent, absent for linear and step interpolation.
    pub out_tangent: Option<[f32; 4]>,
}

/// A source mesh and its primitive list.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedMesh {
    /// Source-document mesh index.
    pub index: usize,
    /// Optional source name.
    pub name: Option<String>,
    /// Mesh primitives in source order.
    pub primitives: Vec<ImportedPrimitive>,
}

type JointIndices = Vec<[u16; 8]>;
type JointWeights = Vec<[f32; 8]>;
type ImportedJointInfluences = (Option<JointIndices>, Option<JointWeights>);

/// A triangle primitive with validated vertex and index data.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPrimitive {
    /// Source primitive index within its mesh.
    pub index: usize,
    /// Source material index, if the primitive references a material.
    pub material_index: Option<usize>,
    /// Required local-space positions.
    pub positions: Vec<[f32; 3]>,
    /// Optional vertex normals.
    pub normals: Option<Vec<[f32; 3]>>,
    /// Optional first texture-coordinate set, converted to f32.
    pub tex_coords_0: Option<Vec<[f32; 2]>>,
    /// Optional four joint indices per vertex from glTF `JOINTS_0` and `JOINTS_1`.
    /// The first four entries correspond to set 0, the last four to set 1.
    pub joint_indices: Option<Vec<[u16; 8]>>,
    /// Optional normalized joint weights per vertex, matching `joint_indices`.
    pub joint_weights: Option<Vec<[f32; 8]>>,
    /// Triangle indices. Non-indexed primitives receive sequential indices.
    pub indices: Vec<u32>,
}

impl ImportedPrimitive {
    /// Returns normalized vertex normals, generating area-weighted normals when
    /// the source primitive does not provide them.
    ///
    /// Degenerate triangles do not contribute to generated normals. Vertices
    /// without a usable normal receive the deterministic up direction.
    #[must_use]
    pub fn resolved_normals(&self) -> Vec<[f32; 3]> {
        if let Some(normals) = &self.normals {
            return normals.iter().copied().map(normalize_or_up).collect();
        }

        let mut accumulated = vec![[0.0_f64; 3]; self.positions.len()];
        for triangle in self.indices.chunks_exact(3) {
            let a = self.positions[triangle[0] as usize].map(f64::from);
            let b = self.positions[triangle[1] as usize].map(f64::from);
            let c = self.positions[triangle[2] as usize].map(f64::from);
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let face_normal = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];

            if face_normal.iter().all(|component| component.is_finite())
                && face_normal.iter().any(|component| *component != 0.0)
            {
                for &index in triangle {
                    let normal = &mut accumulated[index as usize];
                    for axis in 0..3 {
                        normal[axis] += face_normal[axis];
                    }
                }
            }
        }

        accumulated.into_iter().map(normalize_f64_or_up).collect()
    }
}

fn normalize_or_up(normal: [f32; 3]) -> [f32; 3] {
    normalize_f64_or_up(normal.map(f64::from))
}

#[allow(clippy::cast_possible_truncation)] // The normalized components are bounded to [-1, 1].
fn normalize_f64_or_up(normal: [f64; 3]) -> [f32; 3] {
    let length_squared = normal
        .iter()
        .map(|component| component * component)
        .sum::<f64>();
    if !length_squared.is_finite() || length_squared <= f64::MIN_POSITIVE {
        return [0.0, 1.0, 0.0];
    }

    let inverse_length = length_squared.sqrt().recip();
    let normalized = normal.map(|component| (component * inverse_length) as f32);
    if normalized.iter().all(|component| component.is_finite()) {
        normalized
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Decoded image data in its source pixel format.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedImage {
    /// Source-document image index.
    pub index: usize,
    /// Optional source name.
    pub name: Option<String>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Decoded channel layout and component width.
    pub format: ImageFormat,
    /// Owned, tightly packed pixel bytes.
    pub pixels: Vec<u8>,
}

/// Errors returned when a source asset cannot be imported safely.
#[derive(Debug)]
pub enum ImportError {
    /// The glTF parser, validator, buffer loader, or image decoder failed.
    Gltf(Box<gltf::Error>),
    /// A required extension is not implemented by this importer.
    UnsupportedRequiredExtension(String),
    /// A primitive uses a topology other than triangles.
    UnsupportedPrimitiveMode {
        mesh_index: usize,
        primitive_index: usize,
        mode: Mode,
    },
    /// A triangle primitive does not provide positions.
    MissingPositions {
        mesh_index: usize,
        primitive_index: usize,
    },
    /// A vertex position contains NaN or infinity.
    NonFiniteAttribute {
        attribute: &'static str,
        mesh_index: usize,
        primitive_index: usize,
        element_index: usize,
    },
    /// An optional vertex attribute has a different element count.
    AttributeCountMismatch {
        attribute: &'static str,
        mesh_index: usize,
        primitive_index: usize,
        expected: usize,
        actual: usize,
    },
    /// A vertex index is outside the primitive's position array.
    IndexOutOfBounds {
        mesh_index: usize,
        primitive_index: usize,
        index: u32,
        vertex_count: usize,
    },
    /// Triangle index count is not divisible by three.
    InvalidTriangleIndexCount {
        mesh_index: usize,
        primitive_index: usize,
        index_count: usize,
    },
    /// A source mesh contains too many vertices for 32-bit indices.
    TooManyVertices {
        mesh_index: usize,
        primitive_index: usize,
    },
    /// Decoded image dimensions or pixel byte count are invalid.
    InvalidImageData { image_index: usize },
    /// A node has a non-finite local transform.
    NonFiniteNodeTransform { node_index: usize },
    /// A node is referenced as a child by more than one parent.
    InvalidNodeHierarchy {
        node_index: usize,
        parent_index: usize,
    },
    /// An inverse-bind matrix accessor has fewer entries than the skin has joints.
    InverseBindMatrixCountMismatch {
        skin_index: usize,
        expected: usize,
        actual: usize,
    },
    /// An inverse-bind matrix accessor is declared but its data cannot be read.
    MissingInverseBindMatrixData { skin_index: usize },
    /// A skin does not contain any joints.
    EmptySkinJoints { skin_index: usize },
    /// A skin references the same joint node more than once.
    DuplicateSkinJoint {
        skin_index: usize,
        node_index: usize,
    },
    /// A skin joint references a node that does not exist.
    InvalidSkinJointNode {
        skin_index: usize,
        node_index: usize,
    },
    /// A skin skeleton root references a node that does not exist.
    InvalidSkinSkeletonRootNode {
        skin_index: usize,
        node_index: usize,
    },
    /// A node references a skin that does not exist.
    InvalidNodeSkinReference {
        node_index: usize,
        skin_index: usize,
    },
    /// A vertex joint index is outside the skin bound to the node's mesh.
    JointIndexOutOfBounds {
        node_index: usize,
        mesh_index: usize,
        skin_index: usize,
        primitive_index: usize,
        vertex_index: usize,
        influence_index: usize,
        joint_index: u16,
        joint_count: usize,
    },
    /// `JOINTS_n` and `WEIGHTS_n` are not both present.
    IncompleteJointInfluenceSet {
        mesh_index: usize,
        primitive_index: usize,
        set: usize,
    },
    /// A joint weight is negative or non-finite.
    InvalidJointWeight {
        mesh_index: usize,
        primitive_index: usize,
        set: usize,
        element_index: usize,
        component_index: usize,
    },
    /// Animation channel data is malformed or uses an unsupported target.
    InvalidAnimationData {
        animation_index: usize,
        channel_index: Option<usize>,
        reason: &'static str,
    },
    /// An inverse-bind matrix contains NaN or infinity.
    NonFiniteInverseBindMatrix {
        skin_index: usize,
        matrix_index: usize,
    },
}

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(result) = self.fmt_skin_error(formatter) {
            return result;
        }
        if let Some(result) = self.fmt_skin_binding_error(formatter) {
            return result;
        }
        if let Some(result) = self.fmt_joint_influence_error(formatter) {
            return result;
        }
        self.fmt_general_error(formatter)
    }
}

impl ImportError {
    fn fmt_general_error(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gltf(error) => write!(formatter, "glTF import failed: {error}"),
            Self::UnsupportedRequiredExtension(extension) => write!(
                formatter,
                "required glTF extension is unsupported: {extension}"
            ),
            Self::UnsupportedPrimitiveMode {
                mesh_index,
                primitive_index,
                mode,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} uses unsupported topology {mode:?}"
            ),
            Self::MissingPositions {
                mesh_index,
                primitive_index,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} has no POSITION attribute"
            ),
            Self::NonFiniteAttribute {
                attribute,
                mesh_index,
                primitive_index,
                element_index,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} {attribute} element {element_index} contains a non-finite value"
            ),
            Self::AttributeCountMismatch {
                attribute,
                mesh_index,
                primitive_index,
                expected,
                actual,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} {attribute} count is {actual}, expected {expected}"
            ),
            Self::IndexOutOfBounds {
                mesh_index,
                primitive_index,
                index,
                vertex_count,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} index {index} exceeds vertex count {vertex_count}"
            ),
            Self::InvalidTriangleIndexCount {
                mesh_index,
                primitive_index,
                index_count,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} has {index_count} indices; triangle lists require a multiple of three"
            ),
            Self::TooManyVertices {
                mesh_index,
                primitive_index,
            } => write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} exceeds the u32 vertex index limit"
            ),
            Self::InvalidImageData { image_index } => write!(
                formatter,
                "image {image_index} has invalid dimensions or pixel data"
            ),
            Self::NonFiniteNodeTransform { node_index } => write!(
                formatter,
                "node {node_index} contains a non-finite local transform"
            ),
            Self::InvalidNodeHierarchy {
                node_index,
                parent_index,
            } => write!(
                formatter,
                "node {node_index} is assigned to multiple parents; conflicting parent {parent_index}"
            ),
            Self::InverseBindMatrixCountMismatch {
                skin_index,
                expected,
                actual,
            } => write!(
                formatter,
                "skin {skin_index} has {actual} inverse-bind matrices, expected at least {expected}"
            ),
            Self::MissingInverseBindMatrixData { skin_index } => write!(
                formatter,
                "skin {skin_index} declares inverse-bind matrices but their data cannot be read"
            ),
            Self::InvalidAnimationData { .. } => self.fmt_animation_error(formatter),
            // All skin-specific variants are formatted by fmt_skin_error above.
            _ => unreachable!("skin import errors are formatted before the general match"),
        }
    }

    fn fmt_animation_error(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::InvalidAnimationData {
            animation_index,
            channel_index,
            reason,
        } = self
        else {
            unreachable!("only animation errors use this formatter");
        };

        if let Some(channel_index) = channel_index {
            write!(
                formatter,
                "animation {animation_index} channel {channel_index}: {reason}"
            )
        } else {
            write!(formatter, "animation {animation_index}: {reason}")
        }
    }

    fn fmt_skin_binding_error(&self, formatter: &mut fmt::Formatter<'_>) -> Option<fmt::Result> {
        match self {
            Self::JointIndexOutOfBounds {
                node_index,
                mesh_index,
                skin_index,
                primitive_index,
                vertex_index,
                influence_index,
                joint_index,
                joint_count,
            } => Some(write!(
                formatter,
                "node {node_index} mesh {mesh_index} skin {skin_index} primitive {primitive_index} vertex {vertex_index} influence {influence_index} references joint index {joint_index}, but the skin has {joint_count} joints"
            )),
            _ => None,
        }
    }

    fn fmt_joint_influence_error(&self, formatter: &mut fmt::Formatter<'_>) -> Option<fmt::Result> {
        match self {
            Self::IncompleteJointInfluenceSet {
                mesh_index,
                primitive_index,
                set,
            } => Some(write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} has an incomplete JOINTS_{set}/WEIGHTS_{set} pair"
            )),
            Self::InvalidJointWeight {
                mesh_index,
                primitive_index,
                set,
                element_index,
                component_index,
            } => Some(write!(
                formatter,
                "mesh {mesh_index} primitive {primitive_index} WEIGHTS_{set} element {element_index} component {component_index} is negative or non-finite"
            )),
            _ => None,
        }
    }

    fn fmt_skin_error(&self, formatter: &mut fmt::Formatter<'_>) -> Option<fmt::Result> {
        match self {
            Self::EmptySkinJoints { skin_index } => Some(write!(
                formatter,
                "skin {skin_index} does not contain any joints"
            )),
            Self::DuplicateSkinJoint {
                skin_index,
                node_index,
            } => Some(write!(
                formatter,
                "skin {skin_index} references joint node {node_index} more than once"
            )),
            Self::InvalidSkinJointNode {
                skin_index,
                node_index,
            } => Some(write!(
                formatter,
                "skin {skin_index} references missing joint node {node_index}"
            )),
            Self::InvalidSkinSkeletonRootNode {
                skin_index,
                node_index,
            } => Some(write!(
                formatter,
                "skin {skin_index} references missing skeleton root node {node_index}"
            )),
            Self::InvalidNodeSkinReference {
                node_index,
                skin_index,
            } => Some(write!(
                formatter,
                "node {node_index} references missing skin {skin_index}"
            )),
            Self::NonFiniteInverseBindMatrix {
                skin_index,
                matrix_index,
            } => Some(write!(
                formatter,
                "skin {skin_index} inverse-bind matrix {matrix_index} contains a non-finite value"
            )),
            _ => None,
        }
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Gltf(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

impl From<gltf::Error> for ImportError {
    fn from(error: gltf::Error) -> Self {
        Self::Gltf(Box::new(error))
    }
}

/// Imports a glTF 2.0 JSON or GLB 2.0 file from disk.
///
/// External buffers and images are resolved relative to the source file's
/// directory. The result contains owned CPU data and no GPU resources.
///
/// # Errors
///
/// Returns an error for malformed files, missing required data, unsupported
/// required extensions or primitive topologies, invalid vertex attributes,
/// invalid indices, and invalid decoded image data.
pub fn import_gltf(path: impl AsRef<Path>) -> Result<ImportedAsset, ImportError> {
    let (document, buffers, images) = gltf::import(path)?;
    if let Some(extension) = document.extensions_required().next() {
        return Err(ImportError::UnsupportedRequiredExtension(
            extension.to_owned(),
        ));
    }

    let nodes = import_nodes(&document)?;
    let skins = import_skins(&document, &buffers)?;
    let animations = import_animations(&document, &buffers, nodes.len())?;
    let meshes = import_meshes(&document, &buffers)?;
    validate_skin_references(&nodes, &skins)?;
    validate_skin_bindings(&nodes, &skins, &meshes)?;

    Ok(ImportedAsset {
        meshes,
        images: import_images(&document, images)?,
        nodes,
        skins,
        animations,
    })
}

fn validate_skin_references(
    nodes: &[ImportedNode],
    skins: &[ImportedSkin],
) -> Result<(), ImportError> {
    for skin in skins {
        if skin.joints.is_empty() {
            return Err(ImportError::EmptySkinJoints {
                skin_index: skin.index,
            });
        }

        for (joint_position, &node_index) in skin.joints.iter().enumerate() {
            if node_index >= nodes.len() {
                return Err(ImportError::InvalidSkinJointNode {
                    skin_index: skin.index,
                    node_index,
                });
            }
            if skin.joints[..joint_position].contains(&node_index) {
                return Err(ImportError::DuplicateSkinJoint {
                    skin_index: skin.index,
                    node_index,
                });
            }
        }

        if let Some(node_index) = skin.skeleton_root {
            if node_index >= nodes.len() {
                return Err(ImportError::InvalidSkinSkeletonRootNode {
                    skin_index: skin.index,
                    node_index,
                });
            }
        }
    }

    for node in nodes {
        if let Some(skin_index) = node.skin_index {
            if skin_index >= skins.len() {
                return Err(ImportError::InvalidNodeSkinReference {
                    node_index: node.index,
                    skin_index,
                });
            }
        }
    }

    Ok(())
}

fn validate_skin_bindings(
    nodes: &[ImportedNode],
    skins: &[ImportedSkin],
    meshes: &[ImportedMesh],
) -> Result<(), ImportError> {
    for node in nodes {
        let (Some(mesh_index), Some(skin_index)) = (node.mesh_index, node.skin_index) else {
            continue;
        };
        let mesh = &meshes[mesh_index];
        let skin = &skins[skin_index];
        validate_mesh_joint_indices(node.index, mesh, skin)?;
    }
    Ok(())
}

fn validate_mesh_joint_indices(
    node_index: usize,
    mesh: &ImportedMesh,
    skin: &ImportedSkin,
) -> Result<(), ImportError> {
    let joint_count = skin.joints.len();
    for primitive in &mesh.primitives {
        let Some(joint_indices) = &primitive.joint_indices else {
            continue;
        };
        for (vertex_index, influences) in joint_indices.iter().enumerate() {
            for (influence_index, &joint_index) in influences.iter().enumerate() {
                if usize::from(joint_index) >= joint_count {
                    return Err(ImportError::JointIndexOutOfBounds {
                        node_index,
                        mesh_index: mesh.index,
                        skin_index: skin.index,
                        primitive_index: primitive.index,
                        vertex_index,
                        influence_index,
                        joint_index,
                        joint_count,
                    });
                }
            }
        }
    }
    Ok(())
}

fn import_nodes(document: &gltf::Document) -> Result<Vec<ImportedNode>, ImportError> {
    let source_nodes = document.nodes().collect::<Vec<_>>();
    let mut parents = vec![None; source_nodes.len()];

    for node in &source_nodes {
        for child in node.children() {
            let child_index = child.index();
            if parents[child_index].replace(node.index()).is_some() {
                return Err(ImportError::InvalidNodeHierarchy {
                    node_index: child_index,
                    parent_index: node.index(),
                });
            }
        }
    }

    source_nodes
        .into_iter()
        .map(|node| {
            let index = node.index();
            let local_transform = node.transform().matrix();
            if local_transform
                .iter()
                .flatten()
                .any(|component| !component.is_finite())
            {
                return Err(ImportError::NonFiniteNodeTransform { node_index: index });
            }

            Ok(ImportedNode {
                index,
                name: node.name().map(str::to_owned),
                parent_index: parents[index],
                children: node.children().map(|child| child.index()).collect(),
                local_transform,
                mesh_index: node.mesh().map(|mesh| mesh.index()),
                skin_index: node.skin().map(|skin| skin.index()),
            })
        })
        .collect()
}

fn import_skins(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Result<Vec<ImportedSkin>, ImportError> {
    document
        .skins()
        .map(|skin| {
            let index = skin.index();
            let joints = skin.joints().map(|joint| joint.index()).collect::<Vec<_>>();
            let inverse_bind_matrices = if let Some(accessor) = skin.inverse_bind_matrices() {
                if accessor.count() < joints.len() {
                    return Err(ImportError::InverseBindMatrixCountMismatch {
                        skin_index: index,
                        expected: joints.len(),
                        actual: accessor.count(),
                    });
                }
                let reader =
                    skin.reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
                let matrices = reader
                    .read_inverse_bind_matrices()
                    .ok_or(ImportError::MissingInverseBindMatrixData { skin_index: index })?
                    .take(joints.len())
                    .collect::<Vec<_>>();
                for (matrix_index, matrix) in matrices.iter().enumerate() {
                    if matrix
                        .iter()
                        .flatten()
                        .any(|component| !component.is_finite())
                    {
                        return Err(ImportError::NonFiniteInverseBindMatrix {
                            skin_index: index,
                            matrix_index,
                        });
                    }
                }
                matrices
            } else {
                vec![identity_matrix(); joints.len()]
            };

            Ok(ImportedSkin {
                index,
                name: skin.name().map(str::to_owned),
                joints,
                skeleton_root: skin.skeleton().map(|node| node.index()),
                inverse_bind_matrices,
            })
        })
        .collect()
}

fn import_animations(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    node_count: usize,
) -> Result<Vec<ImportedAnimation>, ImportError> {
    document
        .animations()
        .map(|animation| import_animation(&animation, buffers, node_count))
        .collect()
}

fn import_animation(
    animation: &gltf::animation::Animation<'_>,
    buffers: &[gltf::buffer::Data],
    node_count: usize,
) -> Result<ImportedAnimation, ImportError> {
    let index = animation.index();
    let channels = animation
        .channels()
        .map(|channel| import_animation_channel(&channel, buffers, node_count, index))
        .collect::<Result<Vec<_>, _>>()?;
    if channels.is_empty() {
        return Err(ImportError::InvalidAnimationData {
            animation_index: index,
            channel_index: None,
            reason: "animation contains no channels",
        });
    }
    Ok(ImportedAnimation {
        index,
        name: animation.name().map(str::to_owned),
        channels,
    })
}

fn import_animation_channel(
    channel: &gltf::animation::Channel<'_>,
    buffers: &[gltf::buffer::Data],
    node_count: usize,
    animation_index: usize,
) -> Result<ImportedAnimationChannel, ImportError> {
    let channel_index = channel.index();
    let sampler = channel.sampler();
    let target = channel.target();
    let target_node_index = target.node().index();
    if target_node_index >= node_count {
        return Err(animation_error(
            animation_index,
            channel_index,
            "target node index is outside the imported node list",
        ));
    }
    let target_path = match target.property() {
        gltf::animation::Property::Translation => AnimationTargetPath::Translation,
        gltf::animation::Property::Rotation => AnimationTargetPath::Rotation,
        gltf::animation::Property::Scale => AnimationTargetPath::Scale,
        gltf::animation::Property::MorphTargetWeights => {
            return Err(animation_error(
                animation_index,
                channel_index,
                "morph target weight channels are not supported",
            ));
        }
    };
    let interpolation = match sampler.interpolation() {
        gltf::animation::Interpolation::Linear => AnimationInterpolation::Linear,
        gltf::animation::Interpolation::Step => AnimationInterpolation::Step,
        gltf::animation::Interpolation::CubicSpline => AnimationInterpolation::CubicSpline,
    };
    let reader = channel.reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
    let key_times = reader
        .read_inputs()
        .ok_or_else(|| {
            animation_error(
                animation_index,
                channel_index,
                "input key-time data cannot be read",
            )
        })?
        .collect::<Vec<_>>();
    validate_animation_times(&key_times, interpolation, animation_index, channel_index)?;
    let source_outputs = reader.read_outputs().ok_or_else(|| {
        animation_error(
            animation_index,
            channel_index,
            "output keyframe data cannot be read",
        )
    })?;
    let outputs = import_animation_outputs(
        source_outputs,
        target_path,
        interpolation,
        key_times.len(),
        animation_index,
        channel_index,
    )?;
    Ok(ImportedAnimationChannel {
        index: channel_index,
        sampler_index: sampler.index(),
        target_node_index,
        target_path,
        interpolation,
        key_times,
        outputs,
    })
}

fn animation_error(
    animation_index: usize,
    channel_index: usize,
    reason: &'static str,
) -> ImportError {
    ImportError::InvalidAnimationData {
        animation_index,
        channel_index: Some(channel_index),
        reason,
    }
}

fn validate_animation_times(
    key_times: &[f32],
    interpolation: AnimationInterpolation,
    animation_index: usize,
    channel_index: usize,
) -> Result<(), ImportError> {
    if key_times.is_empty()
        || key_times.iter().any(|time| !time.is_finite())
        || key_times.windows(2).any(|pair| pair[1] <= pair[0])
    {
        return Err(animation_error(
            animation_index,
            channel_index,
            "key times must be non-empty, finite, and strictly increasing",
        ));
    }
    if interpolation == AnimationInterpolation::CubicSpline && key_times.len() < 2 {
        return Err(animation_error(
            animation_index,
            channel_index,
            "CUBICSPLINE requires at least two keyframes",
        ));
    }
    Ok(())
}

fn import_animation_outputs(
    source: gltf::animation::util::ReadOutputs<'_>,
    target_path: AnimationTargetPath,
    interpolation: AnimationInterpolation,
    key_count: usize,
    animation_index: usize,
    channel_index: usize,
) -> Result<ImportedAnimationOutputs, ImportError> {
    match (target_path, source) {
        (
            AnimationTargetPath::Translation | AnimationTargetPath::Scale,
            gltf::animation::util::ReadOutputs::Translations(values)
            | gltf::animation::util::ReadOutputs::Scales(values),
        ) => import_vector3_keyframes(
            values.collect(),
            interpolation,
            key_count,
            animation_index,
            channel_index,
        )
        .map(ImportedAnimationOutputs::Vector3),
        (AnimationTargetPath::Rotation, gltf::animation::util::ReadOutputs::Rotations(values)) => {
            import_rotation_keyframes(
                values.into_f32().collect(),
                interpolation,
                key_count,
                animation_index,
                channel_index,
            )
            .map(ImportedAnimationOutputs::Rotation)
        }
        _ => Err(animation_error(
            animation_index,
            channel_index,
            "output accessor shape does not match the channel target",
        )),
    }
}

fn expected_animation_output_count(
    interpolation: AnimationInterpolation,
    key_count: usize,
    animation_index: usize,
    channel_index: usize,
) -> Result<usize, ImportError> {
    let multiplier = if interpolation == AnimationInterpolation::CubicSpline {
        3
    } else {
        1
    };
    key_count.checked_mul(multiplier).ok_or_else(|| {
        animation_error(
            animation_index,
            channel_index,
            "expected output element count overflows usize",
        )
    })
}

fn import_vector3_keyframes(
    values: Vec<[f32; 3]>,
    interpolation: AnimationInterpolation,
    key_count: usize,
    animation_index: usize,
    channel_index: usize,
) -> Result<Vec<ImportedVector3Keyframe>, ImportError> {
    let expected =
        expected_animation_output_count(interpolation, key_count, animation_index, channel_index)?;
    if values.len() != expected {
        return Err(animation_error(
            animation_index,
            channel_index,
            "VEC3 output count does not match interpolation and input key count",
        ));
    }
    if values.iter().flatten().any(|value| !value.is_finite()) {
        return Err(animation_error(
            animation_index,
            channel_index,
            "VEC3 output contains a non-finite value",
        ));
    }
    if interpolation == AnimationInterpolation::CubicSpline {
        Ok(values
            .chunks_exact(3)
            .map(|key| ImportedVector3Keyframe {
                in_tangent: Some(key[0]),
                value: key[1],
                out_tangent: Some(key[2]),
            })
            .collect())
    } else {
        Ok(values
            .into_iter()
            .map(|value| ImportedVector3Keyframe {
                in_tangent: None,
                value,
                out_tangent: None,
            })
            .collect())
    }
}

fn import_rotation_keyframes(
    values: Vec<[f32; 4]>,
    interpolation: AnimationInterpolation,
    key_count: usize,
    animation_index: usize,
    channel_index: usize,
) -> Result<Vec<ImportedRotationKeyframe>, ImportError> {
    let expected =
        expected_animation_output_count(interpolation, key_count, animation_index, channel_index)?;
    if values.len() != expected {
        return Err(animation_error(
            animation_index,
            channel_index,
            "VEC4 output count does not match interpolation and input key count",
        ));
    }
    if values.iter().flatten().any(|value| !value.is_finite()) {
        return Err(animation_error(
            animation_index,
            channel_index,
            "VEC4 output contains a non-finite value",
        ));
    }
    if interpolation == AnimationInterpolation::CubicSpline {
        Ok(values
            .chunks_exact(3)
            .map(|key| ImportedRotationKeyframe {
                in_tangent: Some(key[0]),
                value: key[1],
                out_tangent: Some(key[2]),
            })
            .collect())
    } else {
        Ok(values
            .into_iter()
            .map(|value| ImportedRotationKeyframe {
                in_tangent: None,
                value,
                out_tangent: None,
            })
            .collect())
    }
}

const fn identity_matrix() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn import_meshes(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Result<Vec<ImportedMesh>, ImportError> {
    document
        .meshes()
        .map(|mesh| import_mesh(&mesh, buffers))
        .collect()
}

fn import_mesh(
    mesh: &gltf::Mesh<'_>,
    buffers: &[gltf::buffer::Data],
) -> Result<ImportedMesh, ImportError> {
    let mesh_index = mesh.index();
    let primitives = mesh
        .primitives()
        .enumerate()
        .map(|(primitive_index, primitive)| {
            import_primitive(&primitive, mesh_index, primitive_index, buffers)
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ImportedMesh {
        index: mesh_index,
        name: mesh.name().map(str::to_owned),
        primitives,
    })
}

fn import_primitive(
    primitive: &gltf::Primitive<'_>,
    mesh_index: usize,
    primitive_index: usize,
    buffers: &[gltf::buffer::Data],
) -> Result<ImportedPrimitive, ImportError> {
    let mode = primitive.mode();
    if mode != Mode::Triangles {
        return Err(ImportError::UnsupportedPrimitiveMode {
            mesh_index,
            primitive_index,
            mode,
        });
    }

    let reader =
        primitive.reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
    let positions = reader
        .read_positions()
        .ok_or(ImportError::MissingPositions {
            mesh_index,
            primitive_index,
        })?
        .collect::<Vec<_>>();
    validate_finite_vectors3(&positions, "POSITION", mesh_index, primitive_index)?;

    let normals = reader.read_normals().map(Iterator::collect::<Vec<_>>);
    validate_attribute_count(
        "NORMAL",
        normals.as_ref().map(Vec::len),
        positions.len(),
        mesh_index,
        primitive_index,
    )?;
    if let Some(values) = &normals {
        validate_finite_vectors3(values, "NORMAL", mesh_index, primitive_index)?;
    }

    let tex_coords_0 = reader
        .read_tex_coords(0)
        .map(|coordinates| coordinates.into_f32().collect::<Vec<_>>());
    validate_attribute_count(
        "TEXCOORD_0",
        tex_coords_0.as_ref().map(Vec::len),
        positions.len(),
        mesh_index,
        primitive_index,
    )?;
    if let Some(values) = &tex_coords_0 {
        for (element_index, coordinate) in values.iter().enumerate() {
            if coordinate.iter().any(|component| !component.is_finite()) {
                return Err(ImportError::NonFiniteAttribute {
                    attribute: "TEXCOORD_0",
                    mesh_index,
                    primitive_index,
                    element_index,
                });
            }
        }
    }

    let (joint_indices, joint_weights) = read_joint_influences(
        primitive,
        buffers,
        positions.len(),
        mesh_index,
        primitive_index,
    )?;

    let indices = if let Some(source_indices) = reader.read_indices() {
        source_indices.into_u32().collect::<Vec<_>>()
    } else {
        let vertex_count =
            u32::try_from(positions.len()).map_err(|_| ImportError::TooManyVertices {
                mesh_index,
                primitive_index,
            })?;
        (0..vertex_count).collect()
    };

    if indices.len() % 3 != 0 {
        return Err(ImportError::InvalidTriangleIndexCount {
            mesh_index,
            primitive_index,
            index_count: indices.len(),
        });
    }
    for &index in &indices {
        if !usize::try_from(index).is_ok_and(|value| value < positions.len()) {
            return Err(ImportError::IndexOutOfBounds {
                mesh_index,
                primitive_index,
                index,
                vertex_count: positions.len(),
            });
        }
    }

    Ok(ImportedPrimitive {
        index: primitive_index,
        material_index: primitive.material().index(),
        positions,
        normals,
        tex_coords_0,
        joint_indices,
        joint_weights,
        indices,
    })
}

fn read_joint_influences(
    primitive: &gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
    vertex_count: usize,
    mesh_index: usize,
    primitive_index: usize,
) -> Result<ImportedJointInfluences, ImportError> {
    let reader =
        primitive.reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
    let joints_0 = reader
        .read_joints(0)
        .map(|values| values.into_u16().collect());
    let weights_0 = reader
        .read_weights(0)
        .map(|values| values.into_f32().collect());
    let joints_1 = reader
        .read_joints(1)
        .map(|values| values.into_u16().collect());
    let weights_1 = reader
        .read_weights(1)
        .map(|values| values.into_f32().collect());

    import_joint_influences(
        joints_0,
        weights_0,
        joints_1,
        weights_1,
        vertex_count,
        mesh_index,
        primitive_index,
    )
}

fn import_joint_influences(
    joints_0: Option<Vec<[u16; 4]>>,
    weights_0: Option<Vec<[f32; 4]>>,
    joints_1: Option<Vec<[u16; 4]>>,
    weights_1: Option<Vec<[f32; 4]>>,
    vertex_count: usize,
    mesh_index: usize,
    primitive_index: usize,
) -> Result<ImportedJointInfluences, ImportError> {
    let has_set_0 = joints_0.is_some() || weights_0.is_some();
    let has_set_1 = joints_1.is_some() || weights_1.is_some();
    if joints_0.is_some() != weights_0.is_some() {
        return Err(ImportError::IncompleteJointInfluenceSet {
            mesh_index,
            primitive_index,
            set: 0,
        });
    }
    if joints_1.is_some() != weights_1.is_some() || (has_set_1 && !has_set_0) {
        return Err(ImportError::IncompleteJointInfluenceSet {
            mesh_index,
            primitive_index,
            set: 1,
        });
    }
    if !has_set_0 {
        return Ok((None, None));
    }

    let joints_0 = joints_0.expect("set 0 presence was validated");
    let weights_0 = weights_0.expect("set 0 presence was validated");
    validate_attribute_count(
        "JOINTS_0",
        Some(joints_0.len()),
        vertex_count,
        mesh_index,
        primitive_index,
    )?;
    validate_attribute_count(
        "WEIGHTS_0",
        Some(weights_0.len()),
        vertex_count,
        mesh_index,
        primitive_index,
    )?;

    let joints_1 = joints_1.unwrap_or_else(|| vec![[0_u16; 4]; vertex_count]);
    let weights_1 = weights_1.unwrap_or_else(|| vec![[0.0_f32; 4]; vertex_count]);
    validate_attribute_count(
        "JOINTS_1",
        if has_set_1 {
            Some(joints_1.len())
        } else {
            None
        },
        vertex_count,
        mesh_index,
        primitive_index,
    )?;
    validate_attribute_count(
        "WEIGHTS_1",
        if has_set_1 {
            Some(weights_1.len())
        } else {
            None
        },
        vertex_count,
        mesh_index,
        primitive_index,
    )?;

    let mut joint_indices = Vec::with_capacity(vertex_count);
    let mut joint_weights = Vec::with_capacity(vertex_count);
    for vertex_index in 0..vertex_count {
        let (indices, weights) = combine_joint_influence_vertex(
            joints_0[vertex_index],
            weights_0[vertex_index],
            joints_1[vertex_index],
            weights_1[vertex_index],
            mesh_index,
            primitive_index,
            vertex_index,
        )?;
        joint_indices.push(indices);
        joint_weights.push(weights);
    }

    Ok((Some(joint_indices), Some(joint_weights)))
}

fn combine_joint_influence_vertex(
    joints_0: [u16; 4],
    weights_0: [f32; 4],
    joints_1: [u16; 4],
    weights_1: [f32; 4],
    mesh_index: usize,
    primitive_index: usize,
    vertex_index: usize,
) -> Result<([u16; 8], [f32; 8]), ImportError> {
    let mut indices = [0_u16; 8];
    indices[..4].copy_from_slice(&joints_0);
    indices[4..].copy_from_slice(&joints_1);

    let mut weights = [0.0_f32; 8];
    weights[..4].copy_from_slice(&weights_0);
    weights[4..].copy_from_slice(&weights_1);
    let total = weights.iter().try_fold(0.0_f64, |sum, weight| {
        if !weight.is_finite() || *weight < 0.0 {
            None
        } else {
            Some(sum + f64::from(*weight))
        }
    });
    let Some(total) = total else {
        let (set, component_index) = weights
            .iter()
            .enumerate()
            .find(|(_, weight)| !weight.is_finite() || **weight < 0.0)
            .map_or((0, 0), |(index, _)| (index / 4, index % 4));
        return Err(ImportError::InvalidJointWeight {
            mesh_index,
            primitive_index,
            set,
            element_index: vertex_index,
            component_index,
        });
    };
    if total > 0.0 {
        for weight in &mut weights {
            *weight = normalized_weight(*weight, total);
        }
    }

    Ok((indices, weights))
}

#[allow(clippy::cast_possible_truncation)] // A normalized weight is bounded to [0, 1].
fn normalized_weight(weight: f32, total: f64) -> f32 {
    (f64::from(weight) / total) as f32
}

fn import_images(
    document: &gltf::Document,
    images: Vec<gltf::image::Data>,
) -> Result<Vec<ImportedImage>, ImportError> {
    document
        .images()
        .zip(images)
        .map(|(source_image, image)| {
            if image.width == 0
                || image.height == 0
                || image_byte_len(image.width, image.height, image.format)
                    != Some(image.pixels.len())
            {
                return Err(ImportError::InvalidImageData {
                    image_index: source_image.index(),
                });
            }
            Ok(ImportedImage {
                index: source_image.index(),
                name: source_image.name().map(str::to_owned),
                width: image.width,
                height: image.height,
                format: image.format,
                pixels: image.pixels,
            })
        })
        .collect()
}

fn validate_attribute_count(
    attribute: &'static str,
    actual: Option<usize>,
    expected: usize,
    mesh_index: usize,
    primitive_index: usize,
) -> Result<(), ImportError> {
    if let Some(actual) = actual {
        if actual != expected {
            return Err(ImportError::AttributeCountMismatch {
                attribute,
                mesh_index,
                primitive_index,
                expected,
                actual,
            });
        }
    }
    Ok(())
}

fn validate_finite_vectors3(
    values: &[[f32; 3]],
    attribute: &'static str,
    mesh_index: usize,
    primitive_index: usize,
) -> Result<(), ImportError> {
    for (element_index, value) in values.iter().enumerate() {
        if value.iter().any(|component| !component.is_finite()) {
            return Err(ImportError::NonFiniteAttribute {
                attribute,
                mesh_index,
                primitive_index,
                element_index,
            });
        }
    }
    Ok(())
}

fn image_byte_len(width: u32, height: u32, format: ImageFormat) -> Option<usize> {
    let bytes_per_pixel = match format {
        ImageFormat::R8 => 1,
        ImageFormat::R8G8 | ImageFormat::R16 => 2,
        ImageFormat::R8G8B8 => 3,
        ImageFormat::R8G8B8A8 | ImageFormat::R16G16 => 4,
        ImageFormat::R16G16B16 => 6,
        ImageFormat::R16G16B16A16 => 8,
        ImageFormat::R32G32B32FLOAT => 12,
        ImageFormat::R32G32B32A32FLOAT => 16,
    };
    usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(bytes_per_pixel)
}

#[cfg(test)]
mod tests {
    use super::{ImportError, import_gltf};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    const POSITIONS: [u8; 36] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 128, 63, 0, 0, 0, 0,
    ];
    const PIXEL_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";

    static NEXT_TEST_DIRECTORY_ID: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock should be after Unix epoch")
                .as_nanos();
            let sequence = NEXT_TEST_DIRECTORY_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "zyne-assets-{}-{nonce}-{sequence}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("temporary test directory should be created");
            Self(path)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    fn append_f32s(buffer: &mut Vec<u8>, values: &[f32]) {
        for value in values {
            buffer.extend_from_slice(&value.to_le_bytes());
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn generates_area_weighted_normals_for_missing_source_normals() {
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            normals: None,
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: vec![0, 1, 2, 0, 3, 1],
        };

        let normals = primitive.resolved_normals();
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(normals[0], [0.0, diagonal, diagonal]);
        assert_eq!(normals[1], [0.0, diagonal, diagonal]);
        assert_eq!(normals[2], [0.0, 0.0, 1.0]);
        assert_eq!(normals[3], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn generates_normals_for_small_but_non_degenerate_triangles() {
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0], [0.00001, 0.0, 0.0], [0.0, 0.00001, 0.0]],
            normals: None,
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: vec![0, 1, 2],
        };

        assert_eq!(primitive.resolved_normals(), vec![[0.0, 0.0, 1.0]; 3]);
    }

    #[test]
    fn degenerate_and_unreferenced_vertices_receive_fallback_normals() {
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: None,
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: vec![0, 1, 2],
        };

        assert_eq!(primitive.resolved_normals(), vec![[0.0, 1.0, 0.0]; 4]);
    }

    #[test]
    fn supplied_normals_are_normalized_without_mutating_imported_data() {
        let source_normals = vec![[0.0, 0.0, 4.0], [0.0, 0.0, 0.0]];
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            normals: Some(source_normals.clone()),
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: Vec::new(),
        };

        assert_eq!(
            primitive.resolved_normals(),
            vec![[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(primitive.normals, Some(source_normals));
    }

    #[test]
    fn imports_and_normalizes_up_to_eight_joint_influences() {
        let (indices, weights) = super::import_joint_influences(
            Some(vec![[3, 2, 1, 0]]),
            Some(vec![[0.25, 0.25, 0.5, 0.0]]),
            Some(vec![[7, 6, 5, 4]]),
            Some(vec![[0.25, 0.0, 0.0, 0.0]]),
            1,
            0,
            0,
        )
        .expect("valid joint influences should import");

        assert_eq!(
            indices.expect("joint indices should exist"),
            [[3, 2, 1, 0, 7, 6, 5, 4]]
        );
        let weights = weights.expect("joint weights should exist");
        assert_eq!(weights.len(), 1);
        assert_eq!(weights[0], [0.2, 0.2, 0.4, 0.0, 0.2, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn preserves_zero_total_joint_weights() {
        let (_, weights) = super::import_joint_influences(
            Some(vec![[0; 4]]),
            Some(vec![[0.0; 4]]),
            None,
            None,
            1,
            0,
            0,
        )
        .expect("zero total weights are a supported deterministic case");

        assert_eq!(weights.expect("joint weights should exist"), [[0.0; 8]]);
    }

    #[test]
    fn rejects_incomplete_joint_influence_pairs() {
        assert!(matches!(
            super::import_joint_influences(Some(vec![[0; 4]]), None, None, None, 1, 0, 0,),
            Err(ImportError::IncompleteJointInfluenceSet { set: 0, .. })
        ));
        assert!(matches!(
            super::import_joint_influences(
                None,
                None,
                Some(vec![[0; 4]]),
                Some(vec![[1.0; 4]]),
                1,
                0,
                0,
            ),
            Err(ImportError::IncompleteJointInfluenceSet { set: 1, .. })
        ));
    }

    #[test]
    fn rejects_invalid_joint_weights() {
        for invalid in [-0.1, f32::NAN, f32::INFINITY] {
            assert!(matches!(
                super::import_joint_influences(
                    Some(vec![[0; 4]]),
                    Some(vec![[invalid, 0.0, 0.0, 0.0]]),
                    None,
                    None,
                    1,
                    0,
                    0,
                ),
                Err(ImportError::InvalidJointWeight {
                    element_index: 0,
                    component_index: 0,
                    ..
                })
            ));
        }
    }

    #[test]
    fn rejects_joint_influence_attribute_count_mismatches() {
        assert!(matches!(
            super::import_joint_influences(
                Some(vec![[0; 4], [0; 4]]),
                Some(vec![[1.0; 4]]),
                None,
                None,
                2,
                0,
                0,
            ),
            Err(ImportError::AttributeCountMismatch {
                attribute: "WEIGHTS_0",
                expected: 2,
                actual: 1,
                ..
            })
        ));
    }

    #[test]
    fn imports_mesh_and_external_image_relative_to_source_file() {
        let directory = TestDirectory::new();
        fs::write(directory.path("triangle.bin"), POSITIONS)
            .expect("external mesh buffer should be written");
        fs::write(directory.path("pixel.png"), decode_base64(PIXEL_PNG))
            .expect("external image should be written");
        let document = r#"{
            "asset": { "version": "2.0" },
            "buffers": [{ "uri": "triangle.bin", "byteLength": 36 }],
            "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
            "accessors": [{
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]
            }],
            "meshes": [{ "name": "Triangle", "primitives": [{ "attributes": { "POSITION": 0 } }] }],
            "images": [{ "name": "Pixel", "uri": "pixel.png" }]
        }"#;
        fs::write(directory.path("scene.gltf"), document).expect("glTF document should be written");

        let imported = import_gltf(directory.path("scene.gltf"))
            .expect("valid glTF and relative resources should import");
        assert_eq!(imported.meshes.len(), 1);
        assert_eq!(imported.meshes[0].name.as_deref(), Some("Triangle"));
        assert_eq!(imported.meshes[0].primitives.len(), 1);
        let primitive = &imported.meshes[0].primitives[0];
        assert_eq!(primitive.index, 0);
        assert_eq!(primitive.positions.len(), 3);
        assert_eq!(primitive.indices, [0, 1, 2]);
        assert!(primitive.normals.is_none());
        assert!(primitive.tex_coords_0.is_none());
        assert!(primitive.joint_indices.is_none());
        assert!(primitive.joint_weights.is_none());
        assert_eq!(imported.images.len(), 1);
        assert_eq!(imported.images[0].name.as_deref(), Some("Pixel"));
        assert_eq!(
            (imported.images[0].width, imported.images[0].height),
            (1, 1)
        );
        assert_eq!(imported.images[0].pixels.len(), 4);
    }

    #[test]
    fn imports_node_hierarchy_and_local_transforms() {
        let directory = TestDirectory::new();
        let document = r#"{
            "asset": { "version": "2.0" },
            "nodes": [
                { "name": "Root", "translation": [1, 2, 3], "children": [1] },
                { "name": "Joint", "scale": [2, 3, 4] }
            ],
            "scenes": [{ "nodes": [0] }],
            "scene": 0
        }"#;
        fs::write(directory.path("nodes.gltf"), document)
            .expect("node hierarchy fixture should be written");

        let imported =
            import_gltf(directory.path("nodes.gltf")).expect("valid node hierarchy should import");
        assert_eq!(imported.nodes.len(), 2);
        assert_eq!(imported.nodes[0].index, 0);
        assert_eq!(imported.nodes[0].name.as_deref(), Some("Root"));
        assert_eq!(imported.nodes[0].parent_index, None);
        assert_eq!(imported.nodes[0].children, [1]);
        assert_eq!(imported.nodes[0].local_transform[3], [1.0, 2.0, 3.0, 1.0]);
        assert_eq!(imported.nodes[1].name.as_deref(), Some("Joint"));
        assert_eq!(imported.nodes[1].parent_index, Some(0));
        assert_eq!(imported.nodes[1].children.len(), 0);
        assert_eq!(imported.nodes[1].local_transform[0][0], 2.0);
        assert_eq!(imported.nodes[1].local_transform[1][1], 3.0);
        assert_eq!(imported.nodes[1].local_transform[2][2], 4.0);
    }

    #[test]
    fn imports_animation_channels_and_preserves_source_sampler_identity() {
        let directory = TestDirectory::new();
        let mut bytes = Vec::new();
        append_f32s(
            &mut bytes,
            &[
                0.0, 1.0, // key times
                1.0, 2.0, 3.0, 4.0, 5.0, 6.0, // translations
                0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, // rotations
            ],
        );
        fs::write(directory.path("animation.bin"), bytes)
            .expect("animation buffer should be written");
        let document = r#"{
            "asset": { "version": "2.0" },
            "buffers": [{ "uri": "animation.bin", "byteLength": 64 }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 8 },
                { "buffer": 0, "byteOffset": 8, "byteLength": 24 },
                { "buffer": 0, "byteOffset": 32, "byteLength": 32 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0], "max": [1] },
                { "bufferView": 1, "componentType": 5126, "count": 2, "type": "VEC3" },
                { "bufferView": 2, "componentType": 5126, "count": 2, "type": "VEC4" }
            ],
            "nodes": [{ "name": "Root" }, { "name": "Joint" }],
            "animations": [{
                "name": "Walk",
                "samplers": [
                    { "input": 0, "output": 1, "interpolation": "LINEAR" },
                    { "input": 0, "output": 2, "interpolation": "STEP" },
                    { "input": 0, "output": 1, "interpolation": "LINEAR" }
                ],
                "channels": [
                    { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                    { "sampler": 1, "target": { "node": 1, "path": "rotation" } },
                    { "sampler": 2, "target": { "node": 1, "path": "scale" } }
                ]
            }]
        }"#;
        fs::write(directory.path("animation.gltf"), document)
            .expect("animation document should be written");

        let imported = import_gltf(directory.path("animation.gltf"))
            .expect("valid translation and rotation channels should import");
        assert_eq!(imported.animations.len(), 1);
        let animation = &imported.animations[0];
        assert_eq!(animation.index, 0);
        assert_eq!(animation.name.as_deref(), Some("Walk"));
        assert_eq!(animation.channels.len(), 3);

        assert_translation_channel(&animation.channels[0]);
        assert_rotation_channel(&animation.channels[1]);
        assert_scale_channel(&animation.channels[2]);
    }

    fn assert_translation_channel(channel: &super::ImportedAnimationChannel) {
        assert_eq!(channel.index, 0);
        assert_eq!(channel.sampler_index, 0);
        assert_eq!(channel.target_node_index, 0);
        assert_eq!(channel.target_path, super::AnimationTargetPath::Translation);
        assert_eq!(channel.interpolation, super::AnimationInterpolation::Linear);
        assert_eq!(channel.key_times, [0.0, 1.0]);
        assert_eq!(
            channel.outputs,
            super::ImportedAnimationOutputs::Vector3(vec![
                super::ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [1.0, 2.0, 3.0],
                    out_tangent: None,
                },
                super::ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [4.0, 5.0, 6.0],
                    out_tangent: None,
                },
            ])
        );
    }

    fn assert_rotation_channel(channel: &super::ImportedAnimationChannel) {
        assert_eq!(channel.sampler_index, 1);
        assert_eq!(channel.target_node_index, 1);
        assert_eq!(channel.target_path, super::AnimationTargetPath::Rotation);
        assert_eq!(channel.interpolation, super::AnimationInterpolation::Step);
        assert_eq!(
            channel.outputs,
            super::ImportedAnimationOutputs::Rotation(vec![
                super::ImportedRotationKeyframe {
                    in_tangent: None,
                    value: [0.0, 0.0, 0.0, 1.0],
                    out_tangent: None,
                },
                super::ImportedRotationKeyframe {
                    in_tangent: None,
                    value: [0.0, 0.0, 1.0, 0.0],
                    out_tangent: None,
                },
            ])
        );
    }

    fn assert_scale_channel(channel: &super::ImportedAnimationChannel) {
        assert_eq!(channel.sampler_index, 2);
        assert_eq!(channel.target_node_index, 1);
        assert_eq!(channel.target_path, super::AnimationTargetPath::Scale);
        assert_eq!(
            channel.outputs,
            super::ImportedAnimationOutputs::Vector3(vec![
                super::ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [1.0, 2.0, 3.0],
                    out_tangent: None,
                },
                super::ImportedVector3Keyframe {
                    in_tangent: None,
                    value: [4.0, 5.0, 6.0],
                    out_tangent: None,
                },
            ])
        );
    }

    #[test]
    fn imports_cubic_spline_animation_tangents_in_source_order() {
        let directory = TestDirectory::new();
        let mut bytes = Vec::new();
        append_f32s(
            &mut bytes,
            &[
                0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 4.0, 5.0,
                6.0, 0.0, 0.0, 0.5,
            ],
        );
        fs::write(directory.path("cubic.bin"), bytes)
            .expect("cubic animation buffer should be written");
        let document = r#"{
            "asset": { "version": "2.0" },
            "buffers": [{ "uri": "cubic.bin", "byteLength": 80 }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 8 },
                { "buffer": 0, "byteOffset": 8, "byteLength": 72 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0], "max": [1] },
                { "bufferView": 1, "componentType": 5126, "count": 6, "type": "VEC3" }
            ],
            "nodes": [{ "name": "Root" }],
            "animations": [{
                "samplers": [{ "input": 0, "output": 1, "interpolation": "CUBICSPLINE" }],
                "channels": [{ "sampler": 0, "target": { "node": 0, "path": "translation" } }]
            }]
        }"#;
        fs::write(directory.path("cubic.gltf"), document)
            .expect("cubic animation document should be written");

        let imported = import_gltf(directory.path("cubic.gltf"))
            .expect("valid cubic spline animation should import");
        let channel = &imported.animations[0].channels[0];
        assert_eq!(
            channel.interpolation,
            super::AnimationInterpolation::CubicSpline
        );
        let super::ImportedAnimationOutputs::Vector3(keys) = &channel.outputs else {
            panic!("translation channel should contain vector keyframes");
        };
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].in_tangent, Some([0.0, 0.0, 0.0]));
        assert_eq!(keys[0].value, [1.0, 2.0, 3.0]);
        assert_eq!(keys[0].out_tangent, Some([0.5, 0.0, 0.0]));
        assert_eq!(keys[1].in_tangent, Some([0.0, 0.5, 0.0]));
        assert_eq!(keys[1].value, [4.0, 5.0, 6.0]);
        assert_eq!(keys[1].out_tangent, Some([0.0, 0.0, 0.5]));
    }

    #[test]
    fn rejects_invalid_animation_key_times_and_output_counts() {
        assert!(matches!(
            super::validate_animation_times(
                &[0.0, 0.0],
                super::AnimationInterpolation::Linear,
                2,
                3
            ),
            Err(ImportError::InvalidAnimationData {
                animation_index: 2,
                channel_index: Some(3),
                ..
            })
        ));
        assert!(matches!(
            super::validate_animation_times(
                &[0.0, f32::NAN],
                super::AnimationInterpolation::Step,
                2,
                4
            ),
            Err(ImportError::InvalidAnimationData { .. })
        ));
        assert!(matches!(
            super::import_vector3_keyframes(
                vec![[0.0; 3]],
                super::AnimationInterpolation::Linear,
                2,
                2,
                5
            ),
            Err(ImportError::InvalidAnimationData { .. })
        ));
        assert!(matches!(
            super::import_vector3_keyframes(
                vec![[f32::INFINITY, 0.0, 0.0]],
                super::AnimationInterpolation::Linear,
                1,
                2,
                6
            ),
            Err(ImportError::InvalidAnimationData { .. })
        ));
    }

    #[test]
    fn imports_skin_joint_and_skeleton_node_references() {
        let directory = TestDirectory::new();
        let document = r#"{
            "asset": { "version": "2.0" },
            "nodes": [
                { "name": "SkeletonRoot", "children": [1, 2] },
                { "name": "Hip" },
                { "name": "Shoulder" }
            ],
            "skins": [{
                "name": "Humanoid",
                "joints": [1, 2],
                "skeleton": 0
            }],
            "scenes": [{ "nodes": [0] }],
            "scene": 0
        }"#;
        fs::write(directory.path("skin.gltf"), document).expect("skin fixture should be written");

        let imported =
            import_gltf(directory.path("skin.gltf")).expect("valid skin definition should import");
        assert_eq!(imported.skins.len(), 1);
        assert_eq!(imported.skins[0].index, 0);
        assert_eq!(imported.skins[0].name.as_deref(), Some("Humanoid"));
        assert_eq!(imported.skins[0].joints, [1, 2]);
        assert_eq!(imported.skins[0].skeleton_root, Some(0));
        assert_eq!(
            imported.skins[0].inverse_bind_matrices,
            [super::identity_matrix(), super::identity_matrix(),]
        );
    }

    #[test]
    fn rejects_skin_with_no_joints() {
        let nodes = vec![super::ImportedNode {
            index: 0,
            name: Some("Root".to_owned()),
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: None,
            skin_index: None,
        }];
        let skins = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: Vec::new(),
            skeleton_root: None,
            inverse_bind_matrices: Vec::new(),
        }];

        assert!(matches!(
            super::validate_skin_references(&nodes, &skins),
            Err(ImportError::EmptySkinJoints { skin_index: 0 })
        ));
    }

    #[test]
    fn rejects_duplicate_skin_joint_nodes() {
        let nodes = (0..2)
            .map(|index| super::ImportedNode {
                index,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: super::identity_matrix(),
                mesh_index: None,
                skin_index: None,
            })
            .collect::<Vec<_>>();
        let skins = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![1, 1],
            skeleton_root: Some(0),
            inverse_bind_matrices: vec![super::identity_matrix(); 2],
        }];

        assert!(matches!(
            super::validate_skin_references(&nodes, &skins),
            Err(ImportError::DuplicateSkinJoint {
                skin_index: 0,
                node_index: 1
            })
        ));
    }

    #[test]
    fn rejects_skin_references_to_missing_nodes() {
        let nodes = vec![super::ImportedNode {
            index: 0,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: None,
            skin_index: None,
        }];
        let joint_skin = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![2],
            skeleton_root: None,
            inverse_bind_matrices: vec![super::identity_matrix()],
        }];
        assert!(matches!(
            super::validate_skin_references(&nodes, &joint_skin),
            Err(ImportError::InvalidSkinJointNode {
                skin_index: 0,
                node_index: 2
            })
        ));

        let root_skin = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![0],
            skeleton_root: Some(3),
            inverse_bind_matrices: vec![super::identity_matrix()],
        }];
        assert!(matches!(
            super::validate_skin_references(&nodes, &root_skin),
            Err(ImportError::InvalidSkinSkeletonRootNode {
                skin_index: 0,
                node_index: 3
            })
        ));
    }

    #[test]
    fn rejects_nodes_that_reference_missing_skins() {
        let nodes = vec![super::ImportedNode {
            index: 0,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: None,
            skin_index: Some(1),
        }];

        assert!(matches!(
            super::validate_skin_references(&nodes, &[]),
            Err(ImportError::InvalidNodeSkinReference {
                node_index: 0,
                skin_index: 1
            })
        ));
    }

    #[test]
    fn accepts_consistent_skin_and_node_references() {
        let nodes = (0..3)
            .map(|index| super::ImportedNode {
                index,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: super::identity_matrix(),
                mesh_index: None,
                skin_index: (index == 0).then_some(0),
            })
            .collect::<Vec<_>>();
        let skins = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![1, 2],
            skeleton_root: Some(0),
            inverse_bind_matrices: vec![super::identity_matrix(); 2],
        }];

        assert!(super::validate_skin_references(&nodes, &skins).is_ok());
    }

    #[test]
    fn imports_inverse_bind_matrices_in_joint_order() {
        let directory = TestDirectory::new();
        let mut bytes = Vec::new();
        for value in [2.0_f32, 3.0] {
            let mut matrix = [0.0_f32; 16];
            matrix[0] = value;
            matrix[5] = 1.0;
            matrix[10] = 1.0;
            matrix[15] = 1.0;
            for component in matrix {
                bytes.extend_from_slice(&component.to_le_bytes());
            }
        }
        fs::write(directory.path("skin.bin"), bytes)
            .expect("inverse-bind matrix buffer should be written");
        let document = r#"{
            "asset": { "version": "2.0" },
            "buffers": [{ "uri": "skin.bin", "byteLength": 128 }],
            "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 128 }],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 2, "type": "MAT4" }],
            "nodes": [{ "name": "Root", "children": [1, 2] }, { "name": "Hip" }, { "name": "Shoulder" }],
            "skins": [{ "joints": [1, 2], "inverseBindMatrices": 0 }],
            "scenes": [{ "nodes": [0] }],
            "scene": 0
        }"#;
        fs::write(directory.path("skin.gltf"), document)
            .expect("inverse-bind matrix fixture should be written");

        let imported = import_gltf(directory.path("skin.gltf"))
            .expect("valid inverse-bind matrices should import");
        let matrices = &imported.skins[0].inverse_bind_matrices;
        assert_eq!(matrices.len(), 2);
        assert_eq!(matrices[0][0][0], 2.0);
        assert_eq!(matrices[1][0][0], 3.0);
        assert_eq!(matrices[0][1][1], 1.0);
        assert_eq!(matrices[1][3][3], 1.0);
    }

    #[test]
    fn imports_binary_gltf_container() {
        let directory = TestDirectory::new();
        let json = r#"{
            "asset": { "version": "2.0" },
            "buffers": [{ "byteLength": 36 }],
            "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
            "accessors": [{
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]
            }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }]
        }"#;
        let mut json_chunk = json.as_bytes().to_vec();
        while json_chunk.len() % 4 != 0 {
            json_chunk.push(b' ');
        }
        let mut binary_chunk = POSITIONS.to_vec();
        while binary_chunk.len() % 4 != 0 {
            binary_chunk.push(0);
        }
        let total_length = 12 + 8 + json_chunk.len() + 8 + binary_chunk.len();
        let mut glb = Vec::with_capacity(total_length);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(
            &u32::try_from(total_length)
                .expect("GLB fixture length should fit u32")
                .to_le_bytes(),
        );
        glb.extend_from_slice(
            &u32::try_from(json_chunk.len())
                .expect("JSON chunk length should fit u32")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
        glb.extend_from_slice(&json_chunk);
        glb.extend_from_slice(
            &u32::try_from(binary_chunk.len())
                .expect("BIN chunk length should fit u32")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
        glb.extend_from_slice(&binary_chunk);
        fs::write(directory.path("triangle.glb"), glb).expect("GLB fixture should be written");

        let imported =
            import_gltf(directory.path("triangle.glb")).expect("valid GLB should import");
        assert_eq!(imported.meshes.len(), 1);
        assert_eq!(imported.meshes[0].primitives[0].positions.len(), 3);
    }

    #[test]
    fn rejects_malformed_source_files() {
        let directory = TestDirectory::new();
        fs::write(directory.path("broken.gltf"), b"{ not json")
            .expect("invalid fixture should be written");
        assert!(matches!(
            import_gltf(directory.path("broken.gltf")),
            Err(ImportError::Gltf(_))
        ));
    }

    #[test]
    fn validates_joint_indices_against_the_skin_bound_to_each_node() {
        let primitive = super::ImportedPrimitive {
            index: 2,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0]],
            normals: None,
            tex_coords_0: None,
            joint_indices: Some(vec![[0, 1, 0, 0, 0, 0, 0, 0]]),
            joint_weights: Some(vec![[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]]),
            indices: Vec::new(),
        };
        let meshes = vec![super::ImportedMesh {
            index: 0,
            name: None,
            primitives: vec![primitive],
        }];
        let nodes = vec![super::ImportedNode {
            index: 0,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: Some(0),
            skin_index: Some(0),
        }];
        let skins = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![1, 2],
            skeleton_root: None,
            inverse_bind_matrices: vec![super::identity_matrix(); 2],
        }];

        assert!(super::validate_skin_bindings(&nodes, &skins, &meshes).is_ok());
    }

    #[test]
    fn rejects_joint_indices_outside_the_bound_skin_even_when_weight_is_zero() {
        let primitive = super::ImportedPrimitive {
            index: 3,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0]],
            normals: None,
            tex_coords_0: None,
            joint_indices: Some(vec![[0, 1, 2, 0, 0, 0, 0, 0]]),
            joint_weights: Some(vec![[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]]),
            indices: Vec::new(),
        };
        let meshes = vec![super::ImportedMesh {
            index: 0,
            name: None,
            primitives: vec![primitive],
        }];
        let nodes = vec![super::ImportedNode {
            index: 4,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: Some(0),
            skin_index: Some(0),
        }];
        let skins = vec![super::ImportedSkin {
            index: 0,
            name: None,
            joints: vec![1, 2],
            skeleton_root: None,
            inverse_bind_matrices: vec![super::identity_matrix(); 2],
        }];

        let error = super::validate_skin_bindings(&nodes, &skins, &meshes)
            .expect_err("joint index 2 must be outside a two-joint skin");
        assert!(matches!(
            error,
            ImportError::JointIndexOutOfBounds {
                node_index: 4,
                mesh_index: 0,
                skin_index: 0,
                primitive_index: 3,
                vertex_index: 0,
                influence_index: 2,
                joint_index: 2,
                joint_count: 2,
            }
        ));
        assert_eq!(
            error.to_string(),
            "node 4 mesh 0 skin 0 primitive 3 vertex 0 influence 2 references joint index 2, but the skin has 2 joints"
        );
    }

    #[test]
    fn validates_a_reused_mesh_separately_for_each_node_skin_binding() {
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0]],
            normals: None,
            tex_coords_0: None,
            joint_indices: Some(vec![[1, 0, 0, 0, 0, 0, 0, 0]]),
            joint_weights: Some(vec![[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]]),
            indices: Vec::new(),
        };
        let meshes = vec![super::ImportedMesh {
            index: 0,
            name: None,
            primitives: vec![primitive],
        }];
        let nodes = vec![
            super::ImportedNode {
                index: 0,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: super::identity_matrix(),
                mesh_index: Some(0),
                skin_index: Some(0),
            },
            super::ImportedNode {
                index: 1,
                name: None,
                parent_index: None,
                children: Vec::new(),
                local_transform: super::identity_matrix(),
                mesh_index: Some(0),
                skin_index: Some(1),
            },
        ];
        let skins = vec![
            super::ImportedSkin {
                index: 0,
                name: None,
                joints: vec![2, 3],
                skeleton_root: None,
                inverse_bind_matrices: vec![super::identity_matrix(); 2],
            },
            super::ImportedSkin {
                index: 1,
                name: None,
                joints: vec![2],
                skeleton_root: None,
                inverse_bind_matrices: vec![super::identity_matrix()],
            },
        ];

        let error = super::validate_skin_bindings(&nodes, &skins, &meshes)
            .expect_err("the second node binds the shared mesh to a smaller skin");
        assert!(matches!(
            error,
            ImportError::JointIndexOutOfBounds {
                node_index: 1,
                mesh_index: 0,
                skin_index: 1,
                joint_index: 1,
                joint_count: 1,
                ..
            }
        ));
    }

    #[test]
    fn skips_joint_validation_for_unskinned_nodes_and_primitives_without_influences() {
        let primitive = super::ImportedPrimitive {
            index: 0,
            material_index: None,
            positions: vec![[0.0, 0.0, 0.0]],
            normals: None,
            tex_coords_0: None,
            joint_indices: None,
            joint_weights: None,
            indices: Vec::new(),
        };
        let meshes = vec![super::ImportedMesh {
            index: 0,
            name: None,
            primitives: vec![primitive],
        }];
        let nodes = vec![super::ImportedNode {
            index: 0,
            name: None,
            parent_index: None,
            children: Vec::new(),
            local_transform: super::identity_matrix(),
            mesh_index: Some(0),
            skin_index: None,
        }];
        assert!(super::validate_skin_bindings(&nodes, &[], &meshes).is_ok());
    }

    fn decode_base64(encoded: &str) -> Vec<u8> {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut output = Vec::new();
        let mut accumulator = 0_u32;
        let mut bits = 0_u8;
        for byte in encoded.bytes().filter(|byte| *byte != b'=') {
            let value = u32::try_from(
                TABLE
                    .iter()
                    .position(|candidate| *candidate == byte)
                    .expect("fixture base64 should be valid"),
            )
            .expect("base64 digit should fit u32");
            accumulator = (accumulator << 6) | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                output.push(
                    u8::try_from((accumulator >> bits) & 0xff).expect("decoded byte should fit u8"),
                );
            }
        }
        output
    }
}
