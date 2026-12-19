use crate::data::models::{TargetShape, ThemePalette};
use crate::engine::arena::{ArenaSim, CAMERA_POS};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const SHADER_SRC: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    grid_color: vec4<f32>,
    wall_color: vec4<f32>,
    floor_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) kind: f32, // 0 = wall grid, 1 = floor grid, 2 = shaded target
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) kind: f32,
};

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_pos = u.view_proj * vec4<f32>(v.pos, 1.0);
    out.world_pos = v.pos;
    out.normal = v.normal;
    out.color = v.color;
    out.kind = v.kind;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let view_dir = normalize(u.camera_pos.xyz - in.world_pos);
    let dist = length(u.camera_pos.xyz - in.world_pos);

    if in.kind < 1.5 {
        // Crisp anti-aliased procedural arena grid
        let coord = select(in.world_pos.xy, in.world_pos.xz, in.kind > 0.5 && abs(n.y) > 0.5);
        let cell = select(coord, in.world_pos.zy, abs(n.x) > 0.5 && in.kind < 0.5);
        let minor = abs(fract(cell - 0.5) - 0.5) / max(fwidth(cell), vec2<f32>(0.001));
        let major = abs(fract(cell * 0.25 - 0.5) - 0.5) / max(fwidth(cell * 0.25), vec2<f32>(0.001));
        let line_minor = 1.0 - min(min(minor.x, minor.y), 1.0);
        let line_major = 1.0 - min(min(major.x, major.y), 1.0);
        let base = select(u.wall_color.rgb, u.floor_color.rgb, in.kind > 0.5);
        var col = mix(base, u.grid_color.rgb, clamp(line_minor * 0.35 + line_major * 0.72, 0.0, 1.0));
        let fog = clamp((dist - 12.0) / 34.0, 0.0, 0.52);
        col = mix(col, u.floor_color.rgb * 0.7, fog);
        return vec4<f32>(col, 1.0);
    }

    // Lit 3D target with soft directional + hemisphere + rim highlight
    let light_dir = normalize(vec3<f32>(0.45, 0.75, 0.5));
    let diff = max(dot(n, light_dir), 0.0);
    let hemi = 0.5 + 0.5 * n.y;
    let half_v = normalize(light_dir + view_dir);
    let spec = pow(max(dot(n, half_v), 0.0), 36.0) * 0.35;
    let rim = pow(1.0 - max(dot(n, view_dir), 0.0), 3.0) * 0.28;
    let col = in.color * (0.42 + diff * 0.58 + hemi * 0.14) + vec3<f32>(spec + rim);
    return vec4<f32>(col, 1.0);
}
"#;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
    kind: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    grid_color: [f32; 4],
    wall_color: [f32; 4],
    floor_color: [f32; 4],
}

pub struct ArenaRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    depth_view: wgpu::TextureView,
    depth_size: (u32, u32),
}

impl ArenaRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("attract_arena_shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_SRC.into()),
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("arena_uniforms"),
            contents: bytemuck::bytes_of(&Uniforms {
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                camera_pos: [CAMERA_POS.x, CAMERA_POS.y, CAMERA_POS.z, 1.0],
                grid_color: [0.16, 0.22, 0.30, 1.0],
                wall_color: [0.09, 0.11, 0.15, 1.0],
                floor_color: [0.06, 0.08, 0.11, 1.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("arena_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("arena_bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("arena_pl"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("arena_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32x3,
                        3 => Float32
                    ],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let (depth_view, depth_size) = create_depth_view(device, width.max(1), height.max(1));
        Self {
            pipeline,
            uniform_buf,
            bind_group,
            depth_view,
            depth_size,
        }
    }

    pub fn ensure_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.depth_size != (w, h) {
            let (v, s) = create_depth_view(device, w, h);
            self.depth_view = v;
            self.depth_size = s;
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        sim: &ArenaSim,
        palette: &ThemePalette,
    ) {
        self.ensure_depth(device, width, height);
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let vfov_deg = crate::math::sens::hfov_to_vfov(sim.fov_deg, aspect);
        let proj = Mat4::perspective_rh(vfov_deg.to_radians(), aspect, 0.1, 120.0);
        let dir = sim.look_dir();
        let view = Mat4::look_to_rh(CAMERA_POS, dir, Vec3::Y);
        let vp = proj * view;

        queue.write_buffer(
            &self.uniform_buf,
            0,
            bytemuck::bytes_of(&Uniforms {
                view_proj: vp.to_cols_array_2d(),
                camera_pos: [CAMERA_POS.x, CAMERA_POS.y, CAMERA_POS.z, 1.0],
                grid_color: [palette.grid_color[0], palette.grid_color[1], palette.grid_color[2], 1.0],
                wall_color: [palette.wall_color[0], palette.wall_color[1], palette.wall_color[2], 1.0],
                floor_color: [palette.floor_color[0], palette.floor_color[1], palette.floor_color[2], 1.0],
            }),
        );

        let mut verts: Vec<Vertex> = Vec::with_capacity(4096);
        let [aw, ah, ad] = sim.scenario.arena_size;
        build_arena_box(&mut verts, aw, ah, ad);

        // 3D cover walls & boxes for SpikeAtlas-style crosshair placement arenas
        for cb in &sim.scenario.cover_boxes {
            build_box(
                &mut verts,
                Vec3::from_array(cb.center),
                Vec3::from_array(cb.half_extents),
                cb.color,
            );
        }

        // Optional horizontal head-level reference line (H-Line at eye/head height y = 1.70m)
        if sim.scenario.show_head_line {
            let line_z = -ad + 0.08;
            let hw = aw * 0.5 + 3.5;
            build_box(
                &mut verts,
                Vec3::new(0.0, CAMERA_POS.y, line_z),
                Vec3::new(hw, 0.025, 0.04),
                [0.98, 0.80, 0.24],
            );
        }

        for t in &sim.targets {
            let f = t.hit_flash.clamp(0.0, 1.0);
            let col = [
                palette.target_color[0] * (1.0 - f) + palette.target_hit_color[0] * f,
                palette.target_color[1] * (1.0 - f) + palette.target_hit_color[1] * f,
                palette.target_color[2] * (1.0 - f) + palette.target_hit_color[2] * f,
            ];
            match sim.scenario.target_shape {
                TargetShape::Sphere => build_sphere(&mut verts, t.pos, t.radius, col, 16, 12),
                TargetShape::Box => build_box(&mut verts, t.pos, Vec3::splat(t.radius * 0.92), col),
                TargetShape::Capsule => build_capsule(&mut verts, t.pos, t.radius * 0.78, t.radius * 1.15, col),
            }
        }

        let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("arena_verts"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let bg = wgpu::Color {
            r: palette.floor_color[0] as f64 * 0.65,
            g: palette.floor_color[1] as f64 * 0.65,
            b: palette.floor_color[2] as f64 * 0.65,
            a: 1.0,
        };

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("arena_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(bg),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, vbuf.slice(..));
        pass.draw(0..verts.len() as u32, 0..1);
    }
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> (wgpu::TextureView, (u32, u32)) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("arena_depth"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    (tex.create_view(&Default::default()), (width, height))
}

fn push_quad(verts: &mut Vec<Vertex>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3, col: [f32; 3], kind: f32) {
    let va = Vertex { pos: a.to_array(), normal: n.to_array(), color: col, kind };
    let vb = Vertex { pos: b.to_array(), normal: n.to_array(), color: col, kind };
    let vc = Vertex { pos: c.to_array(), normal: n.to_array(), color: col, kind };
    let vd = Vertex { pos: d.to_array(), normal: n.to_array(), color: col, kind };
    verts.extend_from_slice(&[va, vb, vc, va, vc, vd]);
}

fn build_arena_box(verts: &mut Vec<Vertex>, w: f32, h: f32, d: f32) {
    let hw = w * 0.5 + 4.0;
    let y0 = 0.0;
    let y1 = h + 3.0;
    let z_back = -d - 1.0;
    let z_front = 8.0;
    let white = [1.0, 1.0, 1.0];

    // Floor (kind = 1)
    push_quad(verts, Vec3::new(-hw, y0, z_front), Vec3::new(hw, y0, z_front), Vec3::new(hw, y0, z_back), Vec3::new(-hw, y0, z_back), Vec3::Y, white, 1.0);
    // Ceiling
    push_quad(verts, Vec3::new(-hw, y1, z_back), Vec3::new(hw, y1, z_back), Vec3::new(hw, y1, z_front), Vec3::new(-hw, y1, z_front), -Vec3::Y, white, 1.0);
    // Back target wall (kind = 0)
    push_quad(verts, Vec3::new(-hw, y0, z_back), Vec3::new(hw, y0, z_back), Vec3::new(hw, y1, z_back), Vec3::new(-hw, y1, z_back), Vec3::Z, white, 0.0);
    // Left wall
    push_quad(verts, Vec3::new(-hw, y0, z_front), Vec3::new(-hw, y0, z_back), Vec3::new(-hw, y1, z_back), Vec3::new(-hw, y1, z_front), Vec3::X, white, 0.0);
    // Right wall
    push_quad(verts, Vec3::new(hw, y0, z_back), Vec3::new(hw, y0, z_front), Vec3::new(hw, y1, z_front), Vec3::new(hw, y1, z_back), -Vec3::X, white, 0.0);
    // Behind-player wall (prevents void when turning 180)
    push_quad(verts, Vec3::new(hw, y0, z_front), Vec3::new(-hw, y0, z_front), Vec3::new(-hw, y1, z_front), Vec3::new(hw, y1, z_front), -Vec3::Z, white, 0.0);
}

fn build_sphere(verts: &mut Vec<Vertex>, center: Vec3, r: f32, col: [f32; 3], slices: u32, stacks: u32) {
    use std::f32::consts::{PI, TAU};
    for s in 0..stacks {
        let p0 = PI * (s as f32 / stacks as f32) - PI * 0.5;
        let p1 = PI * ((s + 1) as f32 / stacks as f32) - PI * 0.5;
        for l in 0..slices {
            let t0 = TAU * (l as f32 / slices as f32);
            let t1 = TAU * ((l + 1) as f32 / slices as f32);
            let n00 = Vec3::new(p0.cos() * t0.cos(), p0.sin(), p0.cos() * t0.sin());
            let n10 = Vec3::new(p0.cos() * t1.cos(), p0.sin(), p0.cos() * t1.sin());
            let n11 = Vec3::new(p1.cos() * t1.cos(), p1.sin(), p1.cos() * t1.sin());
            let n01 = Vec3::new(p1.cos() * t0.cos(), p1.sin(), p1.cos() * t0.sin());
            verts.push(Vertex { pos: (center + n00 * r).to_array(), normal: n00.to_array(), color: col, kind: 2.0 });
            verts.push(Vertex { pos: (center + n10 * r).to_array(), normal: n10.to_array(), color: col, kind: 2.0 });
            verts.push(Vertex { pos: (center + n11 * r).to_array(), normal: n11.to_array(), color: col, kind: 2.0 });
            verts.push(Vertex { pos: (center + n00 * r).to_array(), normal: n00.to_array(), color: col, kind: 2.0 });
            verts.push(Vertex { pos: (center + n11 * r).to_array(), normal: n11.to_array(), color: col, kind: 2.0 });
            verts.push(Vertex { pos: (center + n01 * r).to_array(), normal: n01.to_array(), color: col, kind: 2.0 });
        }
    }
}

fn build_box(verts: &mut Vec<Vertex>, c: Vec3, h: Vec3, col: [f32; 3]) {
    let x0 = c.x - h.x; let x1 = c.x + h.x;
    let y0 = c.y - h.y; let y1 = c.y + h.y;
    let z0 = c.z - h.z; let z1 = c.z + h.z;
    push_quad(verts, Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1), Vec3::Z, col, 2.0);
    push_quad(verts, Vec3::new(x1, y0, z0), Vec3::new(x0, y0, z0), Vec3::new(x0, y1, z0), Vec3::new(x1, y1, z0), -Vec3::Z, col, 2.0);
    push_quad(verts, Vec3::new(x0, y0, z0), Vec3::new(x0, y0, z1), Vec3::new(x0, y1, z1), Vec3::new(x0, y1, z0), -Vec3::X, col, 2.0);
    push_quad(verts, Vec3::new(x1, y0, z1), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z0), Vec3::new(x1, y1, z1), Vec3::X, col, 2.0);
    push_quad(verts, Vec3::new(x0, y1, z1), Vec3::new(x1, y1, z1), Vec3::new(x1, y1, z0), Vec3::new(x0, y1, z0), Vec3::Y, col, 2.0);
    push_quad(verts, Vec3::new(x0, y0, z0), Vec3::new(x1, y0, z0), Vec3::new(x1, y0, z1), Vec3::new(x0, y0, z1), -Vec3::Y, col, 2.0);
}

fn build_capsule(verts: &mut Vec<Vertex>, c: Vec3, r: f32, half_h: f32, col: [f32; 3]) {
    use std::f32::consts::TAU;
    let slices = 16u32;
    let a = c - Vec3::Y * half_h;
    let b = c + Vec3::Y * half_h;
    for l in 0..slices {
        let t0 = TAU * (l as f32 / slices as f32);
        let t1 = TAU * ((l + 1) as f32 / slices as f32);
        let n0 = Vec3::new(t0.cos(), 0.0, t0.sin());
        let n1 = Vec3::new(t1.cos(), 0.0, t1.sin());
        let v00 = Vertex { pos: (a + n0 * r).to_array(), normal: n0.to_array(), color: col, kind: 2.0 };
        let v10 = Vertex { pos: (a + n1 * r).to_array(), normal: n1.to_array(), color: col, kind: 2.0 };
        let v11 = Vertex { pos: (b + n1 * r).to_array(), normal: n1.to_array(), color: col, kind: 2.0 };
        let v01 = Vertex { pos: (b + n0 * r).to_array(), normal: n0.to_array(), color: col, kind: 2.0 };
        verts.extend_from_slice(&[v00, v10, v11, v00, v11, v01]);
    }
    build_sphere(verts, a, r, col, 14, 8);
    build_sphere(verts, b, r, col, 14, 8);
}
