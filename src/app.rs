//! Interactive preview window: winit event loop, swapchain, mouse camera and egui.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use egui_wgpu::wgpu;
use egui_winit::winit;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::params::Scene;
use crate::renderer::{self, Renderer};
use crate::ui::{self, Request, UiState};

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    srgb_format: wgpu::TextureFormat,
    renderer: Renderer,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
}

struct App {
    scene: Scene,
    ui: UiState,
    gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    show_ui: bool,
    last: Instant,
    frame_times: Vec<f32>,
    drag_left: bool,
    drag_right: bool,
    cursor: Option<(f64, f64)>,
}

pub fn run(scene: Scene, scene_path: PathBuf) {
    let event_loop = EventLoop::new().expect("event loop");
    let mut app = App {
        scene,
        ui: UiState::new(scene_path.display().to_string()),
        gpu: None,
        egui_ctx: egui::Context::default(),
        show_ui: true,
        last: Instant::now(),
        frame_times: Vec::new(),
        drag_left: false,
        drag_right: false,
        cursor: None,
    };
    event_loop.run_app(&mut app).expect("run app");
}

impl App {
    fn init_gpu(&mut self, event_loop: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("The Entity Swims Through the Void")
            .with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
            Box::new(event_loop.owned_display_handle()),
        ));
        let surface = instance.create_surface(window.clone()).expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("no GPU adapter found");
        eprintln!("GPU: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("open GPU device");

        // Configure the swapchain in a non-sRGB format (for egui) and also allow an sRGB view
        // of it, which the tonemapper writes through so it can output linear colour.
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        let srgb_format = format.add_srgb_suffix();
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: if srgb_format != format { vec![srgb_format] } else { vec![] },
        };
        surface.configure(&device, &config);

        let renderer = Renderer::new(&device);
        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
        self.gpu = Some(Gpu { window, surface, device, queue, config, srgb_format, renderer, egui_state, egui_renderer });
    }

    fn handle_request(&mut self) {
        let Some(req) = self.ui.request.take() else { return };
        let path = PathBuf::from(&self.ui.scene_path);
        self.ui.status = match req {
            Request::Save => match self.scene.save(&path) {
                Ok(()) => format!("saved {}", path.display()),
                Err(e) => e,
            },
            Request::Load => match Scene::load(&path) {
                Ok(s) => {
                    self.scene = s;
                    format!("loaded {}", path.display())
                }
                Err(e) => e,
            },
            Request::Capture => {
                let gpu = self.gpu.as_mut().unwrap();
                let [w, h] = self.ui.capture_size;
                let times = self.scene.subframe_times(self.ui.time, self.ui.capture_subframes);
                // A separate renderer so the preview's targets are not resized.
                let mut r = Renderer::new(&gpu.device);
                let img = renderer::capture(&gpu.device, &gpu.queue, &mut r, &self.scene, &times, (w, h));
                let _ = std::fs::create_dir_all("captures");
                let name = format!("captures/still_t{:08.3}.png", self.ui.time);
                match img.save(&name) {
                    Ok(()) => format!("saved {name}"),
                    Err(e) => e.to_string(),
                }
            }
        };
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.frame_times.push(dt);
        if self.frame_times.len() > 30 {
            self.frame_times.remove(0);
        }
        self.ui.fps = self.frame_times.len() as f32 / self.frame_times.iter().sum::<f32>().max(1e-6);
        if self.ui.playing {
            self.ui.time += dt * self.ui.time_scale;
            let d = self.scene.timeline.duration;
            if self.ui.time > d {
                self.ui.time -= d;
            }
            if self.ui.time < 0.0 {
                self.ui.time += d;
            }
        }
        // While the keyframe track plays, keep the manual pose in sync so editing starts from it.
        if self.scene.camera.use_keyframes && !self.scene.camera.keyframes.is_empty() {
            self.scene.camera.pose = self.scene.camera.pose_at(self.ui.time);
        }

        let gpu = self.gpu.as_mut().unwrap();
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let srgb_view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(gpu.srgb_format),
            ..Default::default()
        });
        let view = frame.texture.create_view(&Default::default());

        let s = self.scene.post.render_scale;
        let rw = ((gpu.config.width as f32 * s) as u32).max(16);
        let rh = ((gpu.config.height as f32 * s) as u32).max(16);
        let times = self.scene.subframe_times(self.ui.time, self.scene.post.preview_subframes);
        gpu.renderer.render(&gpu.device, &gpu.queue, &self.scene, &times, (rw, rh), &srgb_view, gpu.srgb_format);

        if self.show_ui {
            let raw = gpu.egui_state.take_egui_input(&gpu.window);
            let (scene, st) = (&mut self.scene, &mut self.ui);
            let out = self.egui_ctx.run_ui(raw, |ui| ui::panel(ui, scene, st));
            gpu.egui_state.handle_platform_output(&gpu.window, out.platform_output);
            let prims = self.egui_ctx.tessellate(out.shapes, out.pixels_per_point);
            let sd = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [gpu.config.width, gpu.config.height],
                pixels_per_point: out.pixels_per_point,
            };
            for (id, deltas) in &out.textures_delta.set {
                for delta in deltas.iter() {
                    gpu.egui_renderer.update_texture(&gpu.device, &gpu.queue, *id, delta);
                }
            }
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let extra = gpu.egui_renderer.update_buffers(&gpu.device, &gpu.queue, &mut enc, &prims, &sd);
            {
                let rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                let mut rp = rp.forget_lifetime();
                gpu.egui_renderer.render(&mut rp, &prims, &sd);
            }
            for id in &out.textures_delta.free {
                gpu.egui_renderer.free_texture(id);
            }
            gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
        }
        gpu.queue.present(frame);
        self.handle_request();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            self.init_gpu(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let consumed = self.show_ui && gpu.egui_state.on_window_event(&gpu.window, &event).consumed;
        let pointer_on_ui = self.show_ui && self.egui_ctx.egui_wants_pointer_input();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                gpu.config.width = size.width.max(1);
                gpu.config.height = size.height.max(1);
                gpu.surface.configure(&gpu.device, &gpu.config);
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::KeyboardInput { event, .. } if !consumed && event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::Space) => self.ui.playing = !self.ui.playing,
                    Key::Character(ref c) if c.eq_ignore_ascii_case("h") => self.show_ui = !self.show_ui,
                    _ => {}
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed && !pointer_on_ui;
                match button {
                    MouseButton::Left => self.drag_left = down,
                    MouseButton::Right => self.drag_right = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                if let Some((px, py)) = self.cursor {
                    let (dx, dy) = ((x - px) as f32, (y - py) as f32);
                    let pose = &mut self.scene.camera.pose;
                    if self.drag_left {
                        pose.yaw -= dx * 0.25;
                        pose.pitch = (pose.pitch + dy * 0.25).clamp(-89.0, 89.0);
                    }
                    if self.drag_right {
                        let yaw = pose.yaw.to_radians();
                        let k = pose.distance * 0.0015;
                        pose.offset[0] -= dx * k * yaw.cos();
                        pose.offset[2] += dx * k * yaw.sin();
                        pose.offset[1] += dy * k;
                    }
                }
                self.cursor = Some((x, y));
            }
            WindowEvent::MouseWheel { delta, .. } if !pointer_on_ui => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                let pose = &mut self.scene.camera.pose;
                pose.distance = (pose.distance * 0.9f32.powf(amount)).clamp(0.1, 500.0);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}
