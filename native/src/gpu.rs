use crate::unity;
use anyhow::{ensure, Context, Result};
use std::sync::Arc;
use wgpu::*;
use winit::window::Window;

fn viewport(w: f32, h: f32, aspect: f32) -> (f32, f32, f32, f32) {
    let (x, y) = (w.min(h * aspect), h.min(w / aspect));
    ((w - x) * 0.5, (h - y) * 0.5, x, y)
}

struct Pass {
    pipeline: RenderPipeline,
    group: BindGroup,
}
impl Pass {
    fn new(
        device: &Device,
        module: &ShaderModule,
        source: &Texture,
        format: TextureFormat,
        flip: bool,
        fragment: &str,
    ) -> Self {
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module,
                entry_point: Some(if flip { "mirror" } else { "triangle" }),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module,
                entry_point: Some(fragment),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let view = source.create_view(&Default::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self { pipeline, group }
    }
    fn draw(&self, encoder: &mut CommandEncoder, target: &Texture, aspect: f32) {
        let view = target.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let (w, h) = (target.width() as f32, target.height() as f32);
        let (left, top, width, height) = viewport(w, h, aspect);
        pass.set_viewport(left, top, width, height, 0., 1.);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub struct Gpu {
    pub name: String,
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    input: Texture,
    output: Texture,
    compose: Pass,
    vivid: Pass,
    preview: Pass,
    readback: Option<Buffer>,
    pitch: u32,
    minimized: bool,
}
impl Gpu {
    pub async fn new(window: Arc<Window>, (width, height): (u32, u32), flip: bool) -> Result<Self> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::DX12,
            ..Default::default()
        });
        let size = window.inner_size();
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .context("No DX12 adapter available")?;
        let name = adapter.get_info().name;
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor::default(), None)
            .await?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("Unsupported display")?;
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| !f.is_srgb())
            .context("Need non-sRGB swap chain")?;
        config.present_mode = PresentMode::AutoNoVsync;
        surface.configure(&device, &config);
        let make = |format, usage| {
            device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | usage,
                view_formats: &[],
            })
        };
        let input = make(TextureFormat::Bgra8Unorm, TextureUsages::COPY_DST);
        let output = make(
            TextureFormat::Rgba8Unorm,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        );
        let module = device.create_shader_module(include_wgsl!("render.wgsl"));
        let compose = Pass::new(&device, &module, &input, output.format(), flip, "normal");
        let vivid = Pass::new(&device, &module, &input, output.format(), flip, "vivid");
        let preview = Pass::new(&device, &module, &output, config.format, false, "normal");
        let pitch = (width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        Ok(Self {
            name,
            device,
            queue,
            surface,
            config,
            input,
            output,
            compose,
            vivid,
            preview,
            pitch,
            readback: None,
            minimized: false,
        })
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        self.minimized = w == 0 || h == 0;
        if !self.minimized {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
    }
    pub fn render(
        &mut self,
        frame: &crate::pipeline::Frame,
        vivid: bool,
        sender: Option<&mut unity::Sender>,
    ) -> Result<(bool, bool)> {
        let size = self.input.size();
        let bgra = &frame.bgra;
        ensure!(
            bgra.len() == (size.width * size.height * 4) as usize,
            "Unexpected frame length"
        );
        self.queue.write_texture(
            self.input.as_image_copy(),
            bgra,
            TexelCopyBufferLayout {
                bytes_per_row: Some(size.width * 4),
                ..Default::default()
            },
            size,
        );
        let surface = if self.minimized {
            None
        } else {
            match self.surface.get_current_texture() {
                Ok(frame) => Some(frame),
                Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                    self.surface.configure(&self.device, &self.config);
                    None
                }
                Err(SurfaceError::Timeout) => None,
                Err(e) => return Err(e.into()),
            }
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let aspect = size.width as f32 / size.height as f32;
        let (x, y) = frame.pixel_aspect;
        let compose = if vivid { &self.vivid } else { &self.compose };
        compose.draw(&mut encoder, &self.output, aspect * (x as f32 / y as f32));
        if let Some(frame) = &surface {
            self.preview.draw(&mut encoder, &frame.texture, aspect);
        }
        let export = match sender {
            Some(s) => {
                if s.ready()? {
                    Some(s)
                } else {
                    None
                }
            }
            _ => None,
        };
        if export.is_some() {
            let buffer = self.readback.get_or_insert_with(|| {
                self.device.create_buffer(&BufferDescriptor {
                    label: None,
                    size: (self.pitch * size.height) as u64,
                    usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                })
            });
            encoder.copy_texture_to_buffer(
                self.output.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer,
                    layout: TexelCopyBufferLayout {
                        bytes_per_row: Some(self.pitch),
                        ..Default::default()
                    },
                },
                size,
            );
        }
        self.queue.submit([encoder.finish()]);
        let presented = surface.is_some();
        if let Some(frame) = surface {
            frame.present();
        }
        let mut requested = false;
        if let (Some(s), Some(buffer)) = (export, &self.readback) {
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            let _ = self.device.poll(Maintain::Wait);
            rx.recv()??;
            let result = s.send(&slice.get_mapped_range(), self.pitch as usize);
            buffer.unmap();
            requested = result?;
        }
        Ok((presented, requested))
    }
}

#[test]
fn preserves_camera_shape_and_centers_bars() {
    assert_eq!(viewport(720., 720., 16. / 9.), (0., 157.5, 720., 405.));
    assert_eq!(viewport(1280., 720., 4. / 3.), (160., 0., 960., 720.));
    assert_eq!(viewport(3840., 2400., 16. / 9.), (0., 120., 3840., 2160.));
    assert_eq!(
        viewport(720., 576., (720. / 576.) * (16. / 15.)),
        (0., 18., 720., 540.)
    );
}
