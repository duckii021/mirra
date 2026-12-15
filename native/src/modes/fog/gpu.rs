use wgpu::*;
pub(crate) struct Blur {
    mask: Texture,
    scratch: Texture,
    pipeline: RenderPipeline,
    groups: [BindGroup; 2],
    uniforms: [Buffer; 2],
}
impl Blur {
    pub(crate) fn new(device: &Device, output: &Texture, l: &super::Layer) -> Self {
        let module = device.create_shader_module(include_wgsl!("blur.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Fog Mirror"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("triangle"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("gaussian"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: output.format(),
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let texture = |format, size, usage| {
            device.create_texture(&TextureDescriptor {
                label: None,
                size,
                format,
                usage: TextureUsages::TEXTURE_BINDING | usage,
                dimension: TextureDimension::D2,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
            })
        };
        let mask = texture(
            TextureFormat::R8Unorm,
            Extent3d {
                width: l.w,
                height: l.h,
                depth_or_array_layers: 1,
            },
            TextureUsages::COPY_DST,
        );
        let scratch = texture(
            output.format(),
            output.size(),
            TextureUsages::RENDER_ATTACHMENT,
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = std::array::from_fn(|_| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size: 16,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let groups = std::array::from_fn(|i| {
            let src = if i == 0 { output } else { &scratch };
            device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(
                            &src.create_view(&Default::default()),
                        ),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&sampler),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: uniforms[i].as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::TextureView(
                            &mask.create_view(&Default::default()),
                        ),
                    },
                ],
            })
        });
        Self {
            mask,
            scratch,
            pipeline,
            groups,
            uniforms,
        }
    }
    pub(crate) fn draw(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        output: &Texture,
        l: &super::Layer,
    ) {
        if l.changed {
            queue.write_texture(
                self.mask.as_image_copy(),
                &l.pixels,
                TexelCopyBufferLayout {
                    bytes_per_row: Some(l.w),
                    ..Default::default()
                },
                self.mask.size(),
            );
        }
        let params = [
            [l.blur / output.width() as f32, 0., -1., 0.],
            [0., l.blur / output.height() as f32, l.density, l.white],
        ];
        for (i, target) in [&self.scratch, output].into_iter().enumerate() {
            queue.write_buffer(&self.uniforms[i], 0, bytemuck::bytes_of(&params[i]));
            let view = target.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: Operations {
                        load: if i == 0 {
                            LoadOp::Clear(Color::BLACK)
                        } else {
                            LoadOp::Load
                        },
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
#[test]
fn shader_is_valid() {
    use wgpu::naga::{front::wgsl, valid::*};
    let module = wgsl::parse_str(include_str!("blur.wgsl")).unwrap();
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
}
