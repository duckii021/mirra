use crate::unity;
use anyhow::{ensure, Context, Result};
use std::{
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    time::Instant,
};
use wgpu::*;
use winit::window::Window;

pub(crate) fn viewport(w: f32, h: f32, aspect: f32) -> (f32, f32, f32, f32) {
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
    fog: Option<crate::modes::Blur>,
    saving: Option<std::thread::JoinHandle<()>>,
    compose: Pass,
    vivid: Pass,
    preview: Pass,
    overlay: Option<crate::modes::Renderer>,
    readback: Option<Buffer>,
    pending: Option<Pending>,
    pitch: u32,
    minimized: bool,
    resize_pending: bool,
}
struct Pending {
    result: Receiver<Result<(), BufferAsyncError>>,
    submitted: Instant,
    captured: Instant,
    id: u64,
}
pub struct Export {
    pub id: u64,
    pub requested: bool,
    pub readback_ms: f64,
    pub capture_to_send_ms: f64,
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
            overlay: None,
            fog: None,
            saving: None,
            pitch,
            readback: None,
            pending: None,
            minimized: false,
            resize_pending: false,
        })
    }
    pub fn enable_overlay(&mut self, atlas: &[u8]) -> Result<()> {
        self.overlay = Some(crate::modes::Renderer::new(
            &self.device,
            &self.queue,
            self.config.format,
            atlas,
        )?);
        Ok(())
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        self.minimized = w == 0 || h == 0;
        if !self.minimized && (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.resize_pending = true;
        }
    }
    fn surface_frame(&mut self) -> Result<Option<SurfaceTexture>> {
        if self.minimized {
            return Ok(None);
        }
        // Coalesce interactive resize events to at most one swapchain rebuild per frame.
        if self.resize_pending {
            self.surface.configure(&self.device, &self.config);
            self.resize_pending = false;
        }
        match self.surface.get_current_texture() {
            Ok(frame) => Ok(Some(frame)),
            Err(SurfaceError::Lost | SurfaceError::Outdated | SurfaceError::Other) => {
                self.resize_pending = true;
                Ok(None)
            }
            Err(SurfaceError::Timeout) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    pub fn clear_preview(&mut self) -> Result<()> {
        let Some(frame) = self.surface_frame()? else {
            return Ok(());
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
    // PNGs use a separate, on-demand readback so they never consume Unity's slot.
    pub fn snapshot(&mut self, request: crate::modes::Snapshot) {
        use serde_json::json;
        let crate::modes::Snapshot { session, id, path } = request;
        if self.saving.as_ref().is_some_and(|t| !t.is_finished()) {
            crate::emit(
                json!({"type":"command_error","session":session,"request_id":id,"message":"Đang lưu ảnh trước"}),
            );
            return;
        }
        let size = self.output.size();
        let pitch = self.pitch;
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some("PNG"),
            size: (pitch * size.height) as u64,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    bytes_per_row: Some(pitch),
                    ..Default::default()
                },
            },
            size,
        );
        let index = self.queue.submit([encoder.finish()]);
        let device = self.device.clone();
        self.saving = Some(std::thread::spawn(move || {
            let save = || -> Result<()> {
                let (tx, rx) = mpsc::channel();
                buffer.slice(..).map_async(MapMode::Read, move |r| {
                    let _ = tx.send(r);
                });
                let _ = device.poll(Maintain::WaitForSubmissionIndex(index));
                rx.recv()??;
                let view = buffer.slice(..).get_mapped_range();
                let mut rgba = Vec::with_capacity((size.width * size.height * 4) as usize);
                for row in view.chunks_exact(pitch as usize) {
                    rgba.extend_from_slice(&row[..size.width as usize * 4]);
                }
                drop(view);
                buffer.unmap();
                let mut bytes = std::io::Cursor::new(Vec::new());
                image::write_buffer_with_format(
                    &mut bytes,
                    &rgba,
                    size.width,
                    size.height,
                    image::ColorType::Rgba8,
                    image::ImageFormat::Png,
                )?;
                crate::atomic_write(&path, bytes.get_ref())
            };
            crate::emit(match save() {
                Ok(()) => {
                    json!({"type":"command_done","session":session,"request_id":id,"name":"save_png","path":path})
                }
                Err(e) => {
                    json!({"type":"command_error","session":session,"request_id":id,"message":e.to_string()})
                }
            });
        }));
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn poll_export(&mut self, sender: &mut unity::Sender) -> Result<Option<Export>> {
        let Some(pending) = &self.pending else {
            return Ok(None);
        };
        let _ = self.device.poll(Maintain::Poll);
        match pending.result.try_recv() {
            Err(TryRecvError::Empty) => Ok(None),
            other => {
                let pending = self.pending.take().unwrap();
                other??;
                let readback_ms = pending.submitted.elapsed().as_secs_f64() * 1000.;
                let buffer = self.readback.as_ref().unwrap();
                let result = sender.send(&buffer.slice(..).get_mapped_range(), self.pitch as usize);
                buffer.unmap();
                Ok(Some(Export {
                    id: pending.id,
                    requested: result?,
                    readback_ms,
                    capture_to_send_ms: pending.captured.elapsed().as_secs_f64() * 1000.,
                }))
            }
        }
    }
    pub fn render(
        &mut self,
        frame: &crate::pipeline::Frame,
        vivid: bool,
        scene: Option<&crate::modes::Scene>,
        sender: Option<&mut unity::Sender>,
    ) -> Result<bool> {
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
        let surface = self.surface_frame()?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let aspect = size.width as f32 / size.height as f32;
        let (x, y) = frame.pixel_aspect;
        let compose = if vivid { &self.vivid } else { &self.compose };
        compose.draw(&mut encoder, &self.output, aspect * (x as f32 / y as f32));
        if let (Some(renderer), Some(scene)) = (&mut self.overlay, scene) {
            if let Some(layer) = scene.fog.as_ref().filter(|l| l.visible) {
                let fog = self.fog.get_or_insert_with(|| {
                    crate::modes::Blur::new(&self.device, &self.output, layer)
                });
                fog.draw(&self.queue, &mut encoder, &self.output, layer);
            }
            renderer.upload(&self.device, &self.queue, scene);
            renderer.draw(&mut encoder, &self.output, scene, false);
        }
        if let Some(frame) = &surface {
            self.preview.draw(&mut encoder, &frame.texture, aspect);
            if let (Some(renderer), Some(scene)) = (&self.overlay, scene) {
                renderer.draw(&mut encoder, &frame.texture, scene, true);
            }
        }
        // One staging buffer bounds memory. Skip exports while the GPU is
        // behind instead of blocking Preview or accumulating stale frames.
        let export = !self.pending()
            && match sender {
                Some(s) => s.ready()?,
                None => false,
            };
        if export {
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
        let submitted = Instant::now();
        self.queue.submit([encoder.finish()]);
        let presented = surface.is_some();
        if let Some(frame) = surface {
            frame.present();
        }
        if export {
            let buffer = self.readback.as_ref().unwrap();
            let slice = buffer.slice(..);
            let (tx, result) = mpsc::sync_channel(1);
            slice.map_async(MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            self.pending = Some(Pending {
                result,
                submitted,
                captured: frame.stamp,
                id: frame.id,
            });
        } else if self.pending.is_none() {
            self.readback = None;
        }
        Ok(presented)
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

impl Drop for Gpu {
    fn drop(&mut self) {
        if let Some(job) = self.saving.take() {
            let _ = job.join();
        }
    }
}
