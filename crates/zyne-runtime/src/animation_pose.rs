//! Deterministic CPU-side evaluation of animation channels into local node poses.

use std::fmt;

use zyne_assets::{AnimationTargetPath, ImportedAnimationChannel};

use crate::{AnimationSamplingError, SampledAnimationValue, sample_animation_channel};
use zyne_math::Transform3d;

/// Errors returned when imported animation channels cannot form a local pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalPoseEvaluationError {
    /// A channel targets a source node outside the supplied base-pose array.
    TargetNodeOutOfRange {
        channel_index: usize,
        target_node_index: usize,
        node_count: usize,
    },
    /// More than one channel targets the same node property.
    DuplicateTarget {
        node_index: usize,
        target_path: AnimationTargetPath,
    },
    /// A channel could not be sampled.
    Sampling(AnimationSamplingError),
    /// Evaluated components could not form a valid transform.
    InvalidTransform,
}

impl fmt::Display for LocalPoseEvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetNodeOutOfRange {
                channel_index,
                target_node_index,
                node_count,
            } => write!(
                formatter,
                "animation channel {channel_index} targets node {target_node_index}, but the pose contains {node_count} nodes"
            ),
            Self::DuplicateTarget {
                node_index,
                target_path,
            } => write!(
                formatter,
                "multiple animation channels target node {node_index} {target_path:?}"
            ),
            Self::Sampling(error) => {
                write!(formatter, "animation channel sampling failed: {error}")
            }
            Self::InvalidTransform => {
                formatter.write_str("evaluated animation values do not form a valid transform")
            }
        }
    }
}

impl std::error::Error for LocalPoseEvaluationError {}

/// Evaluates sparse animation channels over a complete array of base local poses.
///
/// The base-pose slice must be in source-node order, so each channel's
/// `target_node_index` addresses the corresponding transform directly. Nodes
/// without channels retain their base pose, and properties without channels
/// retain their base translation, rotation, or scale. The input is never
/// mutated; an error returns no partially evaluated pose.
///
/// This function evaluates local transforms only. It does not propagate scene
/// hierarchy, blend clips, update a playback clock, or build skin joint palettes.
///
/// # Errors
///
/// Returns an error for out-of-range node targets, duplicate node-property
/// channels, malformed channel data, non-finite sample times, or invalid
/// evaluated transforms.
pub fn evaluate_local_pose(
    base_poses: &[Transform3d],
    channels: &[ImportedAnimationChannel],
    time_seconds: f32,
) -> Result<Vec<Transform3d>, LocalPoseEvaluationError> {
    let mut translations: Vec<_> = base_poses.iter().map(Transform3d::translation).collect();
    let mut rotations: Vec<_> = base_poses.iter().map(Transform3d::rotation).collect();
    let mut scales: Vec<_> = base_poses.iter().map(Transform3d::scale).collect();
    let mut targets = vec![0_u8; base_poses.len()];

    for channel in channels {
        let node_index = channel.target_node_index;
        let Some(targets_for_node) = targets.get_mut(node_index) else {
            return Err(LocalPoseEvaluationError::TargetNodeOutOfRange {
                channel_index: channel.index,
                target_node_index: node_index,
                node_count: base_poses.len(),
            });
        };

        let (target_bit, target_path) = match channel.target_path {
            AnimationTargetPath::Translation => (1, AnimationTargetPath::Translation),
            AnimationTargetPath::Rotation => (2, AnimationTargetPath::Rotation),
            AnimationTargetPath::Scale => (4, AnimationTargetPath::Scale),
        };
        if *targets_for_node & target_bit != 0 {
            return Err(LocalPoseEvaluationError::DuplicateTarget {
                node_index,
                target_path,
            });
        }
        *targets_for_node |= target_bit;

        match sample_animation_channel(channel, time_seconds)
            .map_err(LocalPoseEvaluationError::Sampling)?
        {
            SampledAnimationValue::Translation(value) => translations[node_index] = value,
            SampledAnimationValue::Rotation(value) => rotations[node_index] = value,
            SampledAnimationValue::Scale(value) => scales[node_index] = value,
        }
    }

    base_poses
        .iter()
        .enumerate()
        .map(|(index, _)| {
            Transform3d::new(translations[index], rotations[index], scales[index])
                .map_err(|_| LocalPoseEvaluationError::InvalidTransform)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
        ImportedAnimationOutputs, ImportedVector3Keyframe,
    };
    use zyne_math::Transform3d;

    use super::{LocalPoseEvaluationError, evaluate_local_pose};

    fn base_pose(translation: [f32; 3], scale: [f32; 3]) -> Transform3d {
        Transform3d::new(translation, [0.0, 0.0, 0.0, 1.0], scale)
            .expect("test transform should be valid")
    }

    fn translation_channel(
        index: usize,
        node_index: usize,
        values: Vec<[f32; 3]>,
    ) -> ImportedAnimationChannel {
        ImportedAnimationChannel {
            index,
            sampler_index: index,
            target_node_index: node_index,
            target_path: AnimationTargetPath::Translation,
            interpolation: AnimationInterpolation::Linear,
            key_times: (0..values.len())
                .map(|value| {
                    f32::from(u16::try_from(value).expect("test key count fits in u16"))
                })
                .collect(),
            outputs: ImportedAnimationOutputs::Vector3(
                values
                    .into_iter()
                    .map(|value| ImportedVector3Keyframe {
                        in_tangent: None,
                        value,
                        out_tangent: None,
                    })
                    .collect(),
            ),
        }
    }

    #[test]
    fn preserves_every_base_pose_when_no_channels_are_present() {
        let base = [base_pose([1.0, 2.0, 3.0], [2.0, 3.0, 4.0])];
        assert_eq!(evaluate_local_pose(&base, &[], 0.5), Ok(base.to_vec()));
    }

    #[test]
    fn evaluates_sparse_channels_and_preserves_untargeted_properties_and_nodes() {
        let base = [
            base_pose([1.0, 2.0, 3.0], [2.0, 2.0, 2.0]),
            base_pose([4.0, 5.0, 6.0], [1.0, 1.0, 1.0]),
        ];
        let channels = [translation_channel(
            0,
            0,
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]],
        )];

        let pose = evaluate_local_pose(&base, &channels, 0.5).expect("pose should evaluate");

        assert_eq!(pose[0].translation(), [5.0, 0.0, 0.0]);
        assert_eq!(pose[0].scale(), [2.0, 2.0, 2.0]);
        assert_eq!(pose[1], base[1]);
        assert_eq!(base[0].translation(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn accepts_distinct_property_channels_for_the_same_node() {
        let base = [base_pose([0.0; 3], [1.0; 3])];
        let mut scale = translation_channel(1, 0, vec![[2.0; 3]]);
        scale.target_path = AnimationTargetPath::Scale;

        let pose = evaluate_local_pose(
            &base,
            &[translation_channel(0, 0, vec![[3.0; 3]]), scale],
            0.0,
        )
        .expect("different properties should compose");

        assert_eq!(pose[0].translation(), [3.0; 3]);
        assert_eq!(pose[0].scale(), [2.0; 3]);
    }

    #[test]
    fn rejects_channels_that_target_nodes_outside_the_base_pose() {
        let error = evaluate_local_pose(
            &[Transform3d::identity()],
            &[translation_channel(7, 1, vec![[0.0; 3]])],
            0.0,
        )
        .expect_err("out-of-range target should fail");

        assert_eq!(
            error,
            LocalPoseEvaluationError::TargetNodeOutOfRange {
                channel_index: 7,
                target_node_index: 1,
                node_count: 1,
            }
        );
    }

    #[test]
    fn rejects_duplicate_channels_for_the_same_node_property() {
        let channels = [
            translation_channel(0, 0, vec![[0.0; 3]]),
            translation_channel(1, 0, vec![[1.0; 3]]),
        ];

        assert_eq!(
            evaluate_local_pose(&[Transform3d::identity()], &channels, 0.0),
            Err(LocalPoseEvaluationError::DuplicateTarget {
                node_index: 0,
                target_path: AnimationTargetPath::Translation,
            })
        );
    }

    #[test]
    fn propagates_invalid_sample_time_and_malformed_channel_errors() {
        let base = [Transform3d::identity()];
        let channel = translation_channel(0, 0, vec![[0.0; 3]]);

        assert!(matches!(
            evaluate_local_pose(&base, std::slice::from_ref(&channel), f32::NAN),
            Err(LocalPoseEvaluationError::Sampling(
                crate::AnimationSamplingError::NonFiniteSampleTime
            ))
        ));

        let mut malformed = channel;
        malformed.key_times.clear();
        assert_eq!(
            evaluate_local_pose(&base, &[malformed], 0.0),
            Err(LocalPoseEvaluationError::Sampling(
                crate::AnimationSamplingError::EmptyChannel
            ))
        );
    }
}
