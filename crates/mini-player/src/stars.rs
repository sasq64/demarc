//! The star field behind the picker.

use std::time::Instant;

const STARS_WGSL: &str = include_str!("stars.wgsl");
const COUNT: u32 = 1500;
/// Widths of the repeating star cube per second.
const SPEED: f64 = 0.05;
/// Longest step, so the field does not jump after a pause.
const MAX_STEP: f64 = 0.1;

type Vec3 = [f64; 3];

struct Camera {
    position: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
}

impl Camera {
    /// Steer here: `right`, `up` and `forward` can be any orthonormal basis.
    fn advance(&mut self, dt: f64) {
        for (p, f) in self.position.iter_mut().zip(self.forward) {
            // Wrapped to the cube to keep its precision as an f32.
            *p = (*p + f * SPEED * dt).rem_euclid(1.0);
        }
    }

    fn uniform(&self, width: u32, height: u32) -> Vec<u8> {
        let (ahead, far) = reach(width as f64, height as f64);
        let window = [width as f64, height as f64, ahead, far];
        [self.position, self.right, self.up, self.forward]
            .iter()
            .flat_map(|v| [v[0], v[1], v[2], 0.0])
            .chain(window)
            .flat_map(|v| (v as f32).to_ne_bytes())
            .collect()
    }
}

/// How far ahead of the camera to centre the cube, and how far to see, for all
/// in view to fit the sphere inside the cube, whichever way the camera turns.
fn reach(width: f64, height: f64) -> (f64, f64) {
    let corner = width.hypot(height) / width.min(height);
    (0.5 / corner, 0.5 * corner.hypot(1.0) / corner)
}

pub struct Stars {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    camera: Camera,
    last: Instant,
}

impl Stars {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stars"),
            source: wgpu::ShaderSource::Wgsl(STARS_WGSL.into()),
        });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stars"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: add,
                        alpha: add,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stars"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stars"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            uniform,
            bind_group,
            camera: Camera {
                position: [0.0; 3],
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                forward: [0.0, 0.0, 1.0],
            },
            last: Instant::now(),
        }
    }

    pub fn update(&mut self, queue: &wgpu::Queue, width: u32, height: u32) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64().min(MAX_STEP);
        self.last = now;
        self.camera.advance(dt);
        queue.write_buffer(&self.uniform, 0, &self.camera.uniform(width, height));
    }

    /// Scaled by the pass' blend constant.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..4, 0..COUNT);
    }
}

#[cfg(test)]
#[path = "tests/stars_tests.rs"]
mod tests;
