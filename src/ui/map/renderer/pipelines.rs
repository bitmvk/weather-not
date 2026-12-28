use crate::ui::app::State;
use rune::compose::Frame;
use rune::gpu::{
    BindGroupLayout, BlendState, ColorTargetState, ColorWrites, Device, FragmentState, PipelineCache,
    PipelineLayoutDescriptor, PrimitiveState, PrimitiveTopology, RenderPipeline, RenderPipelineDescriptor,
    ShaderModuleDescriptor, ShaderSource, TextureFormat, VertexAttribute, VertexBufferLayout, VertexFormat,
    VertexState, VertexStepMode,
};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const BYTES_OF_A_SLOT: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Work {
    Facts,
    Streaks,
    Lens { address_of_its_source: usize, layout_of_its_parameters: usize },
}

pub struct Recipe {
    pub wgsl: String,
    pub vertex: &'static str,
    pub fragment: &'static str,
    pub floats_of_an_instance: &'static [VertexFormat],
    pub targets: Vec<TextureFormat>,
    pub reads: BindGroupLayout,
}

impl Recipe {
    fn build(&self, device: &Device, cache: Option<&PipelineCache>) -> RenderPipeline {
        rune::gpu::register_wgsl_compiler();
        let wgsl = include_str!("slot.wgsl").to_owned() + &self.wgsl;
        let module = &device.create_shader_module(ShaderModuleDescriptor {
            label: Some(self.fragment),
            source: ShaderSource::Wgsl(wgsl.into()),
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&self.reads)],
            immediate_size: BYTES_OF_A_SLOT,
        });
        let mut offset = 0;
        let attributes: Vec<VertexAttribute> = (0..)
            .zip(self.floats_of_an_instance)
            .map(|(shader_location, &format)| {
                let attribute = VertexAttribute { format, offset, shader_location };
                offset += format.size();
                attribute
            })
            .collect();
        let instances =
            VertexBufferLayout { array_stride: offset, step_mode: VertexStepMode::Instance, attributes: &attributes };
        let buffers = [(!attributes.is_empty()).then_some(instances)];
        let target = |&format: &TextureFormat| {
            let blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL })
        };
        let targets: Vec<Option<ColorTargetState>> = self.targets.iter().map(target).collect();
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(self.fragment),
            layout: Some(&layout),
            vertex: VertexState {
                module,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: if attributes.is_empty() { &[] } else { &buffers },
            },
            fragment: Some(FragmentState {
                module,
                entry_point: Some(self.fragment),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: PrimitiveState { topology: PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache,
        })
    }
}

type Built = ((Work, TextureFormat), RenderPipeline);

pub struct Pipelines {
    ready: HashMap<(Work, TextureFormat), Option<RenderPipeline>>,
    finished: Receiver<Built>,
    workers: Sender<Built>,
}

impl Pipelines {
    pub fn new() -> Pipelines {
        let (workers, finished) = channel();
        Pipelines { ready: HashMap::new(), finished, workers }
    }

    pub fn are_being_built(&self) -> bool {
        self.ready.values().any(Option::is_none)
    }

    pub fn take_in_what_is_finished(&mut self, frame: &Frame<'_, State>) {
        for (key, pipeline) in self.finished.try_iter() {
            self.ready.insert(key, Some(pipeline));
            frame.note_pipeline_compiled();
        }
    }

    pub fn get(
        &mut self,
        work: Work,
        frame: &Frame<'_, State>,
        recipe: impl FnOnce() -> Recipe,
    ) -> Option<RenderPipeline> {
        let key = (work, frame.format);
        self.ready.entry(key).or_insert_with(|| {
            let (recipe, cache) = (recipe(), frame.pipeline_cache());
            let Some(gpu) = frame.gpu_handle().filter(|_| !rune::is_headless()) else {
                return Some(recipe.build(frame.device, cache.as_ref()));
            };
            let workers = self.workers.clone();
            std::thread::spawn(move || {
                if let Some(pipeline) = gpu.with(|device, _| recipe.build(device, cache.as_ref())) {
                    workers.send((key, pipeline)).ok();
                }
            });
            None
        });
        self.ready[&key].clone()
    }
}
