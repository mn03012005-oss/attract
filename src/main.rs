#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod data;
mod engine;
mod math;
mod ui;

use app::AppState;
use engine::renderer::ArenaRenderer;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowAttributes, WindowId};

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    arena_renderer: ArenaRenderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    cursor_locked: bool,
}

impl GpuState {
    fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .expect("Failed to create wgpu surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("No compatible GPU adapter found");
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("attract_device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .expect("Failed to create GPU device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoNoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);

        let arena_renderer = ArenaRenderer::new(&device, format, config.width, config.height);
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

        Self {
            window,
            surface,
            device,
            queue,
            config,
            arena_renderer,
            egui_ctx,
            egui_state,
            egui_renderer,
            cursor_locked: false,
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.arena_renderer.ensure_depth(&self.device, width, height);
    }

    fn sync_cursor_grab(&mut self, want_locked: bool) {
        if want_locked == self.cursor_locked {
            return;
        }
        if want_locked {
            let locked = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
            if locked.is_ok() {
                self.window.set_cursor_visible(false);
                self.cursor_locked = true;
            }
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
            self.cursor_locked = false;
        }
    }
}

struct AttractApp {
    gpu: Option<GpuState>,
    state: AppState,
    last_frame: Instant,
}

impl AttractApp {
    fn new() -> Self {
        Self {
            gpu: None,
            state: AppState::new(),
            last_frame: Instant::now(),
        }
    }
}

impl ApplicationHandler for AttractApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let attrs: WindowAttributes = Window::default_attributes()
                .with_title("Attract — Aim Trainer & Sensitivity Finder")
                .with_inner_size(LogicalSize::new(1360.0, 840.0))
                .with_min_inner_size(LogicalSize::new(980.0, 640.0));
            let window = Arc::new(event_loop.create_window(attrs).expect("create window failed"));
            self.gpu = Some(GpuState::new(window));
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.state.is_in_arena() && !self.state.play_paused {
                self.state.handle_raw_mouse_motion(delta.0, delta.1);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        // Pass events to egui unless actively playing unpaused in 3D arena
        let in_live_play = self.state.is_in_arena() && !self.state.play_paused;
        if !in_live_play {
            let resp = gpu.egui_state.on_window_event(&gpu.window, &event);
            if resp.repaint {
                gpu.window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                gpu.sync_cursor_grab(false);
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                gpu.resize(new_size.width, new_size.height);
            }
            WindowEvent::Focused(false) => {
                if self.state.is_in_arena() {
                    self.state.set_paused(true);
                    gpu.sync_cursor_grab(false);
                }
            }
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                if key_ev.state == ElementState::Pressed {
                    if let PhysicalKey::Code(code) = key_ev.physical_key {
                        match code {
                            KeyCode::Escape if self.state.is_in_arena() => {
                                let next = !self.state.play_paused;
                                self.state.set_paused(next);
                            }
                            KeyCode::KeyR if self.state.is_in_arena() => {
                                self.state.restart_current_round();
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if in_live_play {
                    self.state.handle_mouse_button(state == ElementState::Pressed);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.0001, 0.1);
                self.last_frame = now;
                let fps = 1.0 / dt;
                self.state.fps_smoothed = self.state.fps_smoothed * 0.92 + fps * 0.08;

                self.state.tick(dt);
                gpu.sync_cursor_grab(self.state.want_cursor_locked);

                let output = match gpu.surface.get_current_texture() {
                    Ok(tex) => tex,
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        let s = gpu.window.inner_size();
                        gpu.resize(s.width, s.height);
                        return;
                    }
                    Err(wgpu::SurfaceError::Timeout) => return,
                    Err(e) => {
                        eprintln!("Surface error: {e:?}");
                        return;
                    }
                };
                let color_view = output.texture.create_view(&Default::default());
                let mut encoder = gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("attract_encoder"),
                    });

                // 3D Arena render pass when in arena
                if let Some(sim) = self.state.arena.as_ref() {
                    gpu.arena_renderer.render(
                        &gpu.device,
                        &gpu.queue,
                        &mut encoder,
                        &color_view,
                        gpu.config.width,
                        gpu.config.height,
                        sim,
                        &self.state.settings.palette,
                    );
                } else {
                    // Clear background cleanly before egui menu pass
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("clear_pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.055,
                                    g: 0.066,
                                    b: 0.09,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        ..Default::default()
                    });
                }

                // egui overlay pass
                let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
                let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
                    self.state.render_ui(ctx);
                });
                gpu.egui_state
                    .handle_platform_output(&gpu.window, full_output.platform_output);
                let tris = gpu
                    .egui_ctx
                    .tessellate(full_output.shapes, full_output.pixels_per_point);
                for (id, delta) in &full_output.textures_delta.set {
                    gpu.egui_renderer
                        .update_texture(&gpu.device, &gpu.queue, *id, delta);
                }
                let screen_desc = egui_wgpu::ScreenDescriptor {
                    size_in_pixels: [gpu.config.width, gpu.config.height],
                    pixels_per_point: gpu.window.scale_factor() as f32,
                };
                gpu.egui_renderer
                    .update_buffers(&gpu.device, &gpu.queue, &mut encoder, &tris, &screen_desc);

                {
                    let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("egui_pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        ..Default::default()
                    });
                    let mut rpass = rpass.forget_lifetime();
                    gpu.egui_renderer.render(&mut rpass, &tris, &screen_desc);
                }
                for id in &full_output.textures_delta.free {
                    gpu.egui_renderer.free_texture(id);
                }

                gpu.queue.submit(std::iter::once(encoder.finish()));
                output.present();

                // Optional FPS cap
                let cap = self.state.settings.hud.fps_cap;
                if cap > 0 && self.state.is_in_arena() && !self.state.play_paused {
                    let target = Duration::from_secs_f64(1.0 / cap as f64);
                    let spent = now.elapsed();
                    if spent < target {
                        std::thread::sleep(target - spent);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let active = (self.state.is_in_arena() && !self.state.play_paused)
            || self.state.replay_playing;
        if active {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(33),
            ));
        }
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.window.request_redraw();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let mut app = AttractApp::new();
    event_loop.run_app(&mut app).expect("Event loop failed");
}
