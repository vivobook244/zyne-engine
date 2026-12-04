//! Deterministic CPU-side sampling for imported glTF animation channels.

use std::fmt;

use zyne_assets::{
    AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
    ImportedAnimationOutputs,
};

/// A sampled value for one animated node property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SampledAnimationValue {
    /// Sampled local translation.
    Translation([f32; 3]),
    /// Sampled local rotation in normalized x, y, z, w order.
    Rotation([f32; 4]),
    /// Sampled local scale.
    Scale([f32; 3]),
}

/// Errors returned when an animation channel cannot be sampled safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationSamplingError {
    /// The requested sample time is NaN or infinite.
    NonFiniteSampleTime,
    /// The channel contains no keyframes.
    EmptyChannel,
    /// Key-time and output keyframe counts differ.
    KeyframeCountMismatch,
    /// A key time is NaN or infinite.
    NonFiniteKeyTime,
    /// Key times are not strictly increasing.
    NonIncreasingKeyTimes,
    /// The channel output type does not match its target path.
    OutputTypeMismatch,
    /// A keyframe value or tangent contains NaN or infinity.
    NonFiniteOutput,
    /// A rotation keyframe is a zero-length quaternion.
    DegenerateRotation,
    /// A cubic-spline keyframe is missing an incoming or outgoing tangent.
    MissingCubicSplineTangent,
}

impl fmt::Display for AnimationSamplingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NonFiniteSampleTime => "animation sample time must be finite",
            Self::EmptyChannel => "animation channel contains no keyframes",
            Self::KeyframeCountMismatch => "animation key-time and output counts differ",
            Self::NonFiniteKeyTime => "animation key time must be finite",
            Self::NonIncreasingKeyTimes => "animation key times must be strictly increasing",
            Self::OutputTypeMismatch => "animation output type does not match its target path",
            Self::NonFiniteOutput => "animation output contains a non-finite value",
            Self::DegenerateRotation => "animation rotation quaternion has zero length",
            Self::MissingCubicSplineTangent => {
                "cubic-spline animation keyframe is missing a tangent"
            }
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for AnimationSamplingError {}

/// Samples one imported animation channel at a clip-local time in seconds.
///
/// Sampling clamps before the first key and after the last key. STEP holds the
/// preceding key, LINEAR interpolates vectors or uses shortest-path quaternion
/// slerp, and CUBICSPLINE evaluates the glTF Hermite curve. Cubic quaternion
/// results are normalized after component-wise Hermite evaluation.
///
/// # Errors
///
/// Returns an error for non-finite time or data, malformed key ordering/counts,
/// mismatched output types, degenerate rotations, or missing cubic tangents.
pub fn sample_animation_channel(
    channel: &ImportedAnimationChannel,
    time_seconds: f32,
) -> Result<SampledAnimationValue, AnimationSamplingError> {
    if !time_seconds.is_finite() {
        return Err(AnimationSamplingError::NonFiniteSampleTime);
    }
    validate_channel(channel)?;

    match (&channel.target_path, &channel.outputs) {
        (AnimationTargetPath::Translation, ImportedAnimationOutputs::Vector3(keys)) => {
            Ok(SampledAnimationValue::Translation(sample_vector3(
                channel, keys, time_seconds,
            )?))
        }
        (AnimationTargetPath::Scale, ImportedAnimationOutputs::Vector3(keys)) => {
            Ok(SampledAnimationValue::Scale(sample_vector3(
                channel, keys, time_seconds,
            )?))
        }
        (AnimationTargetPath::Rotation, ImportedAnimationOutputs::Rotation(keys)) => {
            Ok(SampledAnimationValue::Rotation(sample_rotation(
                channel, keys, time_seconds,
            )?))
        }
        _ => Err(AnimationSamplingError::OutputTypeMismatch),
    }
}

fn validate_channel(
    channel: &ImportedAnimationChannel,
) -> Result<(), AnimationSamplingError> {
    let output_count = match &channel.outputs {
        ImportedAnimationOutputs::Vector3(keys) => keys.len(),
        ImportedAnimationOutputs::Rotation(keys) => keys.len(),
    };
    if output_count == 0 || channel.key_times.is_empty() {
        return Err(AnimationSamplingError::EmptyChannel);
    }
    if output_count != channel.key_times.len() {
        return Err(AnimationSamplingError::KeyframeCountMismatch);
    }

    let mut previous = None;
    for &time in &channel.key_times {
        if !time.is_finite() {
            return Err(AnimationSamplingError::NonFiniteKeyTime);
        }
        if previous.is_some_and(|value| time <= value) {
            return Err(AnimationSamplingError::NonIncreasingKeyTimes);
        }
        previous = Some(time);
    }

    match &channel.outputs {
        ImportedAnimationOutputs::Vector3(keys) => {
            if keys.iter().any(|key| {
                !is_finite(&key.value)
                    || key.in_tangent.is_some_and(|value| !is_finite(&value))
                    || key.out_tangent.is_some_and(|value| !is_finite(&value))
            }) {
                return Err(AnimationSamplingError::NonFiniteOutput);
            }
            if channel.interpolation == AnimationInterpolation::CubicSpline
                && keys
                    .iter()
                    .any(|key| key.in_tangent.is_none() || key.out_tangent.is_none())
            {
                return Err(AnimationSamplingError::MissingCubicSplineTangent);
            }
        }
        ImportedAnimationOutputs::Rotation(keys) => {
            for key in keys {
                if !is_finite(&key.value)
                    || key.in_tangent.is_some_and(|value| !is_finite(&value))
                    || key.out_tangent.is_some_and(|value| !is_finite(&value))
                {
                    return Err(AnimationSamplingError::NonFiniteOutput);
                }
                normalize_quaternion(key.value)?;
            }
            if channel.interpolation == AnimationInterpolation::CubicSpline
                && keys
                    .iter()
                    .any(|key| key.in_tangent.is_none() || key.out_tangent.is_none())
            {
                return Err(AnimationSamplingError::MissingCubicSplineTangent);
            }
        }
    }

    Ok(())
}

fn is_finite<const N: usize>(value: &[f32; N]) -> bool {
    value.iter().all(|component| component.is_finite())
}

fn sample_segment(channel: &ImportedAnimationChannel, time: f32) -> (usize, usize, f32) {
    let times = &channel.key_times;
    if times.len() == 1 || time <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if time >= times[last] {
        return (last, last, 0.0);
    }

    let right = times.partition_point(|key_time| *key_time <= time);
    let left = right - 1;
    let duration = times[right] - times[left];
    (left, right, (time - times[left]) / duration)
}

fn sample_vector3(
    channel: &ImportedAnimationChannel,
    keys: &[zyne_assets::ImportedVector3Keyframe],
    time: f32,
) -> Result<[f32; 3], AnimationSamplingError> {
    let (left, right, amount) = sample_segment(channel, time);
    if left == right || channel.interpolation == AnimationInterpolation::Step {
        return Ok(keys[left].value);
    }

    match channel.interpolation {
        AnimationInterpolation::Linear => {
            Ok(lerp(keys[left].value, keys[right].value, amount))
        }
        AnimationInterpolation::Step => Ok(keys[left].value),
        AnimationInterpolation::CubicSpline => {
            let duration = channel.key_times[right] - channel.key_times[left];
            let outgoing = keys[left]
                .out_tangent
                .ok_or(AnimationSamplingError::MissingCubicSplineTangent)?;
            let incoming = keys[right]
                .in_tangent
                .ok_or(AnimationSamplingError::MissingCubicSplineTangent)?;
            Ok(hermite(
                keys[left].value,
                outgoing,
                keys[right].value,
                incoming,
                amount,
                duration,
            ))
        }
    }
}

fn sample_rotation(
    channel: &ImportedAnimationChannel,
    keys: &[zyne_assets::ImportedRotationKeyframe],
    time: f32,
) -> Result<[f32; 4], AnimationSamplingError> {
    let (left, right, amount) = sample_segment(channel, time);
    if left == right || channel.interpolation == AnimationInterpolation::Step {
        return normalize_quaternion(keys[left].value);
    }

    match channel.interpolation {
        AnimationInterpolation::Linear => {
            slerp(keys[left].value, keys[right].value, amount)
        }
        AnimationInterpolation::Step => normalize_quaternion(keys[left].value),
        AnimationInterpolation::CubicSpline => {
            let duration = channel.key_times[right] - channel.key_times[left];
            let outgoing = keys[left]
                .out_tangent
                .ok_or(AnimationSamplingError::MissingCubicSplineTangent)?;
            let incoming = keys[right]
                .in_tangent
                .ok_or(AnimationSamplingError::MissingCubicSplineTangent)?;
            normalize_quaternion(hermite(
                keys[left].value,
                outgoing,
                keys[right].value,
                incoming,
                amount,
                duration,
            ))
        }
    }
}

fn lerp<const N: usize>(start: [f32; N], end: [f32; N], amount: f32) -> [f32; N] {
    std::array::from_fn(|index| start[index] + (end[index] - start[index]) * amount)
}

fn hermite<const N: usize>(
    start: [f32; N],
    outgoing_tangent: [f32; N],
    end: [f32; N],
    incoming_tangent: [f32; N],
    amount: f32,
    duration: f32,
) -> [f32; N] {
    let t2 = amount * amount;
    let t3 = t2 * amount;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + amount;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;

    std::array::from_fn(|index| {
        h00 * start[index]
            + h10 * duration * outgoing_tangent[index]
            + h01 * end[index]
            + h11 * duration * incoming_tangent[index]
    })
}

fn normalize_quaternion(
    quaternion: [f32; 4],
) -> Result<[f32; 4], AnimationSamplingError> {
    let largest = quaternion
        .iter()
        .fold(0.0_f32, |current, component| current.max(component.abs()));
    if largest == 0.0 {
        return Err(AnimationSamplingError::DegenerateRotation);
    }

    let scaled = quaternion.map(|component| component / largest);
    let length = scaled.iter().map(|component| component * component).sum::<f32>().sqrt();
    if !length.is_finite() || length == 0.0 {
        return Err(AnimationSamplingError::DegenerateRotation);
    }
    Ok(scaled.map(|component| component / length))
}

fn slerp(
    start: [f32; 4],
    end: [f32; 4],
    amount: f32,
) -> Result<[f32; 4], AnimationSamplingError> {
    let start = normalize_quaternion(start)?;
    let mut end = normalize_quaternion(end)?;
    let mut dot = start
        .iter()
        .zip(end.iter())
        .map(|(a, b)| a * b)
        .sum::<f32>();

    if dot < 0.0 {
        end = end.map(|component| -component);
        dot = -dot;
    }

    if dot > 0.9995 {
        return normalize_quaternion(lerp(start, end, amount));
    }

    let angle = dot.clamp(-1.0, 1.0).acos();
    let sine = angle.sin();
    if sine.abs() <= f32::EPSILON {
        return normalize_quaternion(lerp(start, end, amount));
    }
    let start_weight = ((1.0 - amount) * angle).sin() / sine;
    let end_weight = (amount * angle).sin() / sine;
    normalize_quaternion(std::array::from_fn(|index| {
        start[index] * start_weight + end[index] * end_weight
    }))
}

#[cfg(test)]
mod tests {
    use zyne_assets::{
        AnimationInterpolation, AnimationTargetPath, ImportedAnimationChannel,
        ImportedAnimationOutputs, ImportedRotationKeyframe, ImportedVector3Keyframe,
    };

    use super::{
        AnimationSamplingError, SampledAnimationValue, sample_animation_channel,
    };

    fn vector_channel(
        interpolation: AnimationInterpolation,
        keys: Vec<ImportedVector3Keyframe>,
        times: Vec<f32>,
        target_path: AnimationTargetPath,
    ) -> ImportedAnimationChannel {
        ImportedAnimationChannel {
            index: 0,
            sampler_index: 0,
            target_node_index: 3,
            target_path,
            interpolation,
            key_times: times,
            outputs: ImportedAnimationOutputs::Vector3(keys),
        }
    }

    fn vector_key(value: [f32; 3]) -> ImportedVector3Keyframe {
        ImportedVector3Keyframe {
            in_tangent: None,
            value,
            out_tangent: None,
        }
    }

    fn rotation_channel(
        interpolation: AnimationInterpolation,
        keys: Vec<ImportedRotationKeyframe>,
        times: Vec<f32>,
    ) -> ImportedAnimationChannel {
        ImportedAnimationChannel {
            index: 0,
            sampler_index: 0,
            target_node_index: 3,
            target_path: AnimationTargetPath::Rotation,
            interpolation,
            key_times: times,
            outputs: ImportedAnimationOutputs::Rotation(keys),
        }
    }

    fn rotation_key(value: [f32; 4]) -> ImportedRotationKeyframe {
        ImportedRotationKeyframe {
            in_tangent: None,
            value,
            out_tangent: None,
        }
    }

    #[test]
    fn linear_translation_interpolates_and_clamps_to_endpoints() {
        let channel = vector_channel(
            AnimationInterpolation::Linear,
            vec![vector_key([0.0, 2.0, 4.0]), vector_key([10.0, 4.0, 0.0])],
            vec![1.0, 3.0],
            AnimationTargetPath::Translation,
        );

        assert_eq!(
            sample_animation_channel(&channel, 2.0),
            Ok(SampledAnimationValue::Translation([5.0, 3.0, 2.0]))
        );
        assert_eq!(
            sample_animation_channel(&channel, -1.0),
            Ok(SampledAnimationValue::Translation([0.0, 2.0, 4.0]))
        );
        assert_eq!(
            sample_animation_channel(&channel, 8.0),
            Ok(SampledAnimationValue::Translation([10.0, 4.0, 0.0]))
        );
    }

    #[test]
    fn step_scale_holds_previous_key_until_next_key_time() {
        let channel = vector_channel(
            AnimationInterpolation::Step,
            vec![vector_key([1.0; 3]), vector_key([2.0; 3])],
            vec![0.0, 1.0],
            AnimationTargetPath::Scale,
        );

        assert_eq!(
            sample_animation_channel(&channel, 0.999),
            Ok(SampledAnimationValue::Scale([1.0; 3]))
        );
        assert_eq!(
            sample_animation_channel(&channel, 1.0),
            Ok(SampledAnimationValue::Scale([2.0; 3]))
        );
    }

    #[test]
    fn cubic_spline_translation_scales_tangents_by_segment_duration() {
        let channel = vector_channel(
            AnimationInterpolation::CubicSpline,
            vec![
                ImportedVector3Keyframe {
                    in_tangent: Some([0.0; 3]),
                    value: [0.0; 3],
                    out_tangent: Some([2.0, 0.0, 0.0]),
                },
                ImportedVector3Keyframe {
                    in_tangent: Some([0.0; 3]),
                    value: [4.0, 0.0, 0.0],
                    out_tangent: Some([0.0; 3]),
                },
            ],
            vec![0.0, 2.0],
            AnimationTargetPath::Translation,
        );

        assert_eq!(
            sample_animation_channel(&channel, 1.0),
            Ok(SampledAnimationValue::Translation([2.5, 0.0, 0.0]))
        );
    }

    #[test]
    fn linear_rotation_uses_shortest_path_and_returns_unit_quaternion() {
        let channel = rotation_channel(
            AnimationInterpolation::Linear,
            vec![
                rotation_key([0.0, 0.0, 0.0, 1.0]),
                rotation_key([0.0, 0.0, 0.0, -1.0]),
            ],
            vec![0.0, 1.0],
        );

        let SampledAnimationValue::Rotation(rotation) =
            sample_animation_channel(&channel, 0.5).unwrap()
        else {
            panic!("rotation channel should return a rotation");
        };
        assert!((rotation[3] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn cubic_spline_rotation_is_normalized() {
        let channel = rotation_channel(
            AnimationInterpolation::CubicSpline,
            vec![
                ImportedRotationKeyframe {
                    in_tangent: Some([0.0; 4]),
                    value: [0.0, 0.0, 0.0, 1.0],
                    out_tangent: Some([0.0, 0.0, 0.0, 0.5]),
                },
                ImportedRotationKeyframe {
                    in_tangent: Some([0.0; 4]),
                    value: [0.0, 0.0, 0.0, 1.0],
                    out_tangent: Some([0.0; 4]),
                },
            ],
            vec![0.0, 1.0],
        );

        let SampledAnimationValue::Rotation(rotation) =
            sample_animation_channel(&channel, 0.5).unwrap()
        else {
            panic!("rotation channel should return a rotation");
        };
        let length = rotation.iter().map(|value| value * value).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn rejects_non_finite_sample_time_and_invalid_key_times() {
        let channel = vector_channel(
            AnimationInterpolation::Linear,
            vec![vector_key([0.0; 3]), vector_key([1.0; 3])],
            vec![0.0, 1.0],
            AnimationTargetPath::Translation,
        );
        assert_eq!(
            sample_animation_channel(&channel, f32::NAN),
            Err(AnimationSamplingError::NonFiniteSampleTime)
        );

        let mut invalid = channel;
        invalid.key_times[1] = 0.0;
        assert_eq!(
            sample_animation_channel(&invalid, 0.5),
            Err(AnimationSamplingError::NonIncreasingKeyTimes)
        );
    }

    #[test]
    fn rejects_mismatched_outputs_and_degenerate_quaternions() {
        let mut mismatch = vector_channel(
            AnimationInterpolation::Linear,
            vec![vector_key([0.0; 3])],
            vec![0.0, 1.0],
            AnimationTargetPath::Translation,
        );
        assert_eq!(
            sample_animation_channel(&mismatch, 0.5),
            Err(AnimationSamplingError::KeyframeCountMismatch)
        );

        mismatch = rotation_channel(
            AnimationInterpolation::Linear,
            vec![rotation_key([0.0; 4])],
            vec![0.0],
        );
        assert_eq!(
            sample_animation_channel(&mismatch, 0.0),
            Err(AnimationSamplingError::DegenerateRotation)
        );
    }

    #[test]
    fn rejects_cubic_spline_keys_without_tangents() {
        let channel = vector_channel(
            AnimationInterpolation::CubicSpline,
            vec![vector_key([0.0; 3]), vector_key([1.0; 3])],
            vec![0.0, 1.0],
            AnimationTargetPath::Translation,
        );
        assert_eq!(
            sample_animation_channel(&channel, 0.5),
            Err(AnimationSamplingError::MissingCubicSplineTangent)
        );
    }

    #[test]
    fn rejects_output_path_type_mismatch() {
        let channel = rotation_channel(
            AnimationInterpolation::Linear,
            vec![rotation_key([0.0, 0.0, 0.0, 1.0])],
            vec![0.0],
        );
        let mut mismatch = channel;
        mismatch.target_path = AnimationTargetPath::Translation;
        assert_eq!(
            sample_animation_channel(&mismatch, 0.0),
            Err(AnimationSamplingError::OutputTypeMismatch)
        );
    }
}
