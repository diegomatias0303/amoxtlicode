//! AmoxliCode v1.1 - Pipeline GPU de UI moderna (SDF Rounded Quads).
//!
//! Dibuja rectángulos, tarjetas redondeadas, bordes, degradados lineales y
//! sombras/halos neón suaves en un solo lote reutilizando un buffer de vértices
//! pre-asignado (cero realocaciones por frame en régimen estable).

use bytemuck::{Pod, Zeroable};
use wgpu::{Device, Queue, TextureFormat};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    local_pos: [f32; 2],
    half_size: [f32; 2],
    color1: [f32; 4],
    color2: [f32; 4],
    border_color: [f32; 4],
    shadow_color: [f32; 4],
    params: [f32; 4], // radius, border_width, shadow_blur, grad_angle_rad
}

/// Un elemento rectangular de UI en píxeles (origen arriba a la izquierda)
/// con soporte opcional de esquinas redondeadas, borde, degradado y sombra/halo.
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub color2: Option<[f32; 3]>,
    pub gradient_angle: f32,
    pub radius: f32,
    pub border_width: f32,
    pub border_color: [f32; 4],
    pub shadow_blur: f32,
    pub shadow_color: [f32; 4],
}

impl Rect {
    pub fn solid(x: f32, y: f32, w: f32, h: f32, color: [f32; 3], alpha: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            color,
            alpha,
            color2: None,
            gradient_angle: 0.0,
            radius: 0.0,
            border_width: 0.0,
            border_color: [0.0; 4],
            shadow_blur: 0.0,
            shadow_color: [0.0; 4],
        }
    }

    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    pub fn with_border(mut self, width: f32, color: [f32; 3], alpha: f32) -> Self {
        self.border_width = width.max(0.0);
        self.border_color = [color[0], color[1], color[2], alpha.clamp(0.0, 1.0)];
        self
    }

    pub fn with_shadow(mut self, blur: f32, color: [f32; 3], alpha: f32) -> Self {
        self.shadow_blur = blur.max(0.0);
        self.shadow_color = [color[0], color[1], color[2], alpha.clamp(0.0, 1.0)];
        self
    }

    pub fn with_gradient(mut self, color2: [f32; 3], angle_deg: f32) -> Self {
        self.color2 = Some(color2);
        self.gradient_angle = angle_deg.to_radians();
        self
    }
}

pub struct SolidQuadPipeline {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    capacity: usize,
    count: usize,
    scratch_verts: Vec<Vertex>,
}

impl SolidQuadPipeline {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("solid-quad-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("solid_quad.wgsl").into()),
        });

        let capacity = 64;
        let vertex_buffer = Self::make_buffer(device, capacity);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("solid-quad-pipeline-layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("solid-quad-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 8,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 16,
                            shader_location: 2,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 24,
                            shader_location: 3,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 40,
                            shader_location: 4,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 56,
                            shader_location: 5,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 72,
                            shader_location: 6,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 88,
                            shader_location: 7,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        Self {
            pipeline,
            vertex_buffer,
            capacity,
            count: 0,
            scratch_verts: Vec::with_capacity(capacity * 6),
        }
    }

    fn make_buffer(device: &Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("solid-quad-vertex-buffer"),
            size: (std::mem::size_of::<Vertex>() * 6 * capacity) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Sube TODOS los rectángulos de este cuadro a la vez.
    pub fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        window_width: u32,
        window_height: u32,
        rects: &[Rect],
    ) {
        if rects.is_empty() || window_width == 0 || window_height == 0 {
            self.count = 0;
            return;
        }
        self.count = rects.len();
        if rects.len() > self.capacity {
            self.capacity = rects.len().next_power_of_two().max(64);
            self.vertex_buffer = Self::make_buffer(device, self.capacity);
        }

        let inv_w = 2.0 / window_width as f32;
        let inv_h = 2.0 / window_height as f32;

        self.scratch_verts.clear();
        self.scratch_verts.reserve(rects.len() * 6);
        for r in rects {
            let half_w = (r.w * 0.5).max(0.0);
            let half_h = (r.h * 0.5).max(0.0);
            let pad = if r.shadow_blur > 0.5 && r.shadow_color[3] > 0.001 {
                (r.shadow_blur * 1.4).ceil()
            } else {
                1.0
            };

            let x0_px = r.x - pad;
            let x1_px = r.x + r.w + pad;
            let y0_px = r.y - pad;
            let y1_px = r.y + r.h + pad;

            let x0 = x0_px * inv_w - 1.0;
            let x1 = x1_px * inv_w - 1.0;
            let y0 = 1.0 - y0_px * inv_h;
            let y1 = 1.0 - y1_px * inv_h;

            let lx0 = -(half_w + pad);
            let lx1 = half_w + pad;
            let ly0 = -(half_h + pad);
            let ly1 = half_h + pad;

            let c1 = [r.color[0], r.color[1], r.color[2], r.alpha];
            let c2 = match r.color2 {
                Some(col2) => [col2[0], col2[1], col2[2], r.alpha],
                None => c1,
            };
            let half_size = [half_w, half_h];
            let params = [r.radius, r.border_width, r.shadow_blur, r.gradient_angle];

            let make_v = |pos: [f32; 2], local: [f32; 2]| Vertex {
                position: pos,
                local_pos: local,
                half_size,
                color1: c1,
                color2: c2,
                border_color: r.border_color,
                shadow_color: r.shadow_color,
                params,
            };

            self.scratch_verts.push(make_v([x0, y0], [lx0, ly0]));
            self.scratch_verts.push(make_v([x1, y0], [lx1, ly0]));
            self.scratch_verts.push(make_v([x0, y1], [lx0, ly1]));
            self.scratch_verts.push(make_v([x1, y0], [lx1, ly0]));
            self.scratch_verts.push(make_v([x1, y1], [lx1, ly1]));
            self.scratch_verts.push(make_v([x0, y1], [lx0, ly1]));
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&self.scratch_verts));
    }

    pub fn draw<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.draw(0..(self.count as u32 * 6), 0..1);
    }
}
