use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use wgpu::util::DeviceExt;

use crate::atlas::Atlas;

pub const SHADER: &str = include_str!("shader.wgsl");
pub const BLIT_SHADER: &str = include_str!("blit.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct UniformsData {
    pub view_proj: [f32; 16],
    pub cam_pos: [f32; 4],
    pub light_dir: [f32; 4],
    pub params: [f32; 4],
    pub bounds: [f32; 4],
    pub grid_info: [f32; 4],
    pub atlas_info: [f32; 4],
}
impl Default for UniformsData {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub pos: [f32; 3],
    pub app: u32,
}

/// Dados GPU criados no initialization e guardados em `CallbackResources`.
pub struct ViewerResources {
    pub pipeline_grid: wgpu::RenderPipeline,
    pub pipeline_opaque: wgpu::RenderPipeline,
    pub pipeline_transparent: wgpu::RenderPipeline,
    pub pipeline_blit: wgpu::RenderPipeline,
    pub scene_bind_group: wgpu::BindGroup,
    pub uniform_buffer: wgpu::Buffer,
    pub cube_vb: wgpu::Buffer,
    pub cube_ib: wgpu::Buffer,
    pub opaque_vb: wgpu::Buffer,
    pub transparent_vb: wgpu::Buffer,
    pub appearance_texture: wgpu::Texture,
    /// Mantem a textura viva enquanto o RenderState existir.
    #[allow(dead_code)]
    pub atlas_texture: wgpu::Texture,
    pub offscreen: Option<Offscreen>,
    pub target_format: wgpu::TextureFormat,
    pub blit_sampler: wgpu::Sampler,
    #[allow(dead_code)]
    pub appearance_width: u32,
}

pub struct Offscreen {
    pub color: wgpu::Texture,
    pub depth: wgpu::Texture,
    pub blit_bind_group: wgpu::BindGroup,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone)]
pub struct ViewerCallback {
    pub uniforms: UniformsData,
    pub opaque_count: u32,
    pub transparent_count: u32,
    pub pixels: [u32; 2],
    pub grid_on: bool,
}

impl egui_wgpu::CallbackTrait for ViewerCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = resources.get_mut::<ViewerResources>() else {
            return Vec::new();
        };
        if self.opaque_count == 0 && self.transparent_count == 0 && !self.grid_on {
            return Vec::new();
        }
        let w = self.pixels[0].max(1);
        let h = self.pixels[1].max(1);
        if res.offscreen.as_ref().is_none_or(|o| o.width != w || o.height != h) {
            res.offscreen = Some(make_offscreen(device, &res.pipeline_blit, &res.blit_sampler, res.target_format, w, h));
        }
        let off = res.offscreen.as_ref().unwrap();

        queue.write_buffer(&res.uniform_buffer, 0, bytemuck::bytes_of(&self.uniforms));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("litematic_3d_scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &off.color.create_view(&Default::default()),
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.075, g: 0.07, b: 0.06, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &off.depth.create_view(&Default::default()),
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
        });

        pass.set_bind_group(0, &res.scene_bind_group, &[]);
        if self.grid_on {
            pass.set_pipeline(&res.pipeline_grid);
            pass.draw(0..6, 0..1);
        }
        if self.opaque_count > 0 {
            pass.set_pipeline(&res.pipeline_opaque);
            pass.set_vertex_buffer(0, res.cube_vb.slice(..));
            pass.set_vertex_buffer(1, res.opaque_vb.slice(..));
            pass.set_index_buffer(res.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..36, 0, 0..self.opaque_count);
        }
        if self.transparent_count > 0 {
            pass.set_pipeline(&res.pipeline_transparent);
            pass.set_vertex_buffer(0, res.cube_vb.slice(..));
            pass.set_vertex_buffer(1, res.transparent_vb.slice(..));
            pass.set_index_buffer(res.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..36, 0, 0..self.transparent_count);
        }
        drop(pass);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(res) = resources.get::<ViewerResources>() else { return };
        let Some(off) = res.offscreen.as_ref() else { return };
        render_pass.set_pipeline(&res.pipeline_blit);
        render_pass.set_bind_group(0, &off.blit_bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

fn make_offscreen(
    device: &wgpu::Device,
    blit_pipeline: &wgpu::RenderPipeline,
    blit_sampler: &wgpu::Sampler,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> Offscreen {
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("litematic_3d_color"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("litematic_3d_depth"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let blit_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("litematic_blit_bg"),
        layout: &blit_pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&color.create_view(&Default::default())),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(blit_sampler) },
        ],
    });
    Offscreen { color, depth, blit_bind_group, width, height }
}

pub fn create_resources(wgpu_state: &egui_wgpu::RenderState, atlas: &Atlas) -> ViewerResources {
    let device = &wgpu_state.device;
    let target_format = wgpu_state.target_format;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("litematic_3d"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });

    let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("litematic_scene_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<UniformsData>() as u64),
                },
                count: None,
            },
            texture_entry(1, wgpu::TextureSampleType::Float { filterable: true }, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            texture_entry(3, wgpu::TextureSampleType::Float { filterable: false }, wgpu::ShaderStages::VERTEX),
        ],
    });
    let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("litematic_blit_bgl"),
        entries: &[
            texture_entry(0, wgpu::TextureSampleType::Float { filterable: true }, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let scene_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("litematic_scene_pl"),
        bind_group_layouts: &[&scene_bgl],
        push_constant_ranges: &[],
    });
    let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("litematic_blit_pl"),
        bind_group_layouts: &[&blit_bgl],
        push_constant_ranges: &[],
    });

    let depth = Some(wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth32Float,
        depth_write_enabled: true,
        depth_compare: wgpu::CompareFunction::Less,
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    });
    let cube_layout = wgpu::VertexBufferLayout {
        array_stride: 36,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
            wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x3 },
            wgpu::VertexAttribute { offset: 24, shader_location: 2, format: wgpu::VertexFormat::Uint32 },
            wgpu::VertexAttribute { offset: 28, shader_location: 3, format: wgpu::VertexFormat::Float32x2 },
        ],
    };
    let inst_layout = wgpu::VertexBufferLayout {
        array_stride: 16,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute { offset: 0, shader_location: 4, format: wgpu::VertexFormat::Float32x3 },
            wgpu::VertexAttribute { offset: 12, shader_location: 5, format: wgpu::VertexFormat::Uint32 },
        ],
    };

    let pipeline_grid = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("grid"),
        layout: Some(&scene_pl),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_grid"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_grid"),
            targets: &[Some(target_format.into())],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: depth.clone(),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });

    let make_cube_pipeline = |label: &str, write_depth: bool, blend: Option<wgpu::BlendState>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&scene_pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_cube"),
                buffers: &[cube_layout.clone(), inst_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_cube"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                depth_write_enabled: write_depth,
                ..depth.clone().unwrap()
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        })
    };
    let pipeline_opaque = make_cube_pipeline("cube_opaque", true, None);
    let pipeline_transparent = make_cube_pipeline("cube_transparent", false, Some(wgpu::BlendState::ALPHA_BLENDING));

    let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("litematic_blit"),
        source: wgpu::ShaderSource::Wgsl(BLIT_SHADER.into()),
    });
    let pipeline_blit = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("blit"),
        layout: Some(&blit_pl),
        vertex: wgpu::VertexState { module: &blit_shader, entry_point: Some("vs_blit"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &blit_shader,
            entry_point: Some("fs_blit"),
            targets: &[Some(target_format.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("litematic_uniforms"),
        size: std::mem::size_of::<UniformsData>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("block_atlas"),
        size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    wgpu_state.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &atlas_texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &atlas.rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(atlas.width * 4), rows_per_image: Some(atlas.height) },
        wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
    );

    let appearance_width = atlas.face_tiles.len() as u32;
    let appearance_bytes = atlas.appearance_bytes();
    let appearance_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("block_appearance"),
        size: wgpu::Extent3d { width: appearance_width, height: 3, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    wgpu_state.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &appearance_texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &appearance_bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(appearance_width * 4), rows_per_image: None },
        wgpu::Extent3d { width: appearance_width, height: 3, depth_or_array_layers: 1 },
    );

    let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::FilterMode::Nearest,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    });
    let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("litematic_scene_bg"),
        layout: &scene_bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_texture.create_view(&Default::default())) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&nearest_sampler) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&appearance_texture.create_view(&Default::default())) },
        ],
    });

    let (cube_verts, cube_indices) = cube_geometry();
    let cube_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("cube_verts"),
        contents: bytemuck::cast_slice(&cube_verts),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let cube_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("cube_indices"),
        contents: bytemuck::cast_slice(&cube_indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    let opaque_vb = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("opaque_instances"),
        size: 16,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let transparent_vb = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("transparent_instances"),
        size: 16,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    ViewerResources {
        pipeline_grid,
        pipeline_opaque,
        pipeline_transparent,
        pipeline_blit,
        scene_bind_group,
        uniform_buffer,
        cube_vb,
        cube_ib,
        opaque_vb,
        transparent_vb,
        appearance_texture,
        atlas_texture,
        offscreen: None,
        target_format,
        blit_sampler,
        appearance_width,
    }
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// 24 vertices (9 f32 = 36 bytes) e 36 indices u16 para um cubo unitario.
fn cube_geometry() -> (Vec<f32>, Vec<u16>) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 1.0, 0.0], [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]), // up
        ([0.0, -1.0, 0.0], [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]]), // down
        ([0.0, 0.0, -1.0], [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]), // north
        ([0.0, 0.0, 1.0], [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]), // south
        ([1.0, 0.0, 0.0], [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]]), // east
        ([-1.0, 0.0, 0.0], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]), // west
    ];
    let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let mut verts = Vec::with_capacity(24 * 9);
    for (face_idx, (normal, corners)) in faces.iter().enumerate() {
        for (i, p) in corners.iter().enumerate() {
            verts.extend_from_slice(p);
            verts.extend_from_slice(normal);
            verts.push(f32::from_bits(face_idx as u32));
            verts.extend_from_slice(&uvs[i]);
        }
    }
    let mut indices = Vec::with_capacity(36);
    for f in 0..6u16 {
        let b = f * 4;
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    (verts, indices)
}
