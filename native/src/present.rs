use eframe::{egui, egui_wgpu};
use wgpu as w;

pub struct Presenter {
    pipeline: w::RenderPipeline,
    sampler: w::Sampler,
    queue: w::Queue,
    lut: Option<(u64, w::TextureView)>,
}

impl Presenter {
    pub fn new(state: &egui_wgpu::RenderState) -> Self {
        let device = &state.device;
        let shader = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Viewport checker and linear artwork"),
            source: w::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("Direct artwork viewport"),
            layout: None,
            vertex: w::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[Some(w::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: w::VertexStepMode::Vertex,
                    attributes: &w::vertex_attr_array![0=>Float32x2, 1=>Float32x2],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(w::FragmentState {
                module: &shader,
                entry_point: Some(if state.target_format.is_srgb() {
                    "linear_target"
                } else {
                    "gamma_target"
                }),
                targets: &[Some(w::ColorTargetState {
                    format: state.target_format,
                    blend: None,
                    write_mask: w::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            sampler,
            queue: state.queue.clone(),
            lut: None,
        }
    }
    pub fn bind(
        &mut self,
        device: &w::Device,
        texture: &w::TextureView,
        color: &crate::color::View,
    ) -> w::BindGroup {
        if self.lut.as_ref().is_none_or(|e| e.0 != color.epoch) {
            let n = if color.cube.is_empty() { 1 } else { 33 };
            let size = w::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: n,
            };
            let lut = device.create_texture(&w::TextureDescriptor {
                label: Some("Working RGB to monitor"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D3,
                format: w::TextureFormat::Rgba8UnormSrgb,
                usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            if n > 1 {
                self.queue.write_texture(
                    lut.as_image_copy(),
                    &color.cube,
                    w::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(n * 4),
                        rows_per_image: Some(n),
                    },
                    size,
                );
            }
            self.lut = Some((color.epoch, lut.create_view(&Default::default())));
        }
        device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Presented linear artwork"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 2,
                    resource: w::BindingResource::TextureView(&self.lut.as_ref().unwrap().1),
                },
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(texture),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
    pub fn paint(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        bind: &w::BindGroup,
        vertices: &w::Buffer,
    ) {
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Draw {
                pipeline: self.pipeline.clone(),
                bind: bind.clone(),
                vertices: vertices.clone(),
            },
        ));
    }
}
pub fn quad(device: &w::Device, rect: egui::Rect, points: [egui::Pos2; 4]) -> w::Buffer {
    use w::util::DeviceExt;
    let mut data = Vec::with_capacity(96);
    for i in [0, 1, 2, 2, 3, 0] {
        let p = points[i];
        let t = (p - rect.center()) / rect.size();
        for f in [
            2. * t.x,
            -2. * t.y,
            if i == 1 || i == 2 { 1. } else { 0. },
            if i >= 2 { 1. } else { 0. },
        ] {
            data.extend(f.to_le_bytes())
        }
    }
    device.create_buffer_init(&w::util::BufferInitDescriptor {
        label: Some("Canvas quad"),
        contents: &data,
        usage: w::BufferUsages::VERTEX,
    })
}
struct Draw {
    vertices: w::Buffer,
    pipeline: w::RenderPipeline,
    bind: w::BindGroup,
}
impl egui_wgpu::CallbackTrait for Draw {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..6, 0..1);
    }
}

pub async fn setup(backend: w::Backends) -> Result<egui_wgpu::WgpuSetupExisting, String> {
    let instance = w::Instance::new(w::InstanceDescriptor {
        backends: backend,
        ..w::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = instance
        .enumerate_adapters(backend)
        .await
        .into_iter()
        .filter(|a| {
            matches!(
                a.get_info().device_type,
                w::DeviceType::DiscreteGpu | w::DeviceType::IntegratedGpu
            )
        })
        .max_by_key(|a| a.get_info().device_type == w::DeviceType::DiscreteGpu)
        .ok_or_else(|| format!("No hardware adapter for {backend:?}"))?;
    // Metal on iPad can expose 15 inter-stage variables. The painting shaders
    // only need a few. Request a supported limit before starting the event loop.
    #[cfg(target_os = "ios")]
    let limits = w::Limits {
        max_inter_stage_shader_variables: adapter
            .limits()
            .max_inter_stage_shader_variables
            .min(w::Limits::default().max_inter_stage_shader_variables),
        ..Default::default()
    };
    let (device, queue) = adapter
        .request_device(&w::DeviceDescriptor {
            label: Some("ProWiggly viewport"),
            #[cfg(target_os = "ios")]
            required_limits: limits,
            required_features: adapter.features() & w::Features::TIMESTAMP_QUERY,
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok(egui_wgpu::WgpuSetupExisting {
        instance,
        adapter,
        device,
        queue,
    })
}
