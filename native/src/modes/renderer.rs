use super::Scene;
use anyhow::Result;
use wgpu::*;

struct Layer {
    pipeline: RenderPipeline,
    group: BindGroup,
}

pub struct Renderer {
    layers: [Layer; 2],
    instances: Buffer,
    mask: Texture,
    atlas: Texture,
    light: Texture,
}

fn texture(device: &Device, format: TextureFormat, width: u32, height: u32) -> Texture {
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
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn buffer(device: &Device, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("Overlay instances"),
        size,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Renderer {
    pub fn new(
        device: &Device,
        queue: &Queue,
        surface: TextureFormat,
        atlas_png: &[u8],
    ) -> Result<Self> {
        let atlas = if atlas_png.is_empty() {
            texture(device, TextureFormat::Rgba8Unorm, 1024, 1024)
        } else {
            let image = image::load_from_memory(atlas_png)?.into_rgba8();
            let atlas = texture(
                device,
                TextureFormat::Rgba8Unorm,
                image.width(),
                image.height(),
            );
            Self::write_picture(queue, &atlas, &image);
            atlas
        };
        let mask = texture(
            device,
            TextureFormat::R8Unorm,
            super::MASK_W as u32,
            super::MASK_H as u32,
        );
        let light = texture(
            device,
            TextureFormat::R8Unorm,
            super::LIGHT_W as u32,
            super::LIGHT_H as u32,
        );
        let views = [
            atlas.create_view(&Default::default()),
            mask.create_view(&Default::default()),
            light.create_view(&Default::default()),
        ];
        let sampler = device.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let shader = device.create_shader_module(include_wgsl!("render.wgsl"));
        let layers=[TextureFormat::Rgba8Unorm,surface].map(|format|{
            let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
                label:Some("Camera overlay"),layout:None,
                vertex:VertexState{module:&shader,entry_point:Some("sprite"),
                    buffers:&[VertexBufferLayout{array_stride:72,step_mode:VertexStepMode::Instance,
                        attributes:&vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x2]}],
                    compilation_options:Default::default()},
                fragment:Some(FragmentState{module:&shader,entry_point:Some("paint"),
                    targets:&[Some(ColorTargetState{format,blend:Some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})],
                    compilation_options:Default::default()}),
                primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview:None,cache:None,
            });
            let group=device.create_bind_group(&BindGroupDescriptor{label:None,layout:&pipeline.get_bind_group_layout(0),
                entries:&[
                    BindGroupEntry{binding:0,resource:BindingResource::TextureView(&views[0])},
                    BindGroupEntry{binding:1,resource:BindingResource::Sampler(&sampler)},
                    BindGroupEntry{binding:2,resource:BindingResource::TextureView(&views[1])},
                    BindGroupEntry{binding:3,resource:BindingResource::TextureView(&views[2])},
                ]});
            Layer{pipeline,group}
        });
        Ok(Self {
            layers,
            atlas,
            instances: buffer(device, 4096 * 72),
            mask,
            light,
        })
    }

    fn write_picture(queue: &Queue, atlas: &Texture, image: &image::RgbaImage) {
        queue.write_texture(
            atlas.as_image_copy(),
            image,
            TexelCopyBufferLayout {
                bytes_per_row: Some(4 * image.width()),
                ..Default::default()
            },
            Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
        );
    }
    pub fn upload(&mut self, device: &Device, queue: &Queue, scene: &Scene) {
        if let Some(picture) = &scene.picture {
            Self::write_picture(queue, &self.atlas, picture);
        }
        let data = bytemuck::cast_slice(&scene.sprites);
        if data.len() as u64 > self.instances.size() {
            self.instances = buffer(device, data.len().next_power_of_two() as u64);
        }
        queue.write_buffer(&self.instances, 0, data);
        let upload = |texture: &Texture, pixels: &[u8]| {
            queue.write_texture(
                texture.as_image_copy(),
                pixels,
                TexelCopyBufferLayout {
                    bytes_per_row: Some(texture.width()),
                    ..Default::default()
                },
                texture.size(),
            );
        };
        if scene.changed {
            upload(&self.mask, &scene.mask);
        }
        if !scene.light.is_empty() {
            upload(&self.light, &scene.light);
        }
    }

    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        target: &Texture,
        scene: &Scene,
        preview: bool,
    ) {
        let layer = &self.layers[usize::from(preview)];
        let range = if preview {
            scene.split..scene.sprites.len() as u32
        } else {
            0..scene.split
        };
        let view = target.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let (x, y, w, h) = crate::gpu::viewport(
            target.width() as f32,
            target.height() as f32,
            scene.w / scene.h,
        );
        pass.set_viewport(x, y, w, h, 0., 1.);
        pass.set_scissor_rect(x as u32, y as u32, w.ceil() as u32, h.ceil() as u32);
        pass.set_pipeline(&layer.pipeline);
        pass.set_bind_group(0, &layer.group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..6, range);
    }
}

#[test]
fn overlay_shader_validates_without_a_gpu() {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };
    let module = wgsl::parse_str(include_str!("render.wgsl")).unwrap();
    Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
}
