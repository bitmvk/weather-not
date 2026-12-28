mod pipelines;
mod sight;

use crate::map::{Between, PaintedGround, Texels};
use crate::ui::app::State;
use crate::ui::map::camera::Place;
use crate::ui::shader::MOST_PARAMETERS;
use pipelines::{BYTES_OF_A_SLOT, Pipelines, Recipe, Work};
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::gpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingResource, BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferUsages, Color, Device, Extent3d,
    Features, FilterMode, LoadOp, Operations, Origin3d, Queue, RenderPass, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, StoreOp,
    TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages, TextureView, TextureViewDimension, VertexFormat,
};
use rune::render::EffectSite;
use sight::{PlacedPrint, Sharpness, Sight, Wind};
use std::collections::HashMap;

pub const SLOT_OF_THE_GROUND: u32 = 1;
pub const SLOT_OF_THE_WIND: u32 = 2;

const TEXTURES_OF_A_SQUARE: u32 = 2;
const TEXTURES_OF_A_LENS: u32 = 8;
const FORMAT_OF_TEXELS: TextureFormat = TextureFormat::Rgba8Unorm;
const CORNERS_OF_A_QUAD: std::ops::Range<u32> = 0..4;
const BYTES_OF_A_FLOAT: u64 = size_of::<f32>() as u64;

const PLACE_AND_OPACITY: &[VertexFormat] = &[VertexFormat::Float32x2, VertexFormat::Float32x2, VertexFormat::Float32];
const ENDS_WIDTH_AND_STRENGTH: &[VertexFormat] =
    &[VertexFormat::Float32x2, VertexFormat::Float32x2, VertexFormat::Float32, VertexFormat::Float32];

#[derive(Default)]
pub struct MapRenderer {
    engine: Option<Engine>,
    has_drawn_a_map: bool,
}

impl Compositor<State> for MapRenderer {
    fn features(&self) -> Features {
        Features::IMMEDIATES
    }

    fn render(&mut self, frame: &mut Frame<'_, State>) {
        let slot = frame.effect_slot(SLOT_OF_THE_GROUND).map(|slot| slot.scale);
        let sight = slot.and_then(|pixels_to_a_point| {
            Some((Sight::of(&frame.rt.state.map, frame.rt.state.now)?, pixels_to_a_point))
        });
        self.has_drawn_a_map = sight.is_some();
        let Some((sight, pixels_to_a_point)) = sight else {
            self.engine.iter_mut().for_each(Engine::forget_every_print);
            return frame.draw_ui();
        };
        let key = frame.device_key();
        self.engine.take_if(|engine| engine.key != key);
        let engine = self.engine.get_or_insert_with(|| Engine::new(key, frame.device));
        let ready = engine.get_ready(frame, &sight, pixels_to_a_point);
        let clear = frame.rt.clear_color();
        let format = frame.format;
        frame.prepare_ui();
        frame.ui.draw_with(frame.encoder, frame.target, clear, &mut |pass, site| {
            let slot = Slot::at(site);
            assert_eq!(site.format, format, "the map lies on the window itself");
            assert!(site.srgb_blend, "colours are mixed as they are written");
            match site.mark {
                SLOT_OF_THE_GROUND => ready.draw_the_ground(pass, slot),
                SLOT_OF_THE_WIND => ready.draw_the_wind(pass, slot),
                _ => {}
            }
        });
    }

    fn animating(&self) -> bool {
        self.has_drawn_a_map && self.engine.as_ref().is_some_and(|engine| engine.pipelines.are_being_built())
    }

    fn draws_own(&self) -> bool {
        self.has_drawn_a_map
    }

    fn release_gpu(&mut self) {
        self.engine = None;
    }
}

#[derive(Clone, Copy)]
struct Slot {
    corner: [f32; 2],
    size_of_the_target: [f32; 2],
    pixels_to_a_point: f32,
}

impl Slot {
    fn at(site: &EffectSite) -> Slot {
        let [x, y, ..] = site.instance.rect;
        Slot {
            corner: [x - site.origin[0], y - site.origin[1]],
            size_of_the_target: site.size.map(|v| v as f32),
            pixels_to_a_point: site.scale,
        }
    }

    fn hand_to(self, pass: &mut RenderPass<'_>) {
        const UNTIL_IT_ENDS_ON_A_WHOLE_PAIR: f32 = 0.0;
        let Slot { corner: [x, y], size_of_the_target: [width, height], pixels_to_a_point } = self;
        let bytes = bytes_of([x, y, width, height, pixels_to_a_point, UNTIL_IT_ENDS_ON_A_WHOLE_PAIR]);
        assert_eq!(bytes.len(), BYTES_OF_A_SLOT as usize, "a slot in its shader");
        pass.set_immediates(0, &bytes);
    }
}

fn bytes_of(floats: impl IntoIterator<Item = f32>) -> Vec<u8> {
    floats.into_iter().flat_map(f32::to_ne_bytes).collect()
}

struct Quads {
    pipeline: RenderPipeline,
    floats: Buffer,
}

impl Quads {
    fn begin(&self, pass: &mut RenderPass<'_>, slot: Slot) {
        pass.set_pipeline(&self.pipeline);
        slot.hand_to(pass);
        pass.set_vertex_buffer(0, self.floats.slice(..));
    }
}

struct Squares {
    quads: Quads,
    textures_from_the_lowest: Vec<BindGroup>,
}

impl Squares {
    fn draw(&self, pass: &mut RenderPass<'_>, slot: Slot) {
        self.quads.begin(pass, slot);
        for (i, textures) in (0..).zip(&self.textures_from_the_lowest) {
            pass.set_bind_group(0, textures, &[]);
            pass.draw(CORNERS_OF_A_QUAD, i..i + 1);
        }
    }
}

struct Ground {
    pipeline: RenderPipeline,
    reads: BindGroup,
}

struct Streaks {
    quads: Quads,
    air: BindGroup,
    count: u32,
}

struct Ready {
    ground: Option<Ground>,
    streaks: Option<Streaks>,
}

impl Ready {
    fn draw_the_ground(&self, pass: &mut RenderPass<'_>, slot: Slot) {
        if let Some(Ground { pipeline, reads }) = &self.ground {
            pass.set_pipeline(pipeline);
            slot.hand_to(pass);
            pass.set_bind_group(0, reads, &[]);
            pass.draw(CORNERS_OF_A_QUAD, 0..1);
        }
    }

    fn draw_the_wind(&self, pass: &mut RenderPass<'_>, slot: Slot) {
        if let Some(Streaks { quads, air, count }) = &self.streaks {
            quads.begin(pass, slot);
            pass.set_bind_group(0, air, &[]);
            pass.draw(CORNERS_OF_A_QUAD, 0..*count);
        }
    }
}

struct Facts {
    size: [u32; 2],
    land_and_lines: [TextureView; 2],
}

impl Facts {
    fn new(device: &Device, size: [u32; 2]) -> Facts {
        let sheet = || {
            let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
            texture(device, size, usage).create_view(&Default::default())
        };
        Facts { size, land_and_lines: [sheet(), sheet()] }
    }
}

#[derive(Default)]
struct GrowingBuffer(Option<Buffer>);

impl GrowingBuffer {
    fn with(
        &mut self,
        frame: &mut Frame<'_, State>,
        usage: BufferUsages,
        floats: impl IntoIterator<Item = f32>,
    ) -> Buffer {
        let bytes = bytes_of(floats);
        let needed = (bytes.len() as u64).max(BYTES_OF_A_FLOAT);
        self.0.take_if(|buffer| buffer.size() < needed);
        let buffer = self.0.get_or_insert_with(|| {
            frame.device.create_buffer(&BufferDescriptor {
                label: None,
                size: needed.next_power_of_two(),
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        if !bytes.is_empty() {
            frame.write_buffer(buffer, 0, &bytes);
        }
        buffer.clone()
    }
}

struct Engine {
    key: DeviceKey,
    pipelines: Pipelines,
    layout_of_a_square: BindGroupLayout,
    layout_of_a_lens: BindGroupLayout,
    layout_of_the_air: BindGroupLayout,
    smoothly: Sampler,
    see_through: Texels,
    textures: HashMap<usize, (Texels, TextureView)>,
    squares: HashMap<usize, (PaintedGround, BindGroup)>,
    layouts_of_the_lens: Vec<Vec<(&'static str, usize)>>,
    facts: Option<Facts>,
    floats_of_the_squares: GrowingBuffer,
    floats_of_the_lens: GrowingBuffer,
    floats_of_the_streaks: GrowingBuffer,
    floats_of_the_air: GrowingBuffer,
}

impl Engine {
    fn new(key: DeviceKey, device: &Device) -> Engine {
        let smoothly = SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..SamplerDescriptor::default()
        };
        Engine {
            key,
            pipelines: Pipelines::new(),
            layout_of_a_square: layout(device, [sampler()].into_iter().chain(textures(TEXTURES_OF_A_SQUARE))),
            layout_of_a_lens: layout(device, [uniform(), sampler()].into_iter().chain(textures(TEXTURES_OF_A_LENS))),
            layout_of_the_air: layout(device, [uniform()].into_iter()),
            smoothly: device.create_sampler(&smoothly),
            see_through: Texels::see_through(),
            textures: HashMap::new(),
            squares: HashMap::new(),
            layouts_of_the_lens: Vec::new(),
            facts: None,
            floats_of_the_squares: GrowingBuffer::default(),
            floats_of_the_lens: GrowingBuffer::default(),
            floats_of_the_streaks: GrowingBuffer::default(),
            floats_of_the_air: GrowingBuffer::default(),
        }
    }

    fn forget_every_print(&mut self) {
        self.squares.clear();
        self.textures.clear();
        self.facts = None;
    }

    fn forget_prints_that_nobody_else_keeps(&mut self) {
        self.squares.retain(|_, (print, _)| print.ground.has_another_owner());
        self.textures.retain(|_, (texels, _)| texels.has_another_owner());
    }

    fn get_ready(&mut self, frame: &mut Frame<'_, State>, sight: &Sight, pixels_to_a_point: f32) -> Ready {
        self.pipelines.take_in_what_is_finished(frame);
        self.forget_prints_that_nobody_else_keeps();
        let ground = self.ground(frame, sight, pixels_to_a_point);
        Ready { ground, streaks: self.streaks(frame, &sight.wind, pixels_to_a_point) }
    }

    fn squares(&mut self, frame: &mut Frame<'_, State>, prints: &[PlacedPrint]) -> Option<Squares> {
        let pipeline = self.pipelines.get(Work::Facts, frame, || Recipe {
            wgsl: include_str!("squares.wgsl").into(),
            vertex: "corner_of_a_square",
            fragment: "facts",
            floats_of_an_instance: PLACE_AND_OPACITY,
            targets: vec![FORMAT_OF_TEXELS; TEXTURES_OF_A_SQUARE as usize],
            reads: self.layout_of_a_square.clone(),
        })?;
        let floats = prints.iter().flat_map(|PlacedPrint { place: Place { corner, size }, opacity, .. }| {
            [corner[0], corner[1], size[0], size[1], *opacity]
        });
        let floats = self.floats_of_the_squares.with(frame, BufferUsages::VERTEX, floats);
        let textures_from_the_lowest = prints.iter().map(|placed| self.textures_of(frame, &placed.print)).collect();
        Some(Squares { quads: Quads { pipeline, floats }, textures_from_the_lowest })
    }

    fn textures_of(&mut self, frame: &Frame<'_, State>, print: &PaintedGround) -> BindGroup {
        let (_, reads) = self.squares.entry(print.ground.address()).or_insert_with(|| {
            let lines = print.lines.as_ref().unwrap_or(&self.see_through);
            let [ground, lines] = [&print.ground, lines].map(|texels| upload(frame.device, frame.queue, texels));
            let smoothly = BindingResource::Sampler(&self.smoothly);
            let textures = [&ground, &lines].map(BindingResource::TextureView);
            let reads = bind(frame.device, &self.layout_of_a_square, [smoothly].into_iter().chain(textures));
            (print.clone(), reads)
        });
        reads.clone()
    }

    fn texture(&mut self, frame: &Frame<'_, State>, texels: Option<&Texels>) -> TextureView {
        let texels = texels.unwrap_or(&self.see_through).clone();
        let upload = || upload(frame.device, frame.queue, &texels);
        let (_, view) = self.textures.entry(texels.address()).or_insert_with(|| (texels.clone(), upload()));
        view.clone()
    }

    fn ground(&mut self, frame: &mut Frame<'_, State>, sight: &Sight, pixels_to_a_point: f32) -> Option<Ground> {
        let Sight { source, parameters, .. } = sight;
        let address_of_its_source = std::ptr::from_ref(*source) as usize;
        let layout_of_its_parameters = self.number_of_the_layout(parameters.layout());
        let lens = Work::Lens { address_of_its_source, layout_of_its_parameters };
        let pipeline = self.pipelines.get(lens, frame, || Recipe {
            wgsl: include_str!("../seen.wgsl").to_owned() + &parameters.wgsl_of(source),
            vertex: "over_the_whole_slot",
            fragment: "seen_through_the_lens",
            floats_of_an_instance: &[],
            targets: vec![frame.format],
            reads: self.layout_of_a_lens.clone(),
        });
        for texels in &sight.weather_that_shows_soon {
            self.texture(frame, Some(texels));
        }
        let squares = self.squares(frame, &sight.from_the_lowest);
        let (pipeline, squares) = pipeline.zip(squares)?;
        let [width, height] = sight.size;
        const UNTIL_IT_ENDS_ON_A_WHOLE_FOUR: f32 = 0.0;
        let floats: [f32; MOST_PARAMETERS] = parameters.now();
        let floats = floats.into_iter().chain([width, height, pixels_to_a_point, UNTIL_IT_ENDS_ON_A_WHOLE_FOUR]);
        let floats = self.floats_of_the_lens.with(frame, BufferUsages::UNIFORM, floats);
        let first_and_next = |weather: &'_ Option<Between<Texels>>| match weather {
            Some(Between { first, next, .. }) => [first, next].map(|texels| Some(texels.clone())),
            None => [None, None],
        };
        let weather = [&sight.weather_around_the_screen, &sight.weather_of_the_world].map(first_and_next);
        let its_own = sight.textures_of_its_own.clone().map_or([None, None], |its_own| its_own.map(Some));
        let others: Vec<TextureView> =
            weather.iter().chain([&its_own]).flatten().map(|texels| self.texture(frame, texels.as_ref())).collect();
        let sharpness = match sight.sharpness_of_the_ground {
            Sharpness::PixelsToAPoint(pixels) => pixels,
            Sharpness::AsTheScreen => pixels_to_a_point,
        };
        let facts = self.gather_facts(frame, &squares, sight.size, sharpness);
        let textures = facts.iter().chain(&others).map(BindingResource::TextureView);
        let reads = [floats.as_entire_binding(), BindingResource::Sampler(&self.smoothly)].into_iter().chain(textures);
        Some(Ground { pipeline, reads: bind(frame.device, &self.layout_of_a_lens, reads) })
    }

    fn number_of_the_layout(&mut self, layout: &[(&'static str, usize)]) -> usize {
        let known = self.layouts_of_the_lens.iter().position(|known| known == layout);
        known.unwrap_or_else(|| {
            self.layouts_of_the_lens.push(layout.to_vec());
            self.layouts_of_the_lens.len() - 1
        })
    }

    fn gather_facts(
        &mut self,
        frame: &mut Frame<'_, State>,
        squares: &Squares,
        size: [f32; 2],
        pixels_to_a_point: f32,
    ) -> [TextureView; 2] {
        let pixels = size.map(|v| (v * pixels_to_a_point).round().max(1.0) as u32);
        self.facts.take_if(|facts| facts.size != pixels);
        let facts = self.facts.get_or_insert_with(|| Facts::new(frame.device, pixels));
        let sheet = |view| {
            let ops = Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store };
            Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops })
        };
        let mut pass = frame.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("facts of the map"),
            color_attachments: &facts.land_and_lines.each_ref().map(sheet),
            ..Default::default()
        });
        let whole_target = Slot { corner: [0.0; 2], size_of_the_target: pixels.map(|v| v as f32), pixels_to_a_point };
        squares.draw(&mut pass, whole_target);
        facts.land_and_lines.clone()
    }

    fn streaks(&mut self, frame: &mut Frame<'_, State>, wind: &Wind, pixels_to_a_point: f32) -> Option<Streaks> {
        let count = wind.streaks.len() as u32;
        if count == 0 {
            return None;
        }
        let pipeline = self.pipelines.get(Work::Streaks, frame, || Recipe {
            wgsl: include_str!("streaks.wgsl").into(),
            vertex: "corner_of_a_streak",
            fragment: "ink_of_a_streak",
            floats_of_an_instance: ENDS_WIDTH_AND_STRENGTH,
            targets: vec![frame.format],
            reads: self.layout_of_the_air.clone(),
        })?;
        let floats = wind.streaks.iter().flat_map(|streak| {
            let ([x0, y0], [x1, y1]) = (streak.from, streak.to);
            [x0, y0, x1, y1, streak.points_wide_on_screen, streak.strength]
        });
        let floats = self.floats_of_the_streaks.with(frame, BufferUsages::VERTEX, floats);
        let ([dx, dy], [r, g, b]) = (wind.offset_of_the_page, wind.ink.0);
        const UNTIL_IT_ENDS_ON_A_WHOLE_FOUR: f32 = 0.0;
        let air = [dx, dy, wind.scale_of_the_page, pixels_to_a_point, r, g, b, UNTIL_IT_ENDS_ON_A_WHOLE_FOUR];
        let air = self.floats_of_the_air.with(frame, BufferUsages::UNIFORM, air);
        let air = bind(frame.device, &self.layout_of_the_air, [air.as_entire_binding()].into_iter());
        Some(Streaks { quads: Quads { pipeline, floats }, air, count })
    }
}

fn uniform() -> BindingType {
    BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}

fn sampler() -> BindingType {
    BindingType::Sampler(SamplerBindingType::Filtering)
}

fn textures(count: u32) -> impl Iterator<Item = BindingType> {
    (0..count).map(|_| BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    })
}

fn layout(device: &Device, bindings: impl Iterator<Item = BindingType>) -> BindGroupLayout {
    let visibility = ShaderStages::VERTEX | ShaderStages::FRAGMENT;
    let entry = |(binding, ty)| BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let entries: Vec<BindGroupLayoutEntry> = (0..).zip(bindings).map(entry).collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &entries })
}

fn bind<'a>(
    device: &Device,
    layout: &BindGroupLayout,
    resources: impl Iterator<Item = BindingResource<'a>>,
) -> BindGroup {
    let entries: Vec<BindGroupEntry> =
        (0..).zip(resources).map(|(binding, resource)| BindGroupEntry { binding, resource }).collect();
    device.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &entries })
}

fn extent([width, height]: [u32; 2]) -> Extent3d {
    Extent3d { width, height, depth_or_array_layers: 1 }
}

fn texture(device: &Device, size: [u32; 2], usage: TextureUsages) -> rune::gpu::Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT_OF_TEXELS,
        usage,
        view_formats: &[],
    })
}

fn upload(device: &Device, queue: &Queue, texels: &Texels) -> TextureView {
    let [width, height] = texels.size();
    let texture = texture(device, [width, height], TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
    queue.write_texture(
        TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
        texels.rgba(),
        TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: Some(height) },
        extent([width, height]),
    );
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests;
