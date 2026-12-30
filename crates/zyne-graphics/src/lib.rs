//! Rendering API and GPU implementation.
//! The renderer consumes extracted scene data; it does not own gameplay or ECS policy.

mod bloom;
mod bloom_pipeline;
mod context;
mod error;
mod headless;
mod lighting;
mod material;
mod mesh;
mod particles;
mod pipeline;
mod presentation;
mod skinning;
mod texture;

pub use bloom::{
    BloomSettings, BloomSettingsError, MAX_BLOOM_INTENSITY, MAX_BLOOM_THRESHOLD,
    MIN_BLOOM_INTENSITY, MIN_BLOOM_THRESHOLD, half_resolution_extent,
};
pub use context::GraphicsContext;
pub use error::GraphicsError;
pub use headless::HeadlessGraphicsContext;
pub use lighting::{
    DirectionalLightData, LightingData, MAX_DIRECTIONAL_LIGHTS, MAX_POINT_LIGHTS, MAX_SPOT_LIGHTS,
    PointLightData, SpotLightData,
};
pub use material::MaterialData;
pub use mesh::{GpuMaterial, GpuMesh, MeshData, MeshError, MeshRenderBatch, MeshVertex};
pub use particles::{ParticleRenderInstance, ParticleSpriteRegion, TexturedParticleRenderInstance};
pub use skinning::{JointPalette, JointPaletteError, MAX_JOINT_PALETTE_JOINTS};
pub use texture::{GpuTexture, TextureColorSpace};

/// Result of attempting to render one window frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// A frame was acquired, submitted, and presented.
    Presented,
    /// The surface was suspended or temporarily unavailable.
    Skipped,
}
