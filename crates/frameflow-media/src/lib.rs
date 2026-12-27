//! Media rendering, audio timeline assembly and cover generation for FrameFlow.
//!
//! The crate is deliberately self-contained:
//! * every video frame is painted on a `tiny-skia` pixmap (gradients, rounded
//!   labels, progress rails, generated light decoration) and rasterized with
//!   `fontdue`; raw RGBA frames are streamed to an `ffmpeg` child process;
//! * `ffmpeg` handles encoding, audio mixing, PCM normalization and cut inspection,
//!   never for drawing text or compositing overlays;
//! * the public surface is [`MediaEngine`], [`RenderVideoJob`],
//!   [`RenderReport`], [`AssetMetadata`] and [`write_srt`].

mod color;
mod cover;
mod engine;
mod gfx;
mod render;
mod srt;
mod text;
mod theme;

pub use engine::{AssetMetadata, MediaEngine, RenderReport, RenderVideoJob};
pub use srt::write_srt;

/// Use exactly the renderer's font parser, face selection and CJK fallback.
pub fn validate_fonts(video: &frameflow_core::config::VideoConfig) -> frameflow_core::Result<()> {
    text::TextEngine::load(video).map(|_| ())
}
