use rune::Runtime;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};

pub struct Painter {
    gpu_as_software_has_no_shaders_and_no_tilted_text: Gpu,
    renderer: Renderer,
}

impl Painter {
    pub fn new() -> Result<Painter, String> {
        let gpu = Gpu::try_new(Gpu::instance(), None)?;
        let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT)?;
        let the_first_frame_is_the_last = true;
        renderer.set_sync_element_shaders(the_first_frame_is_the_last);
        Ok(Painter { gpu_as_software_has_no_shaders_and_no_tilted_text: gpu, renderer })
    }

    pub fn tell_text_which_glyph_shaders_exist<S: 'static>(&self, runtime: &mut Runtime<S>) {
        self.renderer.attach_text(&mut runtime.text.atlas);
    }

    pub fn paint_premultiplied_rgba<S: 'static>(
        &mut self,
        runtime: &mut Runtime<S>,
        [width, height]: [u32; 2],
    ) -> Vec<u8> {
        let target = Offscreen::new(&self.gpu_as_software_has_no_shaders_and_no_tilted_text.device, width, height);
        self.renderer.render_runtime_to_offscreen(
            &self.gpu_as_software_has_no_shaders_and_no_tilted_text.device,
            &self.gpu_as_software_has_no_shaders_and_no_tilted_text.queue,
            &target,
            runtime,
        );
        target.read(&self.gpu_as_software_has_no_shaders_and_no_tilted_text.device)
    }
}

pub fn shade_what_has_no_background(
    premultiplied_rgba: &mut [u8],
    [width, height]: [u32; 2],
    scale: f32,
    on_light: bool,
) {
    let (width, height) = (width as usize, height as usize);
    let mut alpha: Vec<u8> = premultiplied_rgba.iter().skip(3).step_by(4).copied().collect();
    const REACH_IN_POINTS: f32 = 2.5;
    const PASSES_THAT_LOOK_ROUND: usize = 2;
    let reach = (REACH_IN_POINTS * scale).round() as usize;
    for _ in 0..PASSES_THAT_LOOK_ROUND {
        blur(&mut alpha, reach, height, |line, i| line * width + i, width);
        blur(&mut alpha, reach, width, |line, i| i * width + line, height);
    }
    let (white_glow, black_shadow) = ((255.0, 0.75), (0.0, 0.6));
    let (shade, strength) = if on_light { white_glow } else { black_shadow };
    for (pixel, under) in premultiplied_rgba.as_chunks_mut::<4>().0.iter_mut().zip(alpha) {
        let left = 1.0 - f32::from(pixel[3]) / 255.0;
        let under = (f32::from(under) / 255.0 * 1.6).min(1.0) * strength * left;
        for channel in &mut pixel[..3] {
            *channel = (f32::from(*channel) + shade * under).min(255.0) as u8;
        }
        pixel[3] = (f32::from(pixel[3]) + 255.0 * under).min(255.0) as u8;
    }
}

fn blur(values: &mut [u8], reach: usize, lines: usize, index_of: impl Fn(usize, usize) -> usize, length: usize) {
    let mut old = vec![0; length];
    let span = (2 * reach + 1) as u32;
    for line in 0..lines {
        for (i, value) in old.iter_mut().enumerate() {
            *value = u32::from(values[index_of(line, i)]);
        }
        let mut sum: u32 = old.iter().take(reach).sum();
        for i in 0..length {
            sum += old.get(i + reach).copied().unwrap_or(0);
            values[index_of(line, i)] = (sum / span) as u8;
            sum -= if i >= reach { old[i - reach] } else { 0 };
        }
    }
}
