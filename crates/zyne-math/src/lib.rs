//! Math types and conventions used by ZYNE.

mod aabb;
mod camera;
mod transform;

pub use aabb::{Aabb3, Aabb3Error};
pub use camera::{Camera3d, CameraError};
pub use transform::{Transform3d, TransformError};

/// World-space distance in engine units.
pub type WorldUnit = f32;
