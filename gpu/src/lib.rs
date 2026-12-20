use bytemuck::{Pod, Zeroable};
use prowiggly_engine::{Dab, Document, FrameSample, Layer, TILE, srgb};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::Instant,
};
use wgpu::{self as w, util::DeviceExt};

mod damage;
use damage::{Rect, Scene};

pub type GpuResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const FORMAT: w::TextureFormat = w::TextureFormat::Rgba8Unorm;
const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
const MAX_FRAME_TILES: usize = 768;
const MAX_FRAME_DABS: usize = 262_144;
const DEFAULT_TILE_LIMIT: usize = 384;
type TileKey = (u64, u32, u32);

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub cpu_submit_ms: f64,
    pub cpu_complete_ms: f64,
    pub gpu_ms: Option<f64>,
    pub uploaded_tile_bytes: u64,
    pub uploaded_vertex_bytes: u64,
    pub readback_bytes: u64,
    pub resident_tiles: usize,
    pub visible_tiles: usize,
    pub evictions: usize,
    pub gpu_bytes_estimate: u64,
    pub dirty_pixels: u64,
}

pub struct Gpu {
    pub info: w::AdapterInfo,
    pub limits: w::Limits,
    pub available_features: w::Features,
    pub enabled_features: w::Features,
    pub downlevel: w::DownlevelCapabilities,
    pub last_stats: FrameStats,
    device: w::Device,
    queue: w::Queue,
    tiles: HashMap<TileKey, CachedTile>,
    tile_limit: usize,
    epoch: u64,
    tile_pipeline: w::RenderPipeline,
    clear_pipeline: w::RenderPipeline,
    dab_pipeline: w::RenderPipeline,
    erase_pipeline: w::RenderPipeline,
    image_layout: w::BindGroupLayout,
    surfaces: Option<Surfaces>,
    clock: Option<Clock>,
    srgb_lut: Vec<u8>,
    previous: Option<Scene>,
    poses: prowiggly_engine::PoseCache,
    composite: prowiggly_engine::PresentationCache,
}

struct CachedTile {
    source: Arc<Vec<u8>>,
    image: Image,
    last_epoch: u64,
}

struct Image {
    texture: w::Texture,
    view: w::TextureView,
    bind: w::BindGroup,
}

struct Surfaces {
    width: u32,
    height: u32,
    output: Image,
    isolated: Image,
    readback: Option<w::Buffer>,
    row_stride: u32,
}

struct Clock {
    queries: w::QuerySet,
    resolved: w::Buffer,
    readback: w::Buffer,
    period_ns: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TileVertex {
    rect: [f32; 4],
    origin: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct DabVertex {
    rect: [f32; 4],
    center_radius: [f32; 3],
    rgba: [f32; 4],
    grain: [u32; 2],
}

struct TileDraw {
    vertex: TileVertex,
    bind: w::BindGroup,
}

struct LayerDraw<'a> {
    id: u64,
    raster: &'a BTreeMap<(u32, u32), Arc<Vec<u8>>>,
    tiles: Vec<TileDraw>,
    dabs: Vec<DabVertex>,
    erase: Vec<bool>,
    shift: [i32; 2],
}

impl Gpu {
    pub async fn new(backends: w::Backends) -> GpuResult<Self> {
        let instance = w::Instance::new(w::InstanceDescriptor {
            backends,
            ..w::InstanceDescriptor::new_without_display_handle()
        });
        let adapters = instance.enumerate_adapters(backends).await;
        let adapter = adapters
            .into_iter()
            .filter(|adapter| {
                matches!(
                    adapter.get_info().device_type,
                    w::DeviceType::DiscreteGpu | w::DeviceType::IntegratedGpu
                )
            })
            .max_by_key(|adapter| adapter.get_info().device_type == w::DeviceType::DiscreteGpu)
            .ok_or_else(|| format!("No hardware adapter is available for {backends:?}"))?;
        let enabled_features = adapter.features() & w::Features::TIMESTAMP_QUERY;
        let (device, queue) = adapter
            .request_device(&w::DeviceDescriptor {
                label: Some("ProWiggly Phase 1"),
                required_features: enabled_features,
                memory_hints: w::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await?;
        Self::from_device(&adapter, device, queue)
    }

    pub fn from_device(
        adapter: &w::Adapter,
        device: w::Device,
        queue: w::Queue,
    ) -> GpuResult<Self> {
        let info = adapter.get_info();
        if !matches!(
            info.device_type,
            w::DeviceType::DiscreteGpu | w::DeviceType::IntegratedGpu
        ) {
            return Err(format!("Non-hardware canvas adapter: {}", info.name).into());
        }
        let limits = adapter.limits();
        let available_features = adapter.features();
        let enabled_features = device.features();
        let downlevel = adapter.get_downlevel_capabilities();
        let shader = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Local ink, dry grain and premultiplied tile load"),
            source: w::ShaderSource::Wgsl(include_str!("paint.wgsl").into()),
        });
        let tile_pipeline = pipeline(
            &device,
            &shader,
            "tile",
            size_of::<TileVertex>() as u64,
            &w::vertex_attr_array![0 => Float32x4, 1 => Float32x2],
            w::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        );
        let clear_pipeline = pipeline(
            &device,
            &shader,
            "clear",
            size_of::<TileVertex>() as u64,
            &w::vertex_attr_array![0 => Float32x4, 1 => Float32x2],
            w::BlendState::REPLACE,
        );
        let dab_attributes =
            w::vertex_attr_array![0 => Float32x4, 1 => Float32x3, 2 => Float32x4, 3 => Uint32x2];
        let dab_pipeline = pipeline(
            &device,
            &shader,
            "dab",
            size_of::<DabVertex>() as u64,
            &dab_attributes,
            w::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        );
        let destination_out = w::BlendComponent {
            src_factor: w::BlendFactor::Zero,
            dst_factor: w::BlendFactor::OneMinusSrcAlpha,
            operation: w::BlendOperation::Add,
        };
        let erase_pipeline = pipeline(
            &device,
            &shader,
            "dab",
            size_of::<DabVertex>() as u64,
            &dab_attributes,
            w::BlendState {
                color: destination_out,
                alpha: destination_out,
            },
        );
        let image_layout = tile_pipeline.get_bind_group_layout(0);
        let clock = enabled_features
            .contains(w::Features::TIMESTAMP_QUERY)
            .then(|| Clock::new(&device, &queue));

        Ok(Self {
            info,
            limits,
            available_features,
            enabled_features,
            downlevel,
            last_stats: FrameStats::default(),
            device,
            queue,
            tiles: HashMap::new(),
            tile_limit: DEFAULT_TILE_LIMIT,
            epoch: 0,
            tile_pipeline,
            clear_pipeline,
            dab_pipeline,
            erase_pipeline,
            image_layout,
            surfaces: None,
            clock,
            srgb_lut: make_srgb_lut(),
            previous: None,
            poses: Default::default(),
            composite: Default::default(),
        })
    }

    /// Set the source texture residency budget for the cache-pressure probe.
    pub fn set_tile_capacity(&mut self, capacity: usize) {
        self.tile_limit = capacity.clamp(1, MAX_FRAME_TILES);
        self.tiles.clear();
    }

    /// Return straight sRGB RGBA8 at the canonical document resolution.
    pub fn render(
        &mut self,
        doc: &Document,
        frame: u32,
        rest: bool,
        live: Option<(u64, &[Dab])>,
    ) -> GpuResult<Vec<u8>> {
        Ok(self.render_profiled(doc, frame, rest, live, true)?.unwrap())
    }

    /// Submit the shared compositor and expose its linear premultiplied image.
    /// Presenting on the same device observes queue ordering without CPU synchronization.
    pub fn render_view(
        &mut self,
        doc: &Document,
        frame: u32,
        rest: bool,
        live: Option<(u64, &[Dab])>,
    ) -> GpuResult<w::TextureView> {
        self.render_sample(doc, FrameSample::legacy(frame, rest), live)
    }

    pub fn render_sample(
        &mut self,
        doc: &Document,
        sample: FrameSample,
        live: Option<(u64, &[Dab])>,
    ) -> GpuResult<w::TextureView> {
        self.render_frame(doc, sample, live, false, false)?;
        Ok(self.surfaces.as_ref().unwrap().output.view.clone())
    }

    pub fn wait_idle(&self) -> GpuResult<()> {
        self.device.poll(w::PollType::wait_indefinitely())?;
        Ok(())
    }

    pub fn clear_resources(&mut self) {
        self.surfaces = None;
        self.tiles.clear();
        self.poses = Default::default();
        self.composite = Default::default();
        self.previous = None;
    }

    /// The no-readback benchmark still waits for GPU completion so command
    /// buffers, staging allocations, and cached texture reuse remain bounded.
    pub fn render_profiled(
        &mut self,
        doc: &Document,
        frame: u32,
        rest: bool,
        live: Option<(u64, &[Dab])>,
        readback: bool,
    ) -> GpuResult<Option<Vec<u8>>> {
        self.render_frame(doc, FrameSample::legacy(frame, rest), live, readback, true)
    }

    fn render_frame(
        &mut self,
        doc: &Document,
        sample: FrameSample,
        live: Option<(u64, &[Dab])>,
        readback: bool,
        wait: bool,
    ) -> GpuResult<Option<Vec<u8>>> {
        let start = Instant::now();
        if !(1..=4096).contains(&doc.width) || !(1..=4096).contains(&doc.height) {
            return Err("GPU prototype supports document dimensions 1 through 4096".into());
        }
        // Nonseparable modes, masks and long paths are resolved in the same
        // premultiplied tile space as export. Presentation remains a GPU texture.
        let vectors = doc.resolve_vectors(sample);
        let doc = vectors.as_ref().unwrap_or(doc);
        let prepared = doc.prepare_brush_layers(&mut self.poses, sample, live)?;
        let (doc, live) = prepared.as_ref().map_or((doc, live), |d| (d, None));
        let resolved;
        let (doc, live) = if doc.needs_studio(sample.authored)
            || doc.oversized_batch(
                sample.authored,
                MAX_FRAME_DABS.saturating_sub(live.map_or(0, |(_, s)| s.len())),
            ) {
            resolved = doc.cached_presentation(&mut self.composite, sample, live);
            (&resolved, None)
        } else {
            (doc, live)
        };
        if doc
            .authored_layers(sample.authored)
            .filter(|layer| layer.visible)
            .map(|layer| layer.tiles.len())
            .sum::<usize>()
            > MAX_FRAME_TILES
        {
            return Err("GPU frame source tile ceiling exceeded".into());
        }
        let size = [doc.width, doc.height];
        if !self
            .surfaces
            .as_ref()
            .is_some_and(|surface| [surface.width, surface.height] == size)
        {
            self.surfaces = Some(self.create_surfaces(size));
            self.previous = None;
        }
        self.epoch += 1;
        self.last_stats = FrameStats::default();

        let mut layers = Vec::new();
        let mut count_dabs = 0;
        for layer in doc
            .authored_layers(sample.authored)
            .filter(|layer| layer.visible)
        {
            let live = live.filter(|(id, _)| *id == layer.id).map(|(_, dabs)| dabs);
            let shift = layer.offset(sample.motion, doc.frames, sample.rest || live.is_some());
            let mut dabs = Vec::new();
            let mut erase = Vec::new();
            for stroke in &layer.strokes {
                push_dabs(
                    &mut dabs,
                    &mut erase,
                    &stroke.dabs_sampled(sample, doc.timing()),
                    &mut count_dabs,
                    size,
                )?;
            }
            if let Some(stamps) = live {
                push_dabs(&mut dabs, &mut erase, stamps, &mut count_dabs, size)?;
            }
            // Layers with live or retained paint use an isolated source, so
            // destination-out never removes anything from lower layers.
            let source_shift = if dabs.is_empty() { shift } else { [0, 0] };
            let tiles = self.layer_tiles(layer, size, source_shift)?;
            layers.push(LayerDraw {
                id: layer.id,
                raster: &layer.tiles,
                tiles,
                dabs,
                erase,
                shift,
            });
        }

        let full = Rect::canvas(size);
        let dirty = self
            .previous
            .take()
            .map_or(full, |state| state.damage(&layers, size));
        self.last_stats.dirty_pixels = dirty.area();
        let surface = self.surfaces.as_mut().unwrap();
        if readback && surface.readback.is_none() {
            surface.readback = Some(self.device.create_buffer(&w::BufferDescriptor {
                label: Some("Explicit export/diagnostic image readback"),
                size: u64::from(surface.row_stride) * u64::from(surface.height),
                mapped_at_creation: false,
                usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            }));
        }
        let surface = self.surfaces.as_ref().unwrap();
        let image_buffer = surface.readback.as_ref().filter(|_| readback);
        let profile_clock = self.clock.as_ref().filter(|_| wait);
        let mut encoder = self
            .device
            .create_command_encoder(&w::CommandEncoderDescriptor {
                label: Some("Phase 1 offscreen frame"),
            });
        let opening = profile_clock.map(|clock| w::RenderPassTimestampWrites {
            query_set: &clock.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: None,
        });
        let initial_load = if dirty == full {
            w::LoadOp::Clear(w::Color::TRANSPARENT)
        } else {
            w::LoadOp::Load
        };
        let mut vertex_bytes = 0;
        let mut first = begin_pass(&mut encoder, &surface.output.view, initial_load, opening);
        if dirty != full && !dirty.empty() {
            let buffer = self.vertex_buffer(&[tile_vertex([0, 0], size, size)]);
            first.set_pipeline(&self.clear_pipeline);
            first.set_vertex_buffer(0, buffer.slice(..));
            dirty.apply_scissor(&mut first);
            first.draw(0..6, 0..1);
            vertex_bytes += buffer.size();
        }
        drop(first);
        for layer in layers
            .iter()
            .filter(|layer| !dirty.empty() && (!layer.tiles.is_empty() || !layer.dabs.is_empty()))
        {
            let is_isolated = !layer.dabs.is_empty();
            let source_dirty = if is_isolated {
                dirty.shift(layer.shift.map(|v| -v)).clip(size)
            } else {
                dirty
            };
            if source_dirty.empty() {
                continue;
            }
            let (target, load) = if is_isolated {
                (&surface.isolated, w::LoadOp::Clear(w::Color::TRANSPARENT))
            } else {
                (&surface.output, w::LoadOp::Load)
            };
            let mut pass = begin_pass(&mut encoder, &target.view, load, None);
            source_dirty.apply_scissor(&mut pass);
            vertex_bytes += self.draw_tiles(&mut pass, &layer.tiles);
            vertex_bytes += self.draw_dabs(&mut pass, &layer.dabs, &layer.erase);
            drop(pass);
            if is_isolated {
                let draw = TileDraw {
                    vertex: tile_vertex(layer.shift, [surface.width, surface.height], size),
                    bind: surface.isolated.bind.clone(),
                };
                let mut pass =
                    begin_pass(&mut encoder, &surface.output.view, w::LoadOp::Load, None);
                dirty.apply_scissor(&mut pass);
                vertex_bytes += self.draw_tiles(&mut pass, &[draw]);
            }
        }
        if let Some(clock) = profile_clock {
            let closing = w::RenderPassTimestampWrites {
                query_set: &clock.queries,
                beginning_of_pass_write_index: None,
                end_of_pass_write_index: Some(1),
            };
            drop(begin_pass(
                &mut encoder,
                &surface.output.view,
                w::LoadOp::Load,
                Some(closing),
            ));
            encoder.resolve_query_set(&clock.queries, 0..2, &clock.resolved, 0);
            encoder.copy_buffer_to_buffer(&clock.resolved, 0, &clock.readback, 0, 16);
        }

        if let Some(image_buffer) = image_buffer {
            encoder.copy_texture_to_buffer(
                surface.output.texture.as_image_copy(),
                w::TexelCopyBufferInfo {
                    buffer: image_buffer,
                    layout: w::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(surface.row_stride),
                        rows_per_image: Some(doc.height),
                    },
                },
                extent(doc.width, doc.height),
            );
        }
        let submission = self.queue.submit([encoder.finish()]);
        self.last_stats.cpu_submit_ms = start.elapsed().as_secs_f64() * 1000.0;
        let output = if wait {
            let image_wait = image_buffer.map(request_map);
            let clock_wait = profile_clock.map(|clock| request_map(&clock.readback));
            self.device.poll(w::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(10)),
            })?;
            let output = if let Some((buffer, waiter)) = image_buffer.zip(image_wait) {
                waiter.recv()??;
                let view = buffer.get_mapped_range(..)?;
                let rgba = self.to_srgb(&view, doc.width, surface.row_stride);
                drop(view);
                buffer.unmap();
                Some(rgba)
            } else {
                None
            };
            if let Some((clock, waiter)) = profile_clock.zip(clock_wait) {
                waiter.recv()??;
                let view = clock.readback.get_mapped_range(..)?;
                let t0 = u64::from_le_bytes(view[..8].try_into()?);
                let t1 = u64::from_le_bytes(view[8..16].try_into()?);
                self.last_stats.gpu_ms = t1
                    .checked_sub(t0)
                    .map(|ticks| ticks as f64 * clock.period_ns as f64 / 1e6);
                drop(view);
                clock.readback.unmap();
            }
            output
        } else {
            None
        };

        self.last_stats.cpu_complete_ms = start.elapsed().as_secs_f64() * 1000.0;
        self.last_stats.uploaded_vertex_bytes = vertex_bytes;
        self.last_stats.resident_tiles = self.tiles.len();
        self.last_stats.readback_bytes = image_buffer.map_or(0, w::Buffer::size);
        self.last_stats.gpu_bytes_estimate = surface.readback.as_ref().map_or(0, w::Buffer::size)
            + u64::from(doc.width) * u64::from(doc.height) * 8
            + (self.last_stats.visible_tiles.max(self.tiles.len()) * TILE_BYTES) as u64
            + vertex_bytes;
        self.previous = Some(Scene::capture(layers));
        Ok(output)
    }

    fn make_image(&self, width: u32, height: u32, usage: w::TextureUsages) -> Image {
        let texture = self.device.create_texture(&w::TextureDescriptor {
            label: Some("Linear premultiplied RGBA"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: FORMAT,
            usage: usage | w::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&w::TextureViewDescriptor::default());
        let bind = self.device.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &self.image_layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: w::BindingResource::TextureView(&view),
            }],
        });
        Image {
            texture,
            view,
            bind,
        }
    }

    fn create_surfaces(&self, [width, height]: [u32; 2]) -> Surfaces {
        let output = self.make_image(
            width,
            height,
            w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::COPY_SRC,
        );
        let isolated = self.make_image(width, height, w::TextureUsages::RENDER_ATTACHMENT);
        let row_stride =
            (width * 4).div_ceil(w::COPY_BYTES_PER_ROW_ALIGNMENT) * w::COPY_BYTES_PER_ROW_ALIGNMENT;
        Surfaces {
            width,
            height,
            output,
            isolated,
            readback: None,
            row_stride,
        }
    }

    fn layer_tiles(
        &mut self,
        layer: &Layer,
        size: [u32; 2],
        shift: [i32; 2],
    ) -> GpuResult<Vec<TileDraw>> {
        let mut draws = Vec::new();
        for (&(tx, ty), source) in &layer.tiles {
            let origin = [
                tx.checked_mul(TILE).ok_or("Invalid tile x")?,
                ty.checked_mul(TILE).ok_or("Invalid tile y")?,
            ];
            if origin[0] >= size[0] || origin[1] >= size[1] || source.len() != TILE_BYTES {
                return Err("Invalid raster tile in GPU frame".into());
            }
            let rect_size = [
                (size[0] - origin[0]).min(TILE),
                (size[1] - origin[1]).min(TILE),
            ];
            let at = [origin[0] as i32 + shift[0], origin[1] as i32 + shift[1]];
            if at[0] >= size[0] as i32
                || at[1] >= size[1] as i32
                || at[0] + rect_size[0] as i32 <= 0
                || at[1] + rect_size[1] as i32 <= 0
            {
                continue;
            }
            let bind = self.source_tile((layer.id, tx, ty), source);
            draws.push(TileDraw {
                vertex: tile_vertex(at, rect_size, size),
                bind,
            });
        }
        Ok(draws)
    }

    fn source_tile(&mut self, key: TileKey, source: &Arc<Vec<u8>>) -> w::BindGroup {
        self.last_stats.visible_tiles += 1;
        if let Some(entry) = self.tiles.get_mut(&key)
            && Arc::ptr_eq(&entry.source, source)
        {
            entry.last_epoch = self.epoch;
            return entry.image.bind.clone();
        }

        let prior = self.tiles.remove(&key).map(|entry| entry.image);
        let spare = if prior.is_none() && self.tiles.len() == self.tile_limit {
            let candidate = self
                .tiles
                .iter()
                .filter(|(_, entry)| entry.last_epoch != self.epoch)
                .min_by_key(|(key, entry)| (entry.last_epoch, **key))
                .map(|(key, _)| *key);
            candidate.and_then(|key| {
                self.last_stats.evictions += 1;
                self.tiles.remove(&key).map(|entry| entry.image)
            })
        } else {
            None
        };
        let image = prior
            .or(spare)
            .unwrap_or_else(|| self.make_image(TILE, TILE, w::TextureUsages::COPY_DST));
        self.queue.write_texture(
            image.texture.as_image_copy(),
            source,
            w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TILE * 4),
                rows_per_image: Some(TILE),
            },
            extent(TILE, TILE),
        );
        self.last_stats.uploaded_tile_bytes += TILE_BYTES as u64;
        let bind = image.bind.clone();
        if self.tiles.len() < self.tile_limit {
            self.tiles.insert(
                key,
                CachedTile {
                    source: source.clone(),
                    image,
                    last_epoch: self.epoch,
                },
            );
        }
        bind
    }

    fn draw_tiles(&self, pass: &mut w::RenderPass<'_>, tiles: &[TileDraw]) -> u64 {
        if tiles.is_empty() {
            return 0;
        }
        let vertices: Vec<_> = tiles.iter().map(|tile| tile.vertex).collect();
        let buffer = self.vertex_buffer(&vertices);
        pass.set_pipeline(&self.tile_pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (i, tile) in tiles.iter().enumerate() {
            let i = i as u32;
            pass.set_bind_group(0, &tile.bind, &[]);
            pass.draw(0..6, i..i + 1);
        }
        buffer.size()
    }

    fn draw_dabs(&self, pass: &mut w::RenderPass<'_>, dabs: &[DabVertex], erase: &[bool]) -> u64 {
        if dabs.is_empty() {
            return 0;
        }
        let buffer = self.vertex_buffer(dabs);
        pass.set_vertex_buffer(0, buffer.slice(..));
        let mut from = 0;
        while from < erase.len() {
            let mode = erase[from];
            let end = erase[from..]
                .iter()
                .position(|value| *value != mode)
                .map_or(erase.len(), |offset| from + offset);
            pass.set_pipeline(if mode {
                &self.erase_pipeline
            } else {
                &self.dab_pipeline
            });
            pass.draw(0..6, from as u32..end as u32);
            from = end;
        }
        buffer.size()
    }

    fn vertex_buffer(&self, vertices: &[impl Pod]) -> w::Buffer {
        self.device
            .create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("Frame draw instances"),
                contents: bytemuck::cast_slice(vertices),
                usage: w::BufferUsages::VERTEX,
            })
    }

    fn to_srgb(&self, input: &[u8], width: u32, stride: u32) -> Vec<u8> {
        let mut output = Vec::with_capacity((input.len() / stride as usize) * width as usize * 4);
        for row in input.chunks_exact(stride as usize) {
            for pixel in row[..width as usize * 4].chunks_exact(4) {
                let base = pixel[3] as usize * 256;
                output.extend_from_slice(&[
                    self.srgb_lut[base + pixel[0] as usize],
                    self.srgb_lut[base + pixel[1] as usize],
                    self.srgb_lut[base + pixel[2] as usize],
                    pixel[3],
                ]);
            }
        }
        output
    }
}

impl Clock {
    fn new(device: &w::Device, queue: &w::Queue) -> Self {
        let queries = device.create_query_set(&w::QuerySetDescriptor {
            label: Some("Whole GPU composite timing"),
            ty: w::QueryType::Timestamp,
            count: 2,
        });
        let resolved = device.create_buffer(&w::BufferDescriptor {
            label: None,
            size: 16,
            usage: w::BufferUsages::QUERY_RESOLVE | w::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&w::BufferDescriptor {
            label: None,
            size: 16,
            usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            queries,
            resolved,
            readback,
            period_ns: queue.get_timestamp_period(),
        }
    }
}

fn pipeline(
    device: &w::Device,
    shader: &w::ShaderModule,
    kind: &str,
    stride: u64,
    attributes: &[w::VertexAttribute],
    blend: w::BlendState,
) -> w::RenderPipeline {
    device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some(kind),
        layout: None,
        vertex: w::VertexState {
            module: shader,
            entry_point: Some(if kind == "dab" {
                "dab_vertex"
            } else {
                "tile_vertex"
            }),
            compilation_options: Default::default(),
            buffers: &[Some(w::VertexBufferLayout {
                array_stride: stride,
                step_mode: w::VertexStepMode::Instance,
                attributes,
            })],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(w::FragmentState {
            module: shader,
            entry_point: Some(&format!("{kind}_fragment")),
            compilation_options: Default::default(),
            targets: &[Some(w::ColorTargetState {
                format: FORMAT,
                blend: Some(blend),
                write_mask: w::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn extent(width: u32, height: u32) -> w::Extent3d {
    w::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn begin_pass<'a>(
    encoder: &'a mut w::CommandEncoder,
    view: &'a w::TextureView,
    load: w::LoadOp<w::Color>,
    timestamp_writes: Option<w::RenderPassTimestampWrites<'a>>,
) -> w::RenderPass<'a> {
    encoder.begin_render_pass(&w::RenderPassDescriptor {
        color_attachments: &[Some(w::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: w::Operations {
                load,
                store: w::StoreOp::Store,
            },
        })],
        timestamp_writes,
        ..Default::default()
    })
}

fn request_map(buffer: &w::Buffer) -> std::sync::mpsc::Receiver<Result<(), w::BufferAsyncError>> {
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    buffer.map_async(w::MapMode::Read, .., move |result| {
        let _ = send.send(result);
    });
    recv
}

fn normalized_rect(origin: [f32; 2], size: [f32; 2], [width, height]: [u32; 2]) -> [f32; 4] {
    let sx = 2.0 / width as f32;
    let sy = -2.0 / height as f32;
    [
        origin[0] * sx - 1.0,
        origin[1] * sy + 1.0,
        size[0] * sx,
        size[1] * sy,
    ]
}

fn tile_vertex(at: [i32; 2], size: [u32; 2], canvas: [u32; 2]) -> TileVertex {
    let origin = at.map(|x| x as f32);
    TileVertex {
        rect: normalized_rect(origin, size.map(|x| x as f32), canvas),
        origin,
    }
}

fn push_dabs(
    vertices: &mut Vec<DabVertex>,
    erase: &mut Vec<bool>,
    source: &[Dab],
    count: &mut usize,
    size: [u32; 2],
) -> GpuResult<()> {
    *count += source.len();
    if *count > MAX_FRAME_DABS {
        return Err("GPU frame dab ceiling exceeded".into());
    }
    for dab in source {
        let edge = dab.radius + 0.5;
        if dab.x + edge <= 0.0
            || dab.y + edge <= 0.0
            || dab.x - edge >= size[0] as f32
            || dab.y - edge >= size[1] as f32
        {
            continue;
        }
        vertices.push(DabVertex {
            rect: normalized_rect([dab.x - edge, dab.y - edge], [2.0 * edge, 2.0 * edge], size),
            center_radius: [dab.x, dab.y, dab.radius],
            rgba: dab.color,
            grain: [dab.seed, u32::from(dab.dry)],
        });
        erase.push(dab.erase);
    }
    Ok(())
}

fn make_srgb_lut() -> Vec<u8> {
    let mut lut = vec![0; 256 * 256];
    for alpha in 1..256 {
        for color in 0..256 {
            let straight = (color as f32 / alpha as f32).min(1.0);
            lut[alpha * 256 + color] = (srgb(straight) * 255.0).round() as u8;
        }
    }
    lut
}
