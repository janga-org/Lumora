//! Rendering back ends.

use crate::font::Fonts;
use crate::scene::Frame;

pub mod cpu;
pub mod gpu;

pub trait Renderer {
    fn resize(&mut self, w: u32, h: u32);
    fn render(&mut self, frame: &Frame, fonts: &mut Fonts);
    fn name(&self) -> &'static str;
    /// Description for the About window (e.g. "GPU · Metal · Apple M2").
    fn info(&self) -> String {
        self.name().to_uppercase()
    }
}

#[cfg(all(target_os = "linux", target_arch = "riscv64"))]
fn gpu_block_reason() -> Option<&'static str> {
    let model = std::fs::read_to_string("/proc/device-tree/model").ok()?;
    let model = model.to_ascii_lowercase();
    // The board's vendor PowerVR stack can segfault while probing surface support.
    (model.contains("orangepi-rv2") || model.contains("orange pi rv2"))
        .then_some("the Orange Pi RV2 graphics driver is unstable during GPU initialization")
}

#[cfg(not(all(target_os = "linux", target_arch = "riscv64")))]
fn gpu_block_reason() -> Option<&'static str> {
    None
}

/// Pick a renderer: "gpu", "cpu" or "auto" (GPU, falling back to CPU when
/// no hardware adapter is available).
pub fn create(window: std::sync::Arc<winit::window::Window>, mode: &str) -> Result<Box<dyn Renderer>, String> {
    let mode = std::env::var("LUMORA_RENDERER").unwrap_or_else(|_| mode.to_string());
    if mode != "cpu" {
        let gpu = match gpu_block_reason() {
            Some(reason) => Err(reason.into()),
            None => gpu::GpuRenderer::new(window.clone(), mode == "gpu"),
        };
        match gpu {
            Ok(r) => return Ok(Box::new(r)),
            Err(e) if mode == "gpu" => return Err(format!("GPU renderer unavailable: {}", e)),
            Err(e) => log::warn!("GPU renderer unavailable ({}), using CPU renderer", e),
        }
    }
    Ok(Box::new(cpu::CpuRenderer::new(window)?))
}
