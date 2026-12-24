//! Draws to memory instead of a window, for the home screen. It takes the GPU: Rune's software
//! painter has neither the sky's shader nor tilted handwriting.

use rune::Runtime;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};

pub struct Painter {
    gpu: Gpu,
    renderer: Renderer,
}

impl Painter {
    pub fn new() -> Result<Painter, String> {
        let gpu = Gpu::try_new(Gpu::instance(), None)?;
        let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT)?;
        // There is no next frame for a shader to turn up in.
        renderer.set_sync_element_shaders(true);
        Ok(Painter { gpu, renderer })
    }

    /// Tells the text of `runtime` which ways of drawing letters there are. Call it before the first
    /// frame: on Android the shader for tilted letters is not there yet for the first picture, and
    /// without this they come out as pieces of other letters.
    pub fn attach<S: 'static>(&self, runtime: &mut Runtime<S>) {
        self.renderer.attach_text(&mut runtime.text.atlas);
    }

    /// The pixels of what `runtime` shows now, four bytes each: red, green, blue and alpha, with the
    /// colours already multiplied by the alpha.
    pub fn paint<S: 'static>(&mut self, runtime: &mut Runtime<S>, [width, height]: [u32; 2]) -> Vec<u8> {
        let target = Offscreen::new(&self.gpu.device, width, height);
        self.renderer.render_runtime_to_offscreen(&self.gpu.device, &self.gpu.queue, &target, runtime);
        target.read(&self.gpu.device)
    }
}

/// Puts a soft shadow under everything that was painted, or a pale glow if it is to be read on
/// something light. For what has no background of its own.
pub fn shade(pixels: &mut [u8], [width, height]: [u32; 2], scale: f32, on_light: bool) {
    let (width, height) = (width as usize, height as usize);
    let mut alpha: Vec<u8> = pixels.iter().skip(3).step_by(4).copied().collect();
    let reach = (2.5 * scale).round() as usize;
    // Twice each way comes close to a round blur.
    for _ in 0..2 {
        blur(&mut alpha, reach, height, |line, i| line * width + i, width);
        blur(&mut alpha, reach, width, |line, i| i * width + line, height);
    }
    let shade = if on_light { 255.0 } else { 0.0 };
    let strength = if on_light { 0.75 } else { 0.6 };
    for (pixel, under) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(alpha) {
        let left = 1.0 - f32::from(pixel[3]) / 255.0;
        let under = (f32::from(under) / 255.0 * 1.6).min(1.0) * strength * left;
        for channel in &mut pixel[..3] {
            *channel = (f32::from(*channel) + shade * under).min(255.0) as u8;
        }
        pixel[3] = (f32::from(pixel[3]) + 255.0 * under).min(255.0) as u8;
    }
}

/// Averages each value with those up to `reach` before and after it, along each of the `lines`. `at`
/// says where a value is, by its line and its number in it.
fn blur(values: &mut [u8], reach: usize, lines: usize, at: impl Fn(usize, usize) -> usize, length: usize) {
    let mut old = vec![0; length];
    let span = (2 * reach + 1) as u32;
    for line in 0..lines {
        for (i, value) in old.iter_mut().enumerate() {
            *value = u32::from(values[at(line, i)]);
        }
        let mut sum: u32 = old.iter().take(reach).sum();
        for i in 0..length {
            sum += old.get(i + reach).copied().unwrap_or(0);
            values[at(line, i)] = (sum / span) as u8;
            sum -= if i >= reach { old[i - reach] } else { 0 };
        }
    }
}
