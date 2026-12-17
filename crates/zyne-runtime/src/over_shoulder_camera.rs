//! Renderer-neutral fixed over-the-shoulder gameplay camera.
use std::fmt;

use crate::camera_mode::{
    CameraModeConfig, CameraModeError, CameraModeParameters, CameraModeState, ThirdPersonCameraMode,
};
use crate::third_person_camera::ThirdPersonObstructionOptions;
use zyne_core::{InputState, MouseButton};
use zyne_math::{Camera3d, CameraError};
use zyne_physics::{SweptAabbQuery, sweep_aabb};
use zyne_scene::{Scene, SceneEntityId};

const FOV: f32 = 55.0_f32.to_radians();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Side of the character used for the camera composition.
pub enum CameraShoulder {
    /// Place the camera over the character's left shoulder.
    Left,
    /// Place the camera over the character's right shoulder.
    Right,
}
impl CameraShoulder {
    const fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Tunable geometry, look limits, smoothing, and projection settings.
pub struct OverShoulderCameraConfig {
    /// World-space offset from the character origin to the camera target.
    pub target_offset: [f32; 3],
    /// Horizontal shoulder displacement in world units.
    pub shoulder_offset: f32,
    /// Additional vertical shoulder framing offset.
    pub shoulder_height: f32,
    /// Initial camera boom distance.
    pub distance: f32,
    /// Minimum allowed camera boom distance.
    pub min_distance: f32,
    /// Maximum allowed camera boom distance.
    pub max_distance: f32,
    /// Maximum absolute camera yaw offset from the character heading, in radians.
    pub max_yaw_offset: f32,
    /// Initial camera pitch in radians.
    pub initial_pitch: f32,
    /// Minimum camera pitch in radians.
    pub min_pitch: f32,
    /// Maximum camera pitch in radians.
    pub max_pitch: f32,
    /// Mouse look sensitivity in radians per cursor unit.
    pub look_sensitivity: f32,
    /// Exponential zoom sensitivity per scroll unit.
    pub zoom_sensitivity: f32,
    /// Exponential follow convergence rate per second.
    pub follow_response: f32,
    /// Exponential convergence rate for left/right shoulder changes.
    pub shoulder_transition_response: f32,
    /// Vertical perspective field of view in radians.
    pub vertical_fov_radians: f32,
    /// Near clipping plane.
    pub near: f32,
    /// Far clipping plane.
    pub far: f32,
}
impl Default for OverShoulderCameraConfig {
    fn default() -> Self {
        Self {
            target_offset: [0.0, 1.35, 0.0],
            shoulder_offset: 0.68,
            shoulder_height: 0.08,
            distance: 3.2,
            min_distance: 1.2,
            max_distance: 5.0,
            max_yaw_offset: 0.95,
            initial_pitch: 0.12,
            min_pitch: -0.65,
            max_pitch: 0.75,
            look_sensitivity: 0.004,
            zoom_sensitivity: 0.08,
            follow_response: 14.0,
            shoulder_transition_response: 12.0,
            vertical_fov_radians: FOV,
            near: 0.1,
            far: 2000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Validation, camera-construction, and obstruction errors.
pub enum OverShoulderCameraError {
    NonFiniteConfig,
    InvalidDistanceRange,
    InvalidYawRange,
    InvalidPitchRange,
    InvalidSensitivity,
    InvalidResponse,
    InvalidDeltaSeconds,
    InvalidTarget,
    InvalidObstructionOptions,
    NoValidCameraPlacement,
    CameraMode(CameraModeError),
    Camera(CameraError),
    Sweep(zyne_physics::SweptAabbError),
}
impl fmt::Display for OverShoulderCameraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteConfig => f.write_str("over-shoulder camera settings must be finite"),
            Self::InvalidDistanceRange => f.write_str("over-shoulder distance range is invalid"),
            Self::InvalidYawRange => f.write_str("over-shoulder yaw limit must be inside (0, pi)"),
            Self::InvalidPitchRange => f.write_str("over-shoulder pitch limits are invalid"),
            Self::InvalidSensitivity => f.write_str("camera sensitivities must not be negative"),
            Self::InvalidResponse => f.write_str("camera response values must not be negative"),
            Self::InvalidDeltaSeconds => {
                f.write_str("camera delta time must be finite and non-negative")
            }
            Self::InvalidTarget => {
                f.write_str("camera target, heading, or aspect ratio is invalid")
            }
            Self::InvalidObstructionOptions => {
                f.write_str("camera obstruction settings are invalid")
            }
            Self::NoValidCameraPlacement => {
                f.write_str("obstruction leaves no valid camera distance")
            }
            Self::CameraMode(e) => write!(f, "camera mode transition failed: {e}"),
            Self::Camera(e) => write!(f, "camera construction failed: {e}"),
            Self::Sweep(e) => write!(f, "camera sweep failed: {e}"),
        }
    }
}
impl std::error::Error for OverShoulderCameraError {}
impl From<CameraModeError> for OverShoulderCameraError {
    fn from(e: CameraModeError) -> Self {
        Self::CameraMode(e)
    }
}
impl From<CameraError> for OverShoulderCameraError {
    fn from(e: CameraError) -> Self {
        Self::Camera(e)
    }
}
impl From<zyne_physics::SweptAabbError> for OverShoulderCameraError {
    fn from(e: zyne_physics::SweptAabbError) -> Self {
        Self::Sweep(e)
    }
}

/// Persistent shoulder camera. Mouse look is bounded relative to the character heading.
/// It does not rotate the character; gameplay owns facing and movement policy.
#[derive(Debug, Clone)]
pub struct OverShoulderCameraController {
    config: OverShoulderCameraConfig,
    aspect_ratio: f32,
    target: [f32; 3],
    yaw_offset: f32,
    resolved_yaw_offset: f32,
    pitch: f32,
    distance: f32,
    shoulder: CameraShoulder,
    shoulder_sign: f32,
    cursor: Option<(f64, f64)>,
    mode: CameraModeState,
    obstruction: ThirdPersonObstructionOptions,
    resolved_distance: f32,
}
impl OverShoulderCameraController {
    /// Creates a right-shoulder camera using default settings.
    ///
    /// # Errors
    /// Returns an error when the target, aspect ratio, or default camera is invalid.
    pub fn new(target: [f32; 3], aspect_ratio: f32) -> Result<Self, OverShoulderCameraError> {
        Self::with_config(target, aspect_ratio, OverShoulderCameraConfig::default())
    }
    /// Creates a camera with explicit validated settings.
    ///
    /// # Errors
    /// Returns an error when configuration, target, aspect ratio, or camera construction is invalid.
    pub fn with_config(
        target: [f32; 3],
        aspect_ratio: f32,
        config: OverShoulderCameraConfig,
    ) -> Result<Self, OverShoulderCameraError> {
        validate_config(config)?;
        validate_frame(target, 0.0, aspect_ratio, 0.0)?;
        let mut mode_config = CameraModeConfig::default();
        mode_config.follow.vertical_fov_radians = config.vertical_fov_radians;
        let mode = CameraModeState::with_config(mode_config)?;
        let this = Self {
            config,
            aspect_ratio,
            target,
            yaw_offset: 0.0,
            resolved_yaw_offset: 0.0,
            pitch: config.initial_pitch,
            distance: config.distance,
            shoulder: CameraShoulder::Right,
            shoulder_sign: 1.0,
            cursor: None,
            mode,
            obstruction: ThirdPersonObstructionOptions::default(),
            resolved_distance: config.distance,
        };
        this.build_camera(target, 0.0, config.distance, mode.parameters())?;
        Ok(this)
    }

    /// Applies bounded mouse look, zoom, follow smoothing and shoulder blending.
    /// Applies bounded mouse look, zoom, follow smoothing, and shoulder blending.
    ///
    /// # Errors
    /// Returns an error for invalid frame input, a failed mode transition, or camera construction.
    #[allow(clippy::cast_possible_truncation)]
    pub fn update(
        &mut self,
        input: &InputState,
        target: [f32; 3],
        character_yaw: f32,
        delta: f32,
    ) -> Result<Camera3d, OverShoulderCameraError> {
        validate_frame(target, character_yaw, self.aspect_ratio, delta)?;
        let (mut yaw, mut pitch, mut distance) = (self.yaw_offset, self.pitch, self.distance);
        let cursor = input.cursor_position();
        let mut next_cursor = None;
        if let Some((x, y)) = cursor.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            if input.is_mouse_pressed(MouseButton::Right)
                && !input.just_mouse_pressed(MouseButton::Right)
            {
                if let Some((lx, ly)) = self.cursor {
                    yaw = (yaw - (x - lx) as f32 * self.config.look_sensitivity)
                        .clamp(-self.config.max_yaw_offset, self.config.max_yaw_offset);
                    pitch = (pitch + (y - ly) as f32 * self.config.look_sensitivity)
                        .clamp(self.config.min_pitch, self.config.max_pitch);
                }
            }
            next_cursor = Some((x, y));
        }
        let (_, scroll) = input.scroll_delta();
        if scroll.is_finite() && scroll != 0.0 {
            distance = (distance * (-(scroll as f32) * self.config.zoom_sensitivity).exp())
                .clamp(self.config.min_distance, self.config.max_distance);
        }
        let a = alpha(self.config.follow_response, delta);
        let mut next_target = self.target;
        for i in 0..3 {
            next_target[i] += (target[i] - next_target[i]) * a;
        }
        let mut next_mode = self.mode;
        let parameters = next_mode.update(delta)?;
        let shoulder_a = alpha(self.config.shoulder_transition_response, delta);
        let next_shoulder_sign =
            self.shoulder_sign + (self.shoulder.sign() - self.shoulder_sign) * shoulder_a;
        let requested = (distance * parameters.distance_multiplier)
            .clamp(self.config.min_distance, self.config.max_distance);
        let camera = self.build_camera_at(
            next_target,
            character_yaw,
            yaw,
            requested,
            next_shoulder_sign,
            parameters,
        )?;
        self.target = next_target;
        self.yaw_offset = yaw;
        self.pitch = pitch;
        self.distance = distance;
        self.cursor = next_cursor;
        self.mode = next_mode;
        self.shoulder_sign = next_shoulder_sign;
        self.resolved_distance = requested;
        self.resolved_yaw_offset = yaw;
        Ok(camera)
    }

    /// As `update()`, with a swept camera boom that excludes the followed entity.
    /// Pull-in is immediate; recovery is exponentially smoothed.
    /// Updates the camera and resolves its boom against scene geometry.
    ///
    /// # Errors
    /// Returns an error for invalid input/options, sweep failure, or no safe camera placement.
    pub fn update_with_obstruction(
        &mut self,
        input: &InputState,
        target: [f32; 3],
        character_yaw: f32,
        delta: f32,
        scene: &Scene,
        entity: SceneEntityId,
    ) -> Result<Camera3d, OverShoulderCameraError> {
        let previous_distance = self.resolved_distance;
        let previous_yaw_offset = self.resolved_yaw_offset;
        let _ = self.update(input, target, character_yaw, delta)?;
        self.resolved_distance = previous_distance;
        self.resolved_yaw_offset = previous_yaw_offset;
        validate_obstruction(self.obstruction)?;

        let params = self.mode.parameters();
        let requested_distance = (self.distance * params.distance_multiplier)
            .clamp(self.config.min_distance, self.config.max_distance);
        let shoulder_right = character_right(character_yaw);
        let look = [
            self.target[0]
                + self.config.target_offset[0]
                + shoulder_right[0] * self.shoulder_sign * self.config.shoulder_offset,
            self.target[1]
                + self.config.target_offset[1]
                + self.config.shoulder_height
                + params.shoulder_offset[1],
            self.target[2]
                + self.config.target_offset[2]
                + shoulder_right[2] * self.shoulder_sign * self.config.shoulder_offset,
        ];

        let best = find_safe_orbit(
            scene,
            look,
            character_yaw,
            self.yaw_offset,
            self.pitch,
            requested_distance,
            self.config,
            self.obstruction,
            entity,
        )?;
        let Some((mut safe_distance, selected_offset)) = best else {
            // Keep the last committed safe camera placement until a valid
            // location becomes available; do not invent a position inside geometry.
            return Err(OverShoulderCameraError::NoValidCameraPlacement);
        };

        // Move the orbit only when the intermediate path is also clear.
        let yaw_delta = shortest_angle_delta(self.resolved_yaw_offset, selected_offset);
        if yaw_delta.abs() > 1.0e-4 {
            let intermediate_offset = self.resolved_yaw_offset
                + yaw_delta * alpha(self.obstruction.recovery_response, delta);
            let intermediate_safe = swept_safe_distance(
                scene,
                look,
                camera_yaw(character_yaw, intermediate_offset),
                self.pitch,
                requested_distance,
                self.obstruction,
                entity,
            )?;
            if intermediate_safe >= self.config.min_distance {
                self.resolved_yaw_offset = intermediate_offset;
                safe_distance = intermediate_safe;
            } else {
                safe_distance = swept_safe_distance(
                    scene,
                    look,
                    camera_yaw(character_yaw, self.resolved_yaw_offset),
                    self.pitch,
                    requested_distance,
                    self.obstruction,
                    entity,
                )?;
                if safe_distance < self.config.min_distance {
                    return Err(OverShoulderCameraError::NoValidCameraPlacement);
                }
            }
        } else {
            self.resolved_yaw_offset = selected_offset;
        }

        // Retract immediately when required to avoid clipping. Recover outward
        // gradually after clearance returns, so the camera never snaps back.
        if safe_distance < self.resolved_distance {
            self.resolved_distance = safe_distance;
        } else {
            self.resolved_distance += (safe_distance - self.resolved_distance)
                * alpha(self.obstruction.recovery_response, delta);
        }

        self.build_camera_at(
            self.target,
            character_yaw,
            self.resolved_yaw_offset,
            self.resolved_distance,
            self.shoulder_sign,
            params,
        )
    }

    /// Builds the current camera using the viewport's latest aspect ratio.
    ///
    /// This is useful for render callbacks that receive resize information
    /// through a shared controller reference.
    ///
    /// # Errors
    /// Returns an error when the aspect ratio, target, or resulting camera is invalid.
    pub fn camera_with_aspect_ratio(
        &self,
        character_yaw: f32,
        aspect_ratio: f32,
    ) -> Result<Camera3d, OverShoulderCameraError> {
        validate_frame(self.target, character_yaw, aspect_ratio, 0.0)?;
        let mode = self.mode.parameters();
        let yaw = camera_yaw(character_yaw, self.resolved_yaw_offset);
        let shoulder_right = character_right(character_yaw);
        let look = [
            self.target[0]
                + self.config.target_offset[0]
                + shoulder_right[0] * self.shoulder_sign * self.config.shoulder_offset,
            self.target[1]
                + self.config.target_offset[1]
                + self.config.shoulder_height
                + mode.shoulder_offset[1],
            self.target[2]
                + self.config.target_offset[2]
                + shoulder_right[2] * self.shoulder_sign * self.config.shoulder_offset,
        ];
        let distance = self.resolved_distance;
        let horizontal = distance * self.pitch.cos();
        let position = [
            look[0] + horizontal * yaw.sin(),
            look[1] + distance * self.pitch.sin(),
            look[2] + horizontal * yaw.cos(),
        ];
        Ok(Camera3d::new(
            position,
            look,
            [0.0, 1.0, 0.0],
            mode.vertical_fov_radians,
            aspect_ratio,
            self.config.near,
            self.config.far,
        )?)
    }

    /// Requests Follow or Aim framing within this over-the-shoulder perspective.
    ///
    /// # Errors
    /// Returns a mode validation error without changing the transition state.
    pub fn request_mode(
        &mut self,
        mode: ThirdPersonCameraMode,
        mut config: CameraModeConfig,
    ) -> Result<(), CameraModeError> {
        config = config.validate()?;
        config.follow.vertical_fov_radians = self.config.vertical_fov_radians;
        self.mode.request_mode(mode, config)
    }
    /// Applies a finite yaw adjustment while keeping the camera offset within its configured bounds.
    pub fn offset_yaw(&mut self, delta: f32) {
        if delta.is_finite() {
            self.yaw_offset = (self.yaw_offset + delta)
                .clamp(-self.config.max_yaw_offset, self.config.max_yaw_offset);
        }
    }

    pub fn set_shoulder(&mut self, shoulder: CameraShoulder) {
        self.shoulder = shoulder;
    }
    /// Replaces camera obstruction settings after validation.
    ///
    /// # Errors
    /// Returns an error when extents, safety margin, or recovery response are invalid.
    pub fn set_obstruction_options(
        &mut self,
        options: ThirdPersonObstructionOptions,
    ) -> Result<(), OverShoulderCameraError> {
        validate_obstruction(options)?;
        self.obstruction = options;
        Ok(())
    }
    /// Updates the viewport aspect ratio.
    ///
    /// # Errors
    /// Returns an error for a non-finite or non-positive aspect ratio.
    pub fn set_aspect_ratio(&mut self, ratio: f32) -> Result<(), OverShoulderCameraError> {
        validate_frame(self.target, 0.0, ratio, 0.0)?;
        self.aspect_ratio = ratio;
        Ok(())
    }
    #[must_use]
    pub const fn shoulder(&self) -> CameraShoulder {
        self.shoulder
    }
    #[must_use]
    pub const fn yaw_offset(&self) -> f32 {
        self.yaw_offset
    }
    #[must_use]
    pub const fn pitch(&self) -> f32 {
        self.pitch
    }
    #[must_use]
    pub const fn distance(&self) -> f32 {
        self.distance
    }
    #[must_use]
    pub const fn resolved_distance(&self) -> f32 {
        self.resolved_distance
    }
    #[must_use]
    pub const fn mode_state(&self) -> &CameraModeState {
        &self.mode
    }
    #[must_use]
    pub const fn target(&self) -> [f32; 3] {
        self.target
    }

    fn build_camera(
        &self,
        target: [f32; 3],
        heading: f32,
        distance: f32,
        mode: CameraModeParameters,
    ) -> Result<Camera3d, OverShoulderCameraError> {
        self.build_camera_at(
            target,
            heading,
            self.yaw_offset,
            distance,
            self.shoulder_sign,
            mode,
        )
    }
    fn build_camera_at(
        &self,
        target: [f32; 3],
        heading: f32,
        yaw_offset: f32,
        distance: f32,
        side: f32,
        mode: CameraModeParameters,
    ) -> Result<Camera3d, OverShoulderCameraError> {
        let yaw = camera_yaw(heading, yaw_offset);
        let shoulder_right = character_right(heading);
        let look = [
            target[0]
                + self.config.target_offset[0]
                + shoulder_right[0] * side * self.config.shoulder_offset,
            target[1]
                + self.config.target_offset[1]
                + self.config.shoulder_height
                + mode.shoulder_offset[1],
            target[2]
                + self.config.target_offset[2]
                + shoulder_right[2] * side * self.config.shoulder_offset,
        ];
        let h = distance * self.pitch.cos();
        let position = [
            look[0] + h * yaw.sin(),
            look[1] + distance * self.pitch.sin(),
            look[2] + h * yaw.cos(),
        ];
        Ok(Camera3d::new(
            position,
            look,
            [0.0, 1.0, 0.0],
            mode.vertical_fov_radians,
            self.aspect_ratio,
            self.config.near,
            self.config.far,
        )?)
    }
}


/// Selects the requested orbit when clear, otherwise the nearby orbit with
/// the greatest safe boom length and the smallest angular deviation.
fn find_safe_orbit(
    scene: &Scene,
    look: [f32; 3],
    character_yaw: f32,
    requested_yaw_offset: f32,
    pitch: f32,
    requested_distance: f32,
    config: OverShoulderCameraConfig,
    obstruction: ThirdPersonObstructionOptions,
    followed_entity: SceneEntityId,
) -> Result<Option<(f32, f32)>, OverShoulderCameraError> {
    let candidate_offsets = [
        0.0_f32,
        0.35,
        -0.35,
        0.7,
        -0.7,
        1.05,
        -1.05,
        1.4,
        -1.4,
        1.55,
        -1.55,
        std::f32::consts::PI,
    ];
    let mut best: Option<(f32, f32)> = None;
    for offset in candidate_offsets {
        let candidate_offset = (requested_yaw_offset + offset)
            .clamp(-config.max_yaw_offset, config.max_yaw_offset);
        let safe_distance = swept_safe_distance(
            scene,
            look,
            camera_yaw(character_yaw, candidate_offset),
            pitch,
            requested_distance,
            obstruction,
            followed_entity,
        )?;
        if offset == 0.0 && safe_distance >= requested_distance - 1.0e-4 {
            return Ok(Some((requested_distance, requested_yaw_offset)));
        }
        if safe_distance < config.min_distance {
            continue;
        }
        let angular_cost = (candidate_offset - requested_yaw_offset).abs();
        let replace = match best {
            None => true,
            Some((best_distance, best_cost)) => {
                safe_distance > best_distance + 1.0e-4
                    || ((safe_distance - best_distance).abs() <= 1.0e-4
                        && angular_cost < best_cost)
            }
        };
        if replace {
            best = Some((safe_distance, candidate_offset));
        }
    }
    Ok(best)
}

/// Returns the collision-safe distance along a camera boom.
fn swept_safe_distance(
    scene: &Scene,
    look: [f32; 3],
    yaw: f32,
    pitch: f32,
    requested_distance: f32,
    options: ThirdPersonObstructionOptions,
    followed_entity: SceneEntityId,
) -> Result<f32, OverShoulderCameraError> {
    let horizontal = requested_distance * pitch.cos();
    let displacement = [
        horizontal * yaw.sin(),
        requested_distance * pitch.sin(),
        horizontal * yaw.cos(),
    ];
    let query = SweptAabbQuery::new(
        look,
        options.half_extents,
        displacement,
        options.collision_filter,
    )
    .ignoring(followed_entity);
    let hit = sweep_aabb(scene, query)?;
    Ok(hit.map_or(requested_distance, |hit| {
        requested_distance * hit.fraction() - options.safety_margin
    }))
}

fn shortest_angle_delta(current: f32, target: f32) -> f32 {
    (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI
}

fn validate_config(c: OverShoulderCameraConfig) -> Result<(), OverShoulderCameraError> {
    if !c
        .target_offset
        .iter()
        .chain(
            [
                c.shoulder_offset,
                c.shoulder_height,
                c.distance,
                c.min_distance,
                c.max_distance,
                c.max_yaw_offset,
                c.initial_pitch,
                c.min_pitch,
                c.max_pitch,
                c.look_sensitivity,
                c.zoom_sensitivity,
                c.follow_response,
                c.shoulder_transition_response,
                c.vertical_fov_radians,
                c.near,
                c.far,
            ]
            .iter(),
        )
        .all(|v| v.is_finite())
    {
        return Err(OverShoulderCameraError::NonFiniteConfig);
    }
    if c.min_distance <= 0.0
        || c.max_distance < c.min_distance
        || c.distance < c.min_distance
        || c.distance > c.max_distance
    {
        return Err(OverShoulderCameraError::InvalidDistanceRange);
    }
    if c.max_yaw_offset <= 0.0 || c.max_yaw_offset >= std::f32::consts::PI {
        return Err(OverShoulderCameraError::InvalidYawRange);
    }
    if c.min_pitch >= c.max_pitch
        || c.min_pitch <= -std::f32::consts::FRAC_PI_2
        || c.max_pitch >= std::f32::consts::FRAC_PI_2
        || c.initial_pitch < c.min_pitch
        || c.initial_pitch > c.max_pitch
    {
        return Err(OverShoulderCameraError::InvalidPitchRange);
    }
    if c.look_sensitivity < 0.0 || c.zoom_sensitivity < 0.0 {
        return Err(OverShoulderCameraError::InvalidSensitivity);
    }
    if c.follow_response < 0.0 || c.shoulder_transition_response < 0.0 {
        return Err(OverShoulderCameraError::InvalidResponse);
    }
    if c.near <= 0.0
        || c.far <= c.near
        || c.vertical_fov_radians <= 0.0
        || c.vertical_fov_radians >= std::f32::consts::PI
    {
        return Err(OverShoulderCameraError::NonFiniteConfig);
    }
    Ok(())
}
fn validate_obstruction(o: ThirdPersonObstructionOptions) -> Result<(), OverShoulderCameraError> {
    if !o.half_extents.iter().all(|v| v.is_finite() && *v >= 0.0)
        || !o.safety_margin.is_finite()
        || o.safety_margin < 0.0
        || !o.recovery_response.is_finite()
        || o.recovery_response < 0.0
    {
        return Err(OverShoulderCameraError::InvalidObstructionOptions);
    }
    Ok(())
}
fn validate_frame(
    t: [f32; 3],
    yaw: f32,
    ratio: f32,
    dt: f32,
) -> Result<(), OverShoulderCameraError> {
    if !t.iter().all(|v| v.is_finite()) || !yaw.is_finite() || !ratio.is_finite() || ratio <= 0.0 {
        return Err(OverShoulderCameraError::InvalidTarget);
    }
    if !dt.is_finite() || dt < 0.0 {
        return Err(OverShoulderCameraError::InvalidDeltaSeconds);
    }
    Ok(())
}
/// Converts character-facing yaw into the camera's rearward orbit heading.
fn camera_yaw(character_yaw: f32, yaw_offset: f32) -> f32 {
    character_yaw + yaw_offset + std::f32::consts::PI
}

/// Character-local right axis; unlike camera yaw, this does not orbit with mouse look.
fn character_right(character_yaw: f32) -> [f32; 3] {
    [character_yaw.cos(), 0.0, -character_yaw.sin()]
}

fn alpha(response: f32, dt: f32) -> f32 {
    (1.0 - (-response * dt).exp()).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::{CameraShoulder, OverShoulderCameraConfig, OverShoulderCameraController};
    use crate::camera_mode::ThirdPersonCameraMode;
    use zyne_core::InputState;
    use zyne_math::{Aabb3, Transform3d};
    use zyne_scene::{Collider3d, ColliderKind, Scene};
    #[test]
    fn default_is_right_shoulder() {
        let c = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        assert_eq!(c.shoulder(), CameraShoulder::Right);
    }
    #[test]
    fn camera_boom_stays_behind_character_for_cardinal_headings() {
        let c = OverShoulderCameraController::new([0.0; 3], 1.0).unwrap();

        for heading in [
            0.0,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
            -std::f32::consts::FRAC_PI_2,
        ] {
            let camera = c.camera_with_aspect_ratio(heading, 1.0).unwrap();
            let position = camera.position();
            let target = camera.target();
            let facing = [heading.sin(), 0.0, heading.cos()];
            let camera_offset = [
                position[0] - target[0],
                position[1] - target[1],
                position[2] - target[2],
            ];
            let rearward_distance = camera_offset[0] * facing[0] + camera_offset[2] * facing[2];

            assert!(
                rearward_distance < 0.0,
                "camera must remain behind character at heading {heading}; offset={camera_offset:?}"
            );
        }
    }

    #[test]
    fn yaw_limit_must_be_valid() {
        let c = OverShoulderCameraConfig {
            max_yaw_offset: std::f32::consts::PI,
            ..OverShoulderCameraConfig::default()
        };
        assert!(OverShoulderCameraController::with_config([0.0; 3], 1.0, c).is_err());
    }
    #[test]
    fn shoulder_switch_changes_camera_pose_smoothly() {
        let mut c = OverShoulderCameraController::new([0.0; 3], 1.0).unwrap();
        let initial = c.camera_with_aspect_ratio(0.0, 1.0).unwrap();
        c.set_shoulder(CameraShoulder::Left);

        let input = InputState::new();
        let first = c.update(&input, [0.0; 3], 0.0, 1.0 / 60.0).unwrap();
        assert!(
            first.position()[0] < initial.position()[0],
            "camera should begin moving toward the left shoulder"
        );
        assert!(
            first.position()[0] > -0.68,
            "shoulder transition should be smoothed rather than snapped"
        );

        let mut final_camera = first;
        for _ in 0..120 {
            final_camera = c.update(&input, [0.0; 3], 0.0, 1.0 / 60.0).unwrap();
        }
        assert!(
            final_camera.position()[0] < -0.6,
            "camera should settle over the left shoulder, got {:?}",
            final_camera.position()
        );
        assert_eq!(c.shoulder(), CameraShoulder::Left);
    }
    #[test]
    fn aim_is_a_mode_inside_this_perspective() {
        let mut c = OverShoulderCameraController::new([0.0; 3], 1.0).unwrap();
        c.request_mode(
            ThirdPersonCameraMode::Aim,
            crate::camera_mode::CameraModeConfig::default(),
        )
        .unwrap();
        assert_eq!(c.mode_state().target_mode(), ThirdPersonCameraMode::Aim);
    }
    #[test]
    fn offset_yaw_applies_adjustments_within_configured_limits() {
        let mut camera = OverShoulderCameraController::new([0.0; 3], 1.0).unwrap();
        camera.offset_yaw(0.25);
        assert!((camera.yaw_offset() - 0.25).abs() < 1.0e-6);

        camera.offset_yaw(100.0);
        assert!(
            (camera.yaw_offset() - OverShoulderCameraConfig::default().max_yaw_offset).abs()
                < 1.0e-6
        );

        let before = camera.yaw_offset();
        camera.offset_yaw(f32::NAN);
        assert_eq!(camera.yaw_offset(), before);
    }

    #[test]
    fn update_follows_target_and_keeps_bounded_yaw() {
        let mut c = OverShoulderCameraController::new([0.0; 3], 1.0).unwrap();
        assert!(
            c.update(&InputState::new(), [2.0, 0.0, 1.0], 1.2, 1.0 / 60.0)
                .is_ok()
        );
        assert!(c.yaw_offset().abs() <= OverShoulderCameraConfig::default().max_yaw_offset);
    }

    #[test]
    fn obstruction_retracts_camera_and_recovers_smoothly() {
        let mut camera = OverShoulderCameraController::new([0.0; 3], 16.0 / 9.0).unwrap();
        let mut scene = Scene::new("OTS camera recovery").unwrap();
        let followed = scene
            .spawn_entity("Character", Transform3d::identity())
            .unwrap();
        let wall = scene
            .spawn_entity(
                "Wall",
                Transform3d::new([0.0, 1.4, -1.8], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            wall,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -2.0, -0.1], [2.0, 2.0, 0.1]).unwrap(),
                ColliderKind::Solid,
            )),
        );

        let input = InputState::new();
        let camera_view = camera
            .update_with_obstruction(&input, [0.0; 3], 0.0, 1.0 / 60.0, &scene, followed)
            .unwrap();
        let obstructed_distance = camera.resolved_distance;
        assert!(obstructed_distance < camera.distance());
        assert!(camera_view.position()[2] > -camera.distance());

        scene.set_entity_collider(wall, None);
        camera
            .update_with_obstruction(&input, [0.0; 3], 0.0, 1.0 / 60.0, &scene, followed)
            .unwrap();
        let first_recovery_distance = camera.resolved_distance;
        assert!(first_recovery_distance > obstructed_distance);
        assert!(first_recovery_distance < camera.distance());

        for _ in 0..120 {
            camera
                .update_with_obstruction(&input, [0.0; 3], 0.0, 1.0 / 60.0, &scene, followed)
                .unwrap();
        }
        assert!((camera.resolved_distance - camera.distance()).abs() < 1.0e-3);
    }
}
