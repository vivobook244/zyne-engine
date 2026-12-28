use std::{error::Error, fmt};

/// Errors produced while initializing and using the graphics device and surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphicsError {
    /// The native window could not be converted into a graphics surface.
    SurfaceCreation(String),
    /// No adapter could render to the requested window surface.
    AdapterRequest(String),
    /// The selected adapter could not provide a logical device and queue.
    DeviceRequest(String),
    /// The selected adapter cannot render to and sample an RGBA16-float HDR target.
    HdrFormatUnsupported,
    /// The surface did not expose a usable color format.
    NoSurfaceFormats,
    /// The surface did not expose a usable presentation mode.
    NoPresentModes,
    /// The surface did not expose a usable alpha mode.
    NoAlphaModes,
    /// The native window currently has no drawable physical area.
    ZeroSizedSurface,
    /// Surface frame acquisition failed after the recovery retry.
    SurfaceAcquisition(String),
    /// The GPU ran out of memory while acquiring a surface frame.
    SurfaceOutOfMemory,
    /// Presentation exposure is non-finite or outside the supported EV range.
    InvalidExposure,
    /// Scene instance count exceeds the supported GPU buffer or draw range.
    TooManyInstances,
    /// Particle input contains non-finite values or an invalid size/color.
    InvalidParticleInstance,
    /// Particle count exceeds the supported GPU buffer or draw range.
    TooManyParticles,
    /// Particle sprite UV bounds are non-finite, out of range, or empty.
    InvalidParticleSpriteRegion,
    /// A mesh vertex or index buffer exceeds the device's supported size.
    MeshBufferTooLarge,
    /// Texture dimensions are zero or exceed the device's 2D texture limit.
    InvalidTextureDimensions {
        width: u32,
        height: u32,
        maximum: u32,
    },
    /// The supplied RGBA8 pixel payload has an invalid byte length.
    InvalidTextureDataLength { expected: usize, actual: usize },
    /// The requested texture format is not supported for sampled RGBA8 uploads.
    UnsupportedTextureFormat,
}

impl fmt::Display for GraphicsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SurfaceCreation(message) => {
                write!(formatter, "failed to create graphics surface: {message}")
            }
            Self::AdapterRequest(message) => {
                write!(
                    formatter,
                    "failed to request a compatible GPU adapter: {message}"
                )
            }
            Self::DeviceRequest(message) => {
                write!(
                    formatter,
                    "failed to create GPU device and queue: {message}"
                )
            }
            Self::HdrFormatUnsupported => formatter.write_str(
                "the selected GPU adapter does not support the required RGBA16-float HDR target usages",
            ),
            Self::NoSurfaceFormats => {
                formatter.write_str("the window surface exposes no supported color formats")
            }
            Self::NoPresentModes => {
                formatter.write_str("the window surface exposes no presentation modes")
            }
            Self::NoAlphaModes => formatter.write_str("the window surface exposes no alpha modes"),
            Self::ZeroSizedSurface => {
                formatter.write_str("cannot configure a graphics surface with zero dimensions")
            }
            Self::SurfaceAcquisition(message) => {
                write!(formatter, "failed to acquire a surface frame: {message}")
            }
            Self::SurfaceOutOfMemory => {
                formatter.write_str("GPU ran out of memory while acquiring a surface frame")
            }
            Self::InvalidExposure => formatter.write_str(
                "presentation exposure must be finite and between -16 and +16 EV",
            ),
            Self::TooManyInstances => {
                formatter.write_str("scene contains too many render instances for this GPU")
            }
            Self::InvalidParticleInstance => {
                formatter.write_str("particle center, size, or linear RGBA color is invalid")
            }
            Self::TooManyParticles => {
                formatter.write_str("particle batch exceeds the supported GPU buffer or draw range")
            }
            Self::InvalidParticleSpriteRegion => formatter.write_str(
                "particle sprite UV bounds must form a finite, non-empty rectangle within zero and one",
            ),
            Self::MeshBufferTooLarge => {
                formatter.write_str("mesh buffers exceed the supported GPU buffer size")
            }
            Self::InvalidTextureDimensions { width, height, maximum } => write!(
                formatter,
                "texture dimensions {width}x{height} are invalid or exceed the device limit {maximum}"
            ),
            Self::InvalidTextureDataLength { expected, actual } => write!(
                formatter,
                "texture contains {actual} pixel bytes, expected {expected} for RGBA8"
            ),
            Self::UnsupportedTextureFormat => formatter.write_str(
                "sampled texture uploads support only Rgba8Unorm and Rgba8UnormSrgb"
            ),
        }
    }
}

impl Error for GraphicsError {}
