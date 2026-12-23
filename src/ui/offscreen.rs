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
