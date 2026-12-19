//! Renderer-neutral third-person follow camera control.

use std::fmt;

use crate::camera_mode::{
    CameraModeConfig, CameraModeError, CameraModeParameters, CameraModeState, ThirdPersonCameraMode,
};
use zyne_core::{InputState, MouseButton};
use zyne_math::{Camera3d, CameraError};
use zyne_physics::{SweptAabbError, SweptAabbQuery, sweep_aabb};
use zyne_scene::{CollisionFilter, Scene, SceneEntityId};

const DEFAULT_FOV: f32 = 55.0_f32.to_radians();
const DEFAULT_NEAR: f32 = 0.1;
const DEFAULT_FAR: f32 = 2_000.0;

/// Configuration for a third-person follow camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonCameraConfig {
    /// World-space offset from the followed entity to the look-at target.
    pub target_offset: [f32; 3],
    /// Initial camera distance from the look-at target. Positive values outside
    /// the configured minimum/maximum range are clamped during creation.
    pub initial_distance: f32,
    /// Minimum and maximum scroll-zoom distance.
    pub min_distance: f32,
    pub max_distance: f32,
    /// Mouse movement sensitivity in radians per cursor unit.
    pub look_sensitivity: f32,
    /// Exponential zoom sensitivity per scroll unit.
    pub zoom_sensitivity: f32,
    /// Inclusive pitch limits in radians.
    pub min_pitch: f32,
    pub max_pitch: f32,
    /// Vertical perspective field of view in radians.
    pub vertical_fov_radians: f32,
    /// Perspective near and far clip planes.
    pub near: f32,
    pub far: f32,
}

impl Default for ThirdPersonCameraConfig {
    fn default() -> Self {
        Self {
            target_offset: [0.0, 1.4, 0.0],
            initial_distance: 5.0,
            min_distance: 1.0,
            max_distance: 15.0,
            look_sensitivity: 0.005,
            zoom_sensitivity: 0.12,
            min_pitch: -1.2,
            max_pitch: 1.2,
            vertical_fov_radians: DEFAULT_FOV,
            near: DEFAULT_NEAR,
            far: DEFAULT_FAR,
        }
    }
}

/// Temporal follow behavior kept separate from the legacy camera configuration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonFollowOptions {
    /// Exponential convergence rate in inverse seconds. Zero disables smoothing.
    pub response: f32,
}

impl Default for ThirdPersonFollowOptions {
    fn default() -> Self {
        Self { response: 12.0 }
    }
}

/// Collision-volume and recovery settings for third-person camera obstruction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonObstructionOptions {
    /// Half extents of the axis-aligned camera clearance volume in world units.
    pub half_extents: [f32; 3],
    /// Additional distance kept between the camera volume and the hit surface.
    pub safety_margin: f32,
    /// Exponential recovery rate in inverse seconds after an obstruction clears.
    pub recovery_response: f32,
    /// Collision layers used by the camera sweep.
    pub collision_filter: CollisionFilter,
}

impl Default for ThirdPersonObstructionOptions {
    fn default() -> Self {
        Self {
            half_extents: [0.2, 0.2, 0.2],
            safety_margin: 0.15,
            recovery_response: 8.0,
            collision_filter: CollisionFilter::default(),
        }
    }
}

/// Errors returned by the third-person camera controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThirdPersonCameraError {
    /// At least one configuration parameter is NaN or infinite.
    NonFiniteConfigParameter,
    /// The distance range is invalid, or the initial distance is not positive.
    InvalidDistanceRange,
    /// Look sensitivity must not be negative.
    NegativeLookSensitivity,
    /// Zoom sensitivity must not be negative.
    NegativeZoomSensitivity,
    /// Pitch limits must be ordered and remain strictly inside the vertical poles.
    InvalidPitchRange,
    /// Follow delta time must be finite and non-negative.
    InvalidDeltaSeconds,
    /// Follow response must be finite.
    NonFiniteFollowResponse,
    /// Follow response must not be negative.
    NegativeFollowResponse,
    /// Obstruction settings contain non-finite or negative values.
    InvalidObstructionOptions,
    /// The obstruction leaves no valid camera distance above the configured minimum.
    NoValidCameraPlacement,
    /// A Follow/Aim mode transition failed.
    CameraMode(CameraModeError),
    /// A swept-AABB query failed.
    Sweep(SweptAabbError),
    /// Camera construction or validation failed.
    Camera(CameraError),
}

impl fmt::Display for ThirdPersonCameraError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteConfigParameter => {
                formatter.write_str("third-person camera configuration values must be finite")
            }
            Self::InvalidDistanceRange => formatter
                .write_str("third-person camera distance range must be positive and ordered"),
            Self::NegativeLookSensitivity => {
                formatter.write_str("third-person camera look sensitivity must not be negative")
            }
            Self::NegativeZoomSensitivity => {
                formatter.write_str("third-person camera zoom sensitivity must not be negative")
            }
            Self::InvalidPitchRange => formatter
                .write_str("third-person camera pitch limits must be ordered within (-pi/2, pi/2)"),
            Self::InvalidDeltaSeconds => formatter
                .write_str("third-person camera delta time must be finite and non-negative"),
            Self::NonFiniteFollowResponse => {
                formatter.write_str("third-person follow response must be finite")
            }
            Self::NegativeFollowResponse => {
                formatter.write_str("third-person follow response must not be negative")
            }
            Self::InvalidObstructionOptions => formatter
                .write_str("third-person obstruction options must be finite and non-negative"),
            Self::NoValidCameraPlacement => formatter.write_str(
                "camera obstruction leaves no valid placement above the minimum distance",
            ),
            Self::CameraMode(error) => {
                write!(
                    formatter,
                    "third-person camera mode transition failed: {error}"
                )
            }
            Self::Sweep(error) => write!(formatter, "third-person camera sweep failed: {error}"),
            Self::Camera(error) => write!(
                formatter,
                "third-person camera construction failed: {error}"
            ),
        }
    }
}

impl std::error::Error for ThirdPersonCameraError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Camera(error) => Some(error),
            Self::CameraMode(error) => Some(error),
            Self::Sweep(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CameraModeError> for ThirdPersonCameraError {
    fn from(error: CameraModeError) -> Self {
        Self::CameraMode(error)
    }
}

impl From<SweptAabbError> for ThirdPersonCameraError {
    fn from(error: SweptAabbError) -> Self {
        Self::Sweep(error)
    }
}

impl From<CameraError> for ThirdPersonCameraError {
    fn from(error: CameraError) -> Self {
        Self::Camera(error)
    }
}

/// Mouse-driven camera that follows a world-space target.
///
/// Hold the right mouse button and move the cursor to orbit around the target.
/// Use the scroll wheel to zoom. The target position is supplied each update,
/// so the camera follows moving entities without depending on scene or physics
/// types. The controller does not own viewport dimensions; pass the current
/// aspect ratio when building a camera after a resize.
#[derive(Debug, Clone)]
pub struct ThirdPersonCameraController {
    config: ThirdPersonCameraConfig,
    distance: f32,
    yaw: f32,
    /// Collision-resolved orbit yaw used only for the rendered camera.
    resolved_yaw: f32,
    pitch: f32,
    aspect_ratio: f32,
    follow_target: [f32; 3],
    follow_options: ThirdPersonFollowOptions,
    obstruction_options: ThirdPersonObstructionOptions,
    resolved_distance: f32,
    was_obstructed: bool,
    last_cursor_position: Option<(f64, f64)>,
    mode_state: CameraModeState,
}

impl ThirdPersonCameraController {
    /// Creates a follow camera with the default configuration, zero yaw, and a slight downward view angle.
    ///
    /// # Errors
    ///
    /// Returns a configuration or camera validation error when construction fails.
    pub fn new(target: [f32; 3], aspect_ratio: f32) -> Result<Self, ThirdPersonCameraError> {
        Self::with_config(target, aspect_ratio, ThirdPersonCameraConfig::default())
    }

    /// Creates a follow camera with explicit settings.
    ///
    /// The initial distance is clamped to the configured range, and the
    /// initial pitch is clamped to the configured pitch limits.
    ///
    /// # Errors
    ///
    /// Returns a configuration error for invalid settings, or a wrapped camera
    /// validation error when the target or aspect ratio is invalid.
    pub fn with_config(
        target: [f32; 3],
        aspect_ratio: f32,
        config: ThirdPersonCameraConfig,
    ) -> Result<Self, ThirdPersonCameraError> {
        Self::with_follow_options(
            target,
            aspect_ratio,
            config,
            ThirdPersonFollowOptions::default(),
        )
    }

    /// Creates a follow camera with explicit orbit and temporal-follow settings.
    ///
    /// The follow target starts at the supplied world-space position. New
    /// targets are approached by `update_follow` using frame delta time.
    ///
    /// # Errors
    ///
    /// Returns a configuration, follow-options, or camera validation error.
    pub fn with_follow_options(
        target: [f32; 3],
        aspect_ratio: f32,
        config: ThirdPersonCameraConfig,
        follow_options: ThirdPersonFollowOptions,
    ) -> Result<Self, ThirdPersonCameraError> {
        validate_config(config)?;
        validate_follow_options(follow_options)?;
        let mut mode_config = CameraModeConfig::default();
        mode_config.follow.vertical_fov_radians = config.vertical_fov_radians;
        let mode_state = CameraModeState::with_config(mode_config)?;
        let controller = Self {
            config,
            distance: config
                .initial_distance
                .clamp(config.min_distance, config.max_distance),
            yaw: 0.0,
            resolved_yaw: 0.0,
            pitch: 0.2_f32.clamp(config.min_pitch, config.max_pitch),
            aspect_ratio,
            follow_target: target,
            follow_options,
            obstruction_options: ThirdPersonObstructionOptions::default(),
            resolved_distance: config
                .initial_distance
                .clamp(config.min_distance, config.max_distance),
            was_obstructed: false,
            last_cursor_position: None,
            mode_state,
        };
        controller.camera(target)?;
        Ok(controller)
    }

    /// Applies mouse look and scroll zoom, then follows the supplied target.
    ///
    /// Right mouse drag changes yaw and pitch. Scroll changes distance
    /// exponentially within the configured limits.
    ///
    /// # Errors
    ///
    /// Returns a wrapped camera validation error if the target or resulting
    /// camera parameters are invalid. Controller state is unchanged on failure.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn update(
        &mut self,
        input: &InputState,
        target: [f32; 3],
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        let camera = self.apply_input(input, target)?;
        self.follow_target = target;
        self.resolved_yaw = self.yaw;
        self.resolved_distance = (self.distance
            * self.current_mode_parameters().distance_multiplier)
            .clamp(self.config.min_distance, self.config.max_distance);
        self.was_obstructed = false;
        Ok(camera)
    }

    /// Applies orbit and zoom input without changing the followed target.
    ///
    /// Intended for the pre-fixed-update callback so camera-relative movement
    /// observes the latest yaw before fixed simulation runs.
    ///
    /// # Errors
    ///
    /// Returns a camera validation error if the current camera cannot be built.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn update_input(&mut self, input: &InputState) -> Result<Camera3d, ThirdPersonCameraError> {
        self.apply_input(input, self.follow_target)
    }

    /// Advances the smoothed follow target using frame delta time.
    ///
    /// Exponential damping is frame-rate independent for a stationary
    /// destination. A zero delta leaves the target unchanged; a large delta
    /// converges without overshooting. Invalid input never mutates controller
    /// state.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid delta time or target values, or if camera
    /// construction fails. The previous follow target is preserved on failure.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn update_follow(
        &mut self,
        target: [f32; 3],
        delta_seconds: f32,
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(ThirdPersonCameraError::InvalidDeltaSeconds);
        }
        if !target.iter().all(|value| value.is_finite()) {
            return Err(CameraError::NonFiniteParameter.into());
        }

        let response = f64::from(self.follow_options.response);
        let elapsed = f64::from(delta_seconds);
        let alpha = (1.0 - (-response * elapsed).exp()) as f32;
        let mut next_target = self.follow_target;
        for (axis, next_value) in next_target.iter_mut().enumerate() {
            let current = f64::from(self.follow_target[axis]);
            let destination = f64::from(target[axis]);
            let value = current + (destination - current) * f64::from(alpha);
            if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
                return Err(CameraError::NonFiniteParameter.into());
            }
            *next_value = value as f32;
        }

        let mut next_mode_state = self.mode_state;
        let mut mode_parameters = next_mode_state.update(delta_seconds)?;
        if !next_mode_state.is_transitioning()
            && next_mode_state.current_mode() == ThirdPersonCameraMode::Follow
        {
            mode_parameters.vertical_fov_radians = self.config.vertical_fov_radians;
        }
        let effective_distance = (self.distance * mode_parameters.distance_multiplier)
            .clamp(self.config.min_distance, self.config.max_distance);
        let camera = self.build_camera_with_mode(
            next_target,
            self.aspect_ratio,
            self.yaw,
            self.pitch,
            effective_distance,
            mode_parameters,
        )?;
        self.follow_target = next_target;
        self.mode_state = next_mode_state;
        self.resolved_yaw = self.yaw;
        self.resolved_distance = effective_distance;
        self.was_obstructed = false;
        Ok(camera)
    }

    /// Replaces the camera obstruction settings after validating them.
    ///
    /// # Errors
    ///
    /// Returns `InvalidObstructionOptions` without changing the current settings
    /// when any extent, margin, or response is invalid.
    pub fn set_obstruction_options(
        &mut self,
        options: ThirdPersonObstructionOptions,
    ) -> Result<(), ThirdPersonCameraError> {
        validate_obstruction_options(options)?;
        self.obstruction_options = options;
        Ok(())
    }

    /// Advances follow smoothing and resolves the camera boom against scene solids.
    ///
    /// A hit pulls the camera inward immediately. When a hit moves farther away,
    /// or the boom becomes clear, the resolved distance recovers exponentially.
    /// The requested zoom distance remains independent from the resolved distance.
    /// The followed entity is excluded from the sweep.
    ///
    /// The next follow target and fallback camera are validated before state is
    /// committed. If no safe boom distance remains, the controller still advances
    /// the follow target while retaining its last resolved distance, then reports
    /// `NoValidCameraPlacement`. This keeps a moving character (including vertical
    /// jumps) in view while signaling that obstruction handling needs recovery.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid delta/target values, invalid sweep geometry,
    /// an obstruction closer than the configured minimum camera distance, or
    /// invalid camera construction.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::too_many_lines
    )]
    pub fn update_follow_with_obstruction(
        &mut self,
        target: [f32; 3],
        delta_seconds: f32,
        scene: &Scene,
        followed_entity: SceneEntityId,
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(ThirdPersonCameraError::InvalidDeltaSeconds);
        }
        if !target.iter().all(|value| value.is_finite()) {
            return Err(CameraError::NonFiniteParameter.into());
        }
        validate_obstruction_options(self.obstruction_options)?;

        let elapsed = f64::from(delta_seconds);
        let follow_alpha =
            (1.0 - (-f64::from(self.follow_options.response) * elapsed).exp()) as f32;
        let mut next_target = self.follow_target;
        for axis in 0..3 {
            let value = f64::from(self.follow_target[axis])
                + (f64::from(target[axis]) - f64::from(self.follow_target[axis]))
                    * f64::from(follow_alpha);
            if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
                return Err(CameraError::NonFiniteParameter.into());
            }
            next_target[axis] = value as f32;
        }

        let mut next_mode_state = self.mode_state;
        let mut mode_parameters = next_mode_state.update(delta_seconds)?;
        if !next_mode_state.is_transitioning()
            && next_mode_state.current_mode() == ThirdPersonCameraMode::Follow
        {
            mode_parameters.vertical_fov_radians = self.config.vertical_fov_radians;
        }
        let effective_distance = (self.distance * mode_parameters.distance_multiplier)
            .clamp(self.config.min_distance, self.config.max_distance);
        let look_at = mode_look_at(
            next_target,
            self.config.target_offset,
            self.yaw,
            mode_parameters,
        );

        // Prefer the requested orbit while it remains reasonably clear. If a
        // wall blocks most of the boom, search deterministic orbit candidates
        // around the target before falling back to an unsafe/stale camera pose.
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
        let mut best: Option<(f32, f32, f32)> = None;
        for offset in candidate_offsets {
            let candidate_yaw = (self.yaw + offset).rem_euclid(std::f32::consts::TAU);
            let horizontal = effective_distance * self.pitch.cos();
            let displacement = [
                horizontal * candidate_yaw.sin(),
                effective_distance * self.pitch.sin(),
                horizontal * candidate_yaw.cos(),
            ];
            let query = SweptAabbQuery::new(
                look_at,
                self.obstruction_options.half_extents,
                displacement,
                self.obstruction_options.collision_filter,
            )
            .ignoring(followed_entity);
            let hit = sweep_aabb(scene, query)?;
            if offset == 0.0 && hit.is_none() {
                best = Some((effective_distance, 0.0, candidate_yaw));
                break;
            }
            let safe_distance = hit.map_or(effective_distance, |hit| {
                effective_distance * hit.fraction() - self.obstruction_options.safety_margin
            });
            if !safe_distance.is_finite() || safe_distance < self.config.min_distance {
                continue;
            }

            let angular_cost = offset.abs();
            let replace = match best {
                None => true,
                Some((best_distance, best_angular_cost, _)) => {
                    safe_distance > best_distance + 1.0e-4
                        || ((safe_distance - best_distance).abs() <= 1.0e-4
                            && angular_cost < best_angular_cost)
                }
            };
            if replace {
                best = Some((safe_distance, angular_cost, candidate_yaw));
            }
        }

        let Some((mut safe_distance, _, mut selected_yaw)) = best else {
            // No tested orbit has a valid clearance. Keep the last committed
            // camera pose, but continue following the target so vertical motion
            // remains visible to the next recovery attempt.
            self.build_camera_with_mode(
                next_target,
                self.aspect_ratio,
                self.resolved_yaw,
                self.pitch,
                self.resolved_distance,
                mode_parameters,
            )?;
            self.follow_target = next_target;
            self.was_obstructed = true;
            return Err(ThirdPersonCameraError::NoValidCameraPlacement);
        };

        // Ease orbit transitions only when the intermediate boom remains
        // clear. This prevents the camera transition itself from moving through
        // an obstacle while allowing smooth movement whenever the arc is safe.
        if angle_difference(self.resolved_yaw, selected_yaw) > 1.0e-4 {
            let recovering_yaw = damp_angle(
                self.resolved_yaw,
                selected_yaw,
                self.obstruction_options.recovery_response,
                delta_seconds,
            );
            let recovering_distance = swept_camera_safe_distance(
                scene,
                look_at,
                recovering_yaw,
                self.pitch,
                effective_distance,
                self.obstruction_options,
                followed_entity,
            )?;
            if recovering_distance >= self.config.min_distance {
                selected_yaw = recovering_yaw;
                safe_distance = recovering_distance;
            }
        }

        let next_resolved_distance = if safe_distance < self.resolved_distance {
            // Pull inward immediately whenever the currently interpolated boom
            // becomes less clear, regardless of whether its yaw is requested or
            // collision-resolved.
            safe_distance
        } else {
            // Both distance and orbit recover smoothly as clearance improves.
            damp_distance(
                self.resolved_distance,
                safe_distance,
                self.obstruction_options.recovery_response,
                delta_seconds,
            )
        };
        let next_was_obstructed = safe_distance < effective_distance - 1.0e-4
            || angle_difference(selected_yaw, self.yaw) > 1.0e-4;
        let camera = self.build_camera_with_mode(
            next_target,
            self.aspect_ratio,
            selected_yaw,
            self.pitch,
            next_resolved_distance,
            mode_parameters,
        )?;
        self.follow_target = next_target;
        self.mode_state = next_mode_state;
        self.resolved_yaw = selected_yaw;
        self.resolved_distance = next_resolved_distance;
        self.was_obstructed = next_was_obstructed;
        Ok(camera)
    }

    /// Requests a Follow or Aim framing transition without changing the
    /// requested user zoom or camera-relative movement basis.
    ///
    /// # Errors
    ///
    /// Returns a mode validation error and leaves the current transition unchanged.
    pub fn request_mode(
        &mut self,
        mode: ThirdPersonCameraMode,
        config: CameraModeConfig,
    ) -> Result<(), CameraModeError> {
        let mut config = config.validate()?;
        config.follow.vertical_fov_radians = self.config.vertical_fov_radians;
        config = config.validate()?;
        let mut next_state = self.mode_state;
        next_state.request_mode(mode, config)?;
        self.mode_state = next_state;
        Ok(())
    }

    /// Returns the current Follow/Aim transition state.
    #[must_use]
    pub const fn mode_state(&self) -> &CameraModeState {
        &self.mode_state
    }

    /// Returns the current collision-resolved camera distance.
    #[must_use]
    pub const fn resolved_distance(&self) -> f32 {
        self.resolved_distance
    }

    /// Returns the currently smoothed world-space follow target.
    #[must_use]
    pub const fn follow_target(&self) -> [f32; 3] {
        self.follow_target
    }

    /// Builds the camera at the current smoothed target for a viewport.
    ///
    /// # Errors
    ///
    /// Returns a camera validation error for an invalid aspect ratio or target.
    pub fn camera_at_follow_target(
        &self,
        aspect_ratio: f32,
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        self.build_camera_with_mode(
            self.follow_target,
            aspect_ratio,
            self.resolved_yaw,
            self.pitch,
            self.resolved_distance,
            self.current_mode_parameters(),
        )
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn apply_input(
        &mut self,
        input: &InputState,
        target: [f32; 3],
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        let mut next_yaw = self.yaw;
        let mut next_pitch = self.pitch;
        let mut next_distance = self.distance;
        let cursor = input.cursor_position();
        let mut next_cursor = None;

        if let Some((x, y)) = cursor.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            if input.is_mouse_pressed(MouseButton::Right)
                && !input.just_mouse_pressed(MouseButton::Right)
            {
                if let Some((last_x, last_y)) = self.last_cursor_position {
                    let delta_x = (x - last_x) as f32;
                    let delta_y = (y - last_y) as f32;
                    next_yaw = (next_yaw - delta_x * self.config.look_sensitivity)
                        .rem_euclid(std::f32::consts::TAU);
                    next_pitch = (next_pitch + delta_y * self.config.look_sensitivity)
                        .clamp(self.config.min_pitch, self.config.max_pitch);
                }
            }
            next_cursor = Some((x, y));
        }

        let (_, scroll_y) = input.scroll_delta();
        if scroll_y.is_finite() && scroll_y != 0.0 {
            let exponent = -(scroll_y as f32) * self.config.zoom_sensitivity;
            next_distance = (next_distance * exponent.exp())
                .clamp(self.config.min_distance, self.config.max_distance);
        }

        let mode = self.current_mode_parameters();
        let camera = self.build_camera_with_mode(
            target,
            self.aspect_ratio,
            next_yaw,
            next_pitch,
            next_distance * mode.distance_multiplier,
            mode,
        )?;
        self.yaw = next_yaw;
        self.pitch = next_pitch;
        self.distance = next_distance;
        self.last_cursor_position = next_cursor;
        Ok(camera)
    }

    /// Builds the current camera for a moving target.
    ///
    /// # Errors
    ///
    /// Returns a wrapped camera validation error when the target or stored
    /// settings are invalid.
    pub fn camera(&self, target: [f32; 3]) -> Result<Camera3d, ThirdPersonCameraError> {
        self.camera_with_aspect_ratio(target, self.aspect_ratio)
    }

    /// Builds the current camera using a viewport's current aspect ratio.
    ///
    /// This is the preferred path after a window resize; it does not mutate
    /// controller state and therefore remains safe for zero-sized/minimized
    /// surfaces when callers defer camera construction until dimensions exist.
    ///
    /// # Errors
    ///
    /// Returns a wrapped camera validation error when the aspect ratio or
    /// target is invalid.
    pub fn camera_with_aspect_ratio(
        &self,
        target: [f32; 3],
        aspect_ratio: f32,
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        let mode = self.current_mode_parameters();
        self.build_camera_with_mode(
            target,
            aspect_ratio,
            self.yaw,
            self.pitch,
            (self.distance * mode.distance_multiplier)
                .clamp(self.config.min_distance, self.config.max_distance),
            mode,
        )
    }

    /// Changes the stored viewport aspect ratio after validation.
    ///
    /// # Errors
    ///
    /// Returns a wrapped camera validation error for a non-finite or
    /// non-positive ratio.
    pub fn set_aspect_ratio(&mut self, aspect_ratio: f32) -> Result<(), ThirdPersonCameraError> {
        if !aspect_ratio.is_finite() {
            return Err(CameraError::NonFiniteParameter.into());
        }
        if aspect_ratio <= 0.0 {
            return Err(CameraError::InvalidAspectRatio.into());
        }
        self.aspect_ratio = aspect_ratio;
        Ok(())
    }

    /// Returns the horizontal forward direction on the XZ plane.
    ///
    /// This basis can be supplied to the character movement controller.
    #[must_use]
    pub fn movement_forward(&self) -> [f32; 3] {
        [-self.yaw.sin(), 0.0, -self.yaw.cos()]
    }

    /// Returns the horizontal right direction on the XZ plane.
    ///
    /// This basis can be supplied to the character movement controller.
    #[must_use]
    pub fn movement_right(&self) -> [f32; 3] {
        [self.yaw.cos(), 0.0, -self.yaw.sin()]
    }

    /// Returns the current camera distance.
    #[must_use]
    pub const fn distance(&self) -> f32 {
        self.distance
    }

    /// Replaces the requested orbit yaw. Collision-resolved yaw continues to
    /// converge toward this heading during the next obstruction-aware update.
    pub fn set_yaw(&mut self, yaw: f32) {
        if yaw.is_finite() {
            self.yaw = yaw.rem_euclid(std::f32::consts::TAU);
        }
    }

    /// Returns the current yaw in radians.
    #[must_use]
    pub const fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Returns the current pitch in radians.
    #[must_use]
    pub const fn pitch(&self) -> f32 {
        self.pitch
    }

    fn current_mode_parameters(&self) -> CameraModeParameters {
        let mut parameters = self.mode_state.parameters();
        if !self.mode_state.is_transitioning()
            && self.mode_state.current_mode() == ThirdPersonCameraMode::Follow
        {
            parameters.vertical_fov_radians = self.config.vertical_fov_radians;
        }
        parameters
    }

    fn build_camera_with_mode(
        &self,
        target: [f32; 3],
        aspect_ratio: f32,
        yaw: f32,
        pitch: f32,
        distance: f32,
        mode: CameraModeParameters,
    ) -> Result<Camera3d, ThirdPersonCameraError> {
        if !target.iter().all(|value| value.is_finite()) {
            return Err(CameraError::NonFiniteParameter.into());
        }
        let look_at = mode_look_at(target, self.config.target_offset, yaw, mode);
        let horizontal = distance * pitch.cos();
        let position = [
            look_at[0] + horizontal * yaw.sin(),
            look_at[1] + distance * pitch.sin(),
            look_at[2] + horizontal * yaw.cos(),
        ];
        Ok(Camera3d::new(
            position,
            look_at,
            [0.0, 1.0, 0.0],
            mode.vertical_fov_radians,
            aspect_ratio,
            self.config.near,
            self.config.far,
        )?)
    }
}

fn mode_look_at(
    target: [f32; 3],
    target_offset: [f32; 3],
    yaw: f32,
    mode: CameraModeParameters,
) -> [f32; 3] {
    let right = [yaw.cos(), 0.0, -yaw.sin()];
    [
        target[0] + target_offset[0] + right[0] * mode.shoulder_offset[0],
        target[1] + target_offset[1] + mode.shoulder_offset[1],
        target[2] + target_offset[2] + right[2] * mode.shoulder_offset[0],
    ]
}

fn validate_follow_options(
    options: ThirdPersonFollowOptions,
) -> Result<(), ThirdPersonCameraError> {
    if !options.response.is_finite() {
        return Err(ThirdPersonCameraError::NonFiniteFollowResponse);
    }
    if options.response < 0.0 {
        return Err(ThirdPersonCameraError::NegativeFollowResponse);
    }
    Ok(())
}

fn validate_obstruction_options(
    options: ThirdPersonObstructionOptions,
) -> Result<(), ThirdPersonCameraError> {
    if !options
        .half_extents
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
        || !options.safety_margin.is_finite()
        || options.safety_margin < 0.0
        || !options.recovery_response.is_finite()
        || options.recovery_response < 0.0
    {
        return Err(ThirdPersonCameraError::InvalidObstructionOptions);
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn damp_distance(current: f32, target: f32, response: f32, delta_seconds: f32) -> f32 {
    let alpha = (1.0 - (-f64::from(response) * f64::from(delta_seconds)).exp()) as f32;
    current + (target - current) * alpha
}

fn shortest_angle_delta(current: f32, target: f32) -> f32 {
    (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI
}

fn angle_difference(current: f32, target: f32) -> f32 {
    shortest_angle_delta(current, target).abs()
}

fn damp_angle(current: f32, target: f32, response: f32, delta_seconds: f32) -> f32 {
    let delta = shortest_angle_delta(current, target);
    (current + delta * (1.0 - (-response * delta_seconds).exp())).rem_euclid(std::f32::consts::TAU)
}

fn swept_camera_safe_distance(
    scene: &Scene,
    look_at: [f32; 3],
    yaw: f32,
    pitch: f32,
    requested_distance: f32,
    options: ThirdPersonObstructionOptions,
    followed_entity: SceneEntityId,
) -> Result<f32, ThirdPersonCameraError> {
    let horizontal = requested_distance * pitch.cos();
    let displacement = [
        horizontal * yaw.sin(),
        requested_distance * pitch.sin(),
        horizontal * yaw.cos(),
    ];
    let query = SweptAabbQuery::new(
        look_at,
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

fn validate_config(config: ThirdPersonCameraConfig) -> Result<(), ThirdPersonCameraError> {
    if !config
        .target_offset
        .iter()
        .chain(
            [
                config.initial_distance,
                config.min_distance,
                config.max_distance,
                config.look_sensitivity,
                config.zoom_sensitivity,
                config.min_pitch,
                config.max_pitch,
                config.vertical_fov_radians,
                config.near,
                config.far,
            ]
            .iter(),
        )
        .all(|value| value.is_finite())
    {
        return Err(ThirdPersonCameraError::NonFiniteConfigParameter);
    }
    if config.min_distance <= 0.0
        || config.max_distance < config.min_distance
        || config.initial_distance <= 0.0
    {
        return Err(ThirdPersonCameraError::InvalidDistanceRange);
    }
    if config.look_sensitivity < 0.0 {
        return Err(ThirdPersonCameraError::NegativeLookSensitivity);
    }
    if config.zoom_sensitivity < 0.0 {
        return Err(ThirdPersonCameraError::NegativeZoomSensitivity);
    }
    if config.min_pitch >= config.max_pitch
        || config.min_pitch <= -std::f32::consts::FRAC_PI_2
        || config.max_pitch >= std::f32::consts::FRAC_PI_2
    {
        return Err(ThirdPersonCameraError::InvalidPitchRange);
    }
    if config.near <= 0.0 || config.far <= config.near {
        return Err(CameraError::InvalidClipPlanes.into());
    }
    if config.vertical_fov_radians <= 0.0 || config.vertical_fov_radians >= std::f32::consts::PI {
        return Err(CameraError::InvalidFieldOfView.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        CameraModeConfig, ThirdPersonCameraConfig, ThirdPersonCameraController,
        ThirdPersonCameraError, ThirdPersonCameraMode, angle_difference,
    };
    use zyne_core::{ButtonState, InputEvent, InputState, MouseButton, ScrollDelta};
    use zyne_math::{Aabb3, Transform3d};
    use zyne_scene::{Collider3d, ColliderKind, Scene};

    fn obstruction_scene() -> (Scene, zyne_scene::SceneEntityId) {
        let mut scene = Scene::new("Camera obstruction").unwrap();
        let followed = scene
            .spawn_entity("Followed character", Transform3d::identity())
            .unwrap();
        let wall = scene
            .spawn_entity(
                "Wall",
                Transform3d::new([0.0, 1.4, 2.5], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            wall,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -2.0, -0.1], [2.0, 2.0, 0.1]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        (scene, followed)
    }

    #[test]
    fn aim_transition_changes_framing_without_changing_zoom_or_movement_basis() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let mut scene = Scene::new("Aim mode").unwrap();
        let followed = scene
            .spawn_entity("Followed character", Transform3d::identity())
            .unwrap();
        let forward = controller.movement_forward();
        let right = controller.movement_right();
        let requested_distance = controller.distance();
        let config = CameraModeConfig::default();

        controller
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        controller
            .update_follow_with_obstruction(
                [0.0; 3],
                config.transition_seconds / 2.0,
                &scene,
                followed,
            )
            .unwrap();

        let halfway = controller.mode_state().parameters();
        assert!((halfway.shoulder_offset[0] - 0.39).abs() < 1.0e-4);
        assert!((halfway.distance_multiplier - 0.84).abs() < 1.0e-4);
        assert_eq!(controller.distance(), requested_distance);
        assert_eq!(controller.movement_forward(), forward);
        assert_eq!(controller.movement_right(), right);

        controller
            .update_follow_with_obstruction(
                [0.0; 3],
                config.transition_seconds / 2.0,
                &scene,
                followed,
            )
            .unwrap();
        assert_eq!(
            controller.mode_state().current_mode(),
            ThirdPersonCameraMode::Aim
        );
        assert_eq!(controller.mode_state().parameters(), config.aim);
        assert_eq!(controller.distance(), requested_distance);
    }

    #[test]
    fn aim_mode_keeps_obstruction_resolution_active() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let (scene, followed) = obstruction_scene();
        let config = CameraModeConfig::default();
        controller
            .request_mode(ThirdPersonCameraMode::Aim, config)
            .unwrap();
        controller
            .update_follow_with_obstruction([0.0; 3], config.transition_seconds, &scene, followed)
            .unwrap();

        assert_eq!(
            controller.mode_state().current_mode(),
            ThirdPersonCameraMode::Aim
        );
        let requested_aim_distance = controller.distance() * config.aim.distance_multiplier;
        assert!(controller.resolved_distance() <= requested_aim_distance);
        assert!(
            controller.resolved_distance() < requested_aim_distance - 1.0e-4
                || angle_difference(controller.resolved_yaw, controller.yaw) > 1.0e-4,
            "Aim obstruction must shorten the boom or select a collision-free orbit"
        );
    }

    #[test]
    fn obstruction_repositions_camera_around_wall_and_preserves_requested_zoom() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let (scene, followed) = obstruction_scene();
        let camera = controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();

        assert_eq!(controller.distance(), 5.0);
        assert!(controller.resolved_distance() < controller.distance());
        assert!(controller.resolved_yaw > controller.yaw + 1.0e-4);
        assert!(camera.position()[0].abs() > 0.1);
    }

    #[test]
    fn zoom_request_remains_independent_while_obstructed() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let (scene, followed) = obstruction_scene();
        controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();

        let mut input = InputState::new();
        input.process_event(InputEvent::MouseWheel(ScrollDelta::Lines {
            x: 0.0,
            y: 1.0,
        }));
        controller.update_input(&input).unwrap();
        let requested_distance = controller.distance();
        controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();

        assert!(requested_distance < 5.0);
        assert_eq!(controller.distance(), requested_distance);
        assert!(controller.resolved_distance() < requested_distance);
    }

    #[test]
    fn obstruction_recovery_is_smooth_after_path_clears() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let (mut scene, followed) = obstruction_scene();
        controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();
        let obstructed_yaw = controller.resolved_yaw;
        let obstructed_distance = controller.resolved_distance();
        assert!(angle_difference(obstructed_yaw, controller.yaw) > 1.0e-4);
        assert!(obstructed_distance < controller.distance());

        let wall = scene.collider_snapshots()[0].entity_id;
        scene.set_entity_collider(wall, None);
        controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();
        let first_recovery_yaw = controller.resolved_yaw;
        let first_recovery_distance = controller.resolved_distance();

        assert!(
            angle_difference(first_recovery_yaw, controller.yaw)
                < angle_difference(obstructed_yaw, controller.yaw)
        );
        assert!(first_recovery_distance > obstructed_distance);
        assert!(first_recovery_distance < controller.distance());
        for _ in 0..120 {
            controller
                .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
                .unwrap();
        }
        assert!(angle_difference(controller.resolved_yaw, controller.yaw) < 1.0e-3);
        assert!((controller.resolved_distance() - controller.distance()).abs() < 1.0e-3);
    }

    #[test]
    fn obstruction_ignores_followed_entity_and_triggers() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let mut scene = Scene::new("Ignored character").unwrap();
        let followed = scene
            .spawn_entity("Character", Transform3d::identity())
            .unwrap();
        scene.set_entity_collider(
            followed,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        let trigger = scene
            .spawn_entity(
                "Trigger volume",
                Transform3d::new([0.0, 1.4, 2.5], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            trigger,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -2.0, -0.1], [2.0, 2.0, 0.1]).unwrap(),
                ColliderKind::Trigger,
            )),
        );
        controller
            .update_follow_with_obstruction([0.0; 3], 0.016, &scene, followed)
            .unwrap();
        assert_eq!(controller.resolved_distance(), controller.distance());
    }

    #[test]
    fn vertical_follow_remains_tracked_while_camera_repositions_around_near_wall() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let mut scene = Scene::new("Vertical camera recovery").unwrap();
        let followed = scene
            .spawn_entity("Character", Transform3d::identity())
            .unwrap();
        let wall = scene
            .spawn_entity(
                "Near wall",
                Transform3d::new([0.0, 1.4, 0.55], [0.0, 0.0, 0.0, 1.0], [1.0; 3]).unwrap(),
            )
            .unwrap();
        scene.set_entity_collider(
            wall,
            Some(Collider3d::new(
                Aabb3::new([-2.0, -2.0, -0.1], [2.0, 2.0, 0.1]).unwrap(),
                ColliderKind::Solid,
            )),
        );
        let before_target = controller.follow_target();

        // A nearby wall blocks the requested boom. The controller should find
        // an alternate orbit while continuing to track vertical character motion.
        let first_camera = controller
            .update_follow_with_obstruction([1.0, 2.0, 0.0], 0.1, &scene, followed)
            .unwrap();
        let first_target = controller.follow_target();
        assert!(first_target[0] > before_target[0]);
        assert!(first_target[1] > before_target[1]);
        assert!((controller.resolved_yaw - controller.yaw).abs() > 0.3);
        let mut camera = first_camera;
        for _ in 0..60 {
            camera = controller
                .update_follow_with_obstruction([1.0, 2.0, 0.0], 0.1, &scene, followed)
                .unwrap();
        }
        assert!(camera.position()[0].abs() > 3.0);

        camera = controller
            .update_follow_with_obstruction([1.0, 4.0, 0.0], 0.1, &scene, followed)
            .unwrap();
        assert!(controller.follow_target()[1] > first_target[1]);
        assert!(camera.target()[1] > first_target[1]);
    }

    #[test]
    fn rejects_invalid_obstruction_options_without_replacing_current_options() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        assert_eq!(
            controller.set_obstruction_options(super::ThirdPersonObstructionOptions {
                half_extents: [-0.1, 0.2, 0.2],
                ..super::ThirdPersonObstructionOptions::default()
            }),
            Err(ThirdPersonCameraError::InvalidObstructionOptions)
        );
        assert_eq!(controller.resolved_distance(), controller.distance());
    }

    #[test]
    fn zero_follow_response_disables_smoothing() {
        let mut controller = ThirdPersonCameraController::with_follow_options(
            [1.0, 2.0, 3.0],
            1.0,
            ThirdPersonCameraConfig::default(),
            super::ThirdPersonFollowOptions { response: 0.0 },
        )
        .unwrap();

        controller.update_follow([9.0, 8.0, 7.0], 1.0).unwrap();
        assert_eq!(controller.follow_target(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn rejects_invalid_follow_response_options() {
        for (response, expected) in [
            (f32::NAN, ThirdPersonCameraError::NonFiniteFollowResponse),
            (-1.0, ThirdPersonCameraError::NegativeFollowResponse),
        ] {
            assert_eq!(
                ThirdPersonCameraController::with_follow_options(
                    [0.0; 3],
                    1.0,
                    ThirdPersonCameraConfig::default(),
                    super::ThirdPersonFollowOptions { response },
                )
                .unwrap_err(),
                expected
            );
        }
    }

    #[test]
    fn follow_smoothing_converges_monotonically_without_overshoot() {
        let mut controller = ThirdPersonCameraController::with_follow_options(
            [0.0; 3],
            1.0,
            ThirdPersonCameraConfig::default(),
            super::ThirdPersonFollowOptions { response: 4.0 },
        )
        .unwrap();

        controller.update_follow([10.0, 0.0, 0.0], 0.1).unwrap();
        let first_x = controller.follow_target()[0];
        controller.update_follow([10.0, 0.0, 0.0], 0.1).unwrap();
        let second_x = controller.follow_target()[0];

        assert!(first_x > 0.0 && first_x < 10.0);
        assert!(second_x > first_x && second_x < 10.0);
    }

    #[test]
    fn follow_smoothing_is_independent_of_frame_partition_for_fixed_destination() {
        let mut single = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let mut partitioned = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();

        single.update_follow([10.0, 0.0, 0.0], 0.5).unwrap();
        for _ in 0..5 {
            partitioned.update_follow([10.0, 0.0, 0.0], 0.1).unwrap();
        }

        assert!((single.follow_target()[0] - partitioned.follow_target()[0]).abs() < 1.0e-5);
    }

    #[test]
    fn zero_and_large_follow_deltas_are_stable() {
        let mut controller = ThirdPersonCameraController::new([1.0, 2.0, 3.0], 1.0).unwrap();
        controller.update_follow([9.0, 8.0, 7.0], 0.0).unwrap();
        assert_eq!(controller.follow_target(), [1.0, 2.0, 3.0]);

        controller.update_follow([9.0, 8.0, 7.0], 1000.0).unwrap();
        let target = controller.follow_target();
        assert!((target[0] - 9.0).abs() < 1.0e-4);
        assert!((target[1] - 8.0).abs() < 1.0e-4);
        assert!((target[2] - 7.0).abs() < 1.0e-4);
    }

    #[test]
    fn invalid_follow_updates_preserve_controller_state() {
        let mut controller = ThirdPersonCameraController::new([1.0, 2.0, 3.0], 1.0).unwrap();
        let before = controller.follow_target();

        assert_eq!(
            controller
                .update_follow([4.0, 5.0, 6.0], f32::NAN)
                .unwrap_err(),
            ThirdPersonCameraError::InvalidDeltaSeconds
        );
        assert_eq!(
            controller.update_follow([4.0, 5.0, 6.0], -0.1).unwrap_err(),
            ThirdPersonCameraError::InvalidDeltaSeconds
        );
        assert!(
            controller
                .update_follow([f32::INFINITY, 0.0, 0.0], 0.1)
                .is_err()
        );
        assert_eq!(controller.follow_target(), before);
    }

    #[test]
    fn input_only_update_keeps_the_smoothed_follow_target() {
        let mut controller = ThirdPersonCameraController::new([1.0, 2.0, 3.0], 1.0).unwrap();
        let mut input = InputState::new();
        input.process_event(InputEvent::CursorMoved { x: 10.0, y: 10.0 });

        controller.update_input(&input).unwrap();
        assert_eq!(controller.follow_target(), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn follows_a_moving_target_and_applies_target_offset() {
        let controller = ThirdPersonCameraController::new([1.0, 2.0, 3.0], 16.0 / 9.0)
            .expect("controller should be valid");
        let camera = controller
            .camera([4.0, 5.0, 6.0])
            .expect("camera should be valid");
        assert_eq!(camera.target(), [4.0, 6.4, 6.0]);
    }

    #[test]
    fn initial_pitch_is_clamped_to_custom_configuration_limits() {
        let lower_limited = ThirdPersonCameraConfig {
            min_pitch: 0.5,
            max_pitch: 1.0,
            ..ThirdPersonCameraConfig::default()
        };
        let lower_controller =
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, lower_limited).unwrap();
        assert_eq!(lower_controller.pitch(), 0.5);

        let upper_limited = ThirdPersonCameraConfig {
            min_pitch: -1.0,
            max_pitch: 0.1,
            ..ThirdPersonCameraConfig::default()
        };
        let upper_controller =
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, upper_limited).unwrap();
        assert_eq!(upper_controller.pitch(), 0.1);
    }

    #[test]
    fn right_drag_changes_yaw_and_pitch_with_pitch_clamping() {
        let config = ThirdPersonCameraConfig {
            min_pitch: -0.5,
            max_pitch: 0.5,
            ..ThirdPersonCameraConfig::default()
        };
        let mut controller =
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, config).unwrap();
        let initial_yaw = controller.yaw();
        let mut input = InputState::new();
        input.process_event(InputEvent::CursorMoved { x: 10.0, y: 10.0 });
        input.process_event(InputEvent::MouseButton {
            button: MouseButton::Right,
            state: ButtonState::Pressed,
        });
        controller.update(&input, [0.0; 3]).unwrap();
        input.begin_frame();
        input.process_event(InputEvent::CursorMoved { x: 30.0, y: 500.0 });
        controller.update(&input, [0.0; 3]).unwrap();
        assert_ne!(controller.yaw(), initial_yaw);
        assert_eq!(controller.pitch(), 0.5);
    }

    #[test]
    fn scroll_zoom_is_clamped_to_configured_limits() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let mut input = InputState::new();
        input.process_event(InputEvent::MouseWheel(ScrollDelta::Lines {
            x: 0.0,
            y: 100.0,
        }));
        controller.update(&input, [0.0; 3]).unwrap();
        assert_eq!(controller.distance(), 1.0);
        input.begin_frame();
        input.process_event(InputEvent::MouseWheel(ScrollDelta::Lines {
            x: 0.0,
            y: -100.0,
        }));
        controller.update(&input, [0.0; 3]).unwrap();
        assert_eq!(controller.distance(), 15.0);
    }

    #[test]
    fn movement_basis_is_horizontal_and_orthogonal() {
        let controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        let forward = controller.movement_forward();
        let right = controller.movement_right();
        assert!((forward[0] * right[0] + forward[2] * right[2]).abs() < 1.0e-6);
        assert!((forward[0] * forward[0] + forward[2] * forward[2] - 1.0).abs() < 1.0e-6);
        assert!((right[0] * right[0] + right[2] * right[2] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn aspect_ratio_and_invalid_target_do_not_mutate_controller() {
        let mut controller = ThirdPersonCameraController::new([0.0; 3], 1.0).unwrap();
        assert!(controller.camera_with_aspect_ratio([0.0; 3], 0.0).is_err());
        assert_eq!(controller.set_aspect_ratio(2.0), Ok(()));
        assert_eq!(
            controller.camera([f32::NAN, 0.0, 0.0]).unwrap_err(),
            ThirdPersonCameraError::Camera(zyne_math::CameraError::NonFiniteParameter)
        );
        assert_eq!(controller.distance(), 5.0);
    }

    #[test]
    fn rejects_invalid_configuration() {
        let config = ThirdPersonCameraConfig {
            max_distance: 0.5,
            ..ThirdPersonCameraConfig::default()
        };
        assert_eq!(
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, config).unwrap_err(),
            ThirdPersonCameraError::InvalidDistanceRange
        );
    }

    #[test]
    fn reports_specific_configuration_errors() {
        let cases = [
            (
                ThirdPersonCameraConfig {
                    look_sensitivity: -0.1,
                    ..ThirdPersonCameraConfig::default()
                },
                ThirdPersonCameraError::NegativeLookSensitivity,
            ),
            (
                ThirdPersonCameraConfig {
                    zoom_sensitivity: -0.1,
                    ..ThirdPersonCameraConfig::default()
                },
                ThirdPersonCameraError::NegativeZoomSensitivity,
            ),
            (
                ThirdPersonCameraConfig {
                    min_pitch: 0.5,
                    max_pitch: 0.4,
                    ..ThirdPersonCameraConfig::default()
                },
                ThirdPersonCameraError::InvalidPitchRange,
            ),
            (
                ThirdPersonCameraConfig {
                    target_offset: [f32::NAN, 0.0, 0.0],
                    ..ThirdPersonCameraConfig::default()
                },
                ThirdPersonCameraError::NonFiniteConfigParameter,
            ),
        ];

        for (config, expected) in cases {
            assert_eq!(
                ThirdPersonCameraController::with_config([0.0; 3], 1.0, config).unwrap_err(),
                expected
            );
        }
    }

    #[test]
    fn initial_distance_is_clamped_to_configured_range() {
        let below_minimum = ThirdPersonCameraConfig {
            initial_distance: 0.5,
            ..ThirdPersonCameraConfig::default()
        };
        let controller =
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, below_minimum).unwrap();
        assert_eq!(controller.distance(), below_minimum.min_distance);

        let above_maximum = ThirdPersonCameraConfig {
            initial_distance: 20.0,
            ..ThirdPersonCameraConfig::default()
        };
        let controller =
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, above_maximum).unwrap();
        assert_eq!(controller.distance(), above_maximum.max_distance);
    }

    #[test]
    fn wraps_camera_validation_errors() {
        assert_eq!(
            ThirdPersonCameraController::new([f32::NAN, 0.0, 0.0], 1.0).unwrap_err(),
            ThirdPersonCameraError::Camera(zyne_math::CameraError::NonFiniteParameter)
        );
        assert_eq!(
            ThirdPersonCameraController::new([0.0; 3], 0.0).unwrap_err(),
            ThirdPersonCameraError::Camera(zyne_math::CameraError::InvalidAspectRatio)
        );

        let invalid_clip_planes = ThirdPersonCameraConfig {
            near: 10.0,
            far: 1.0,
            ..ThirdPersonCameraConfig::default()
        };
        assert_eq!(
            ThirdPersonCameraController::with_config([0.0; 3], 1.0, invalid_clip_planes)
                .unwrap_err(),
            ThirdPersonCameraError::Camera(zyne_math::CameraError::InvalidClipPlanes)
        );
    }
}
