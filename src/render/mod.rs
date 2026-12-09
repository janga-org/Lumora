//! Rendering back ends.

use crate::font::Fonts;
use crate::scene::Frame;

pub mod cpu;
pub mod gpu;

pub trait Renderer {
    fn resize(&mut self, w: u32, h: u32);
    fn render(&mut self, frame: &Frame, fonts: &mut Fonts);
    fn name(&self) -> &'static str;
}

/// Pick a renderer: "gpu", "cpu" or "auto" (GPU, falling back to CPU when
/// no hardware adapter is available).
pub fn create(window: std::sync::Arc<winit::window::Window>, mode: &str) -> Result<Box<dyn Renderer>, String> {
    let mode = std::env::var("LUMORA_RENDERER").unwrap_or_else(|_| mode.to_string());
    if mode != "cpu" {
        match gpu::GpuRenderer::new(window.clone(), mode == "gpu") {
            Ok(r) => return Ok(Box::new(r)),
            Err(e) if mode == "gpu" => return Err(format!("GPU renderer unavailable: {}", e)),
            Err(e) => log::warn!("GPU renderer unavailable ({}), using CPU renderer", e),
        }
    }
    Ok(Box::new(cpu::CpuRenderer::new(window)?))
}
