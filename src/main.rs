//! The Entity Swims Through the Void: two worm-like entities made of millions of glass shards, twirling like DNA through a dark void.
//!
//! Usage:
//!   entity-visualizer [--scene scene.json]                 interactive preview
//!   entity-visualizer render [options]                     offline PNG sequence
//!       --scene <file>       scene to render (default scene.json)
//!       --out <dir>          output folder (default frames)
//!       --width <px> --height <px>   (default 1920x1080)
//!       --fps <n>            (default: scene timeline fps)
//!       --start <s>          start time in seconds (default 0)
//!       --duration <s>       (default: scene timeline duration)
//!       --subframes <n>      motion-blur samples per frame (default 8)
//!   entity-visualizer write-default <file>                 write the default scene as JSON

mod app;
mod camera;
mod params;
mod renderer;
mod ui;

use std::path::PathBuf;
use std::time::Instant;

use egui_wgpu::wgpu;

use params::Scene;

fn arg<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
}

fn load_scene(path: &std::path::Path) -> Scene {
    if path.exists() {
        match Scene::load(path) {
            Ok(s) => return s,
            Err(e) => eprintln!("could not load scene, using defaults: {e}"),
        }
    }
    Scene::default()
}

pub fn headless_gpu() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
            apply_limit_buckets: false,
    }))
    .expect("no GPU adapter found");
    eprintln!("GPU: {}", adapter.get_info().name);
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("could not open GPU device")
}

fn render_sequence(args: &[String]) {
    let scene_path: PathBuf = arg(args, "--scene").unwrap_or_else(|| "scene.json".into());
    let scene = load_scene(&scene_path);
    let out: PathBuf = arg(args, "--out").unwrap_or_else(|| "frames".into());
    let w: u32 = arg(args, "--width").unwrap_or(1920);
    let h: u32 = arg(args, "--height").unwrap_or(1080);
    let fps: f32 = arg(args, "--fps").unwrap_or(scene.timeline.fps);
    let start: f32 = arg(args, "--start").unwrap_or(0.0);
    let duration: f32 = arg(args, "--duration").unwrap_or(scene.timeline.duration);
    let subframes: u32 = arg(args, "--subframes").unwrap_or(8);
    std::fs::create_dir_all(&out).expect("create output folder");

    let mut scene = scene;
    scene.timeline.fps = fps; // the shutter interval follows the output frame rate
    let (device, queue) = headless_gpu();
    let mut renderer = renderer::Renderer::new(&device);
    let frames = (duration * fps).round().max(1.0) as u32;
    let t0 = Instant::now();
    for f in 0..frames {
        let t = start + f as f32 / fps;
        let times = scene.subframe_times(t, subframes);
        let img = renderer::capture(&device, &queue, &mut renderer, &scene, &times, (w, h));
        let path = out.join(format!("frame_{f:05}.png"));
        img.save(&path).expect("write PNG");
        let el = t0.elapsed().as_secs_f32();
        let eta = el / (f + 1) as f32 * (frames - f - 1) as f32;
        eprint!("\rframe {}/{}  {:.2}s/frame  eta {:.0}s   ", f + 1, frames, el / (f + 1) as f32, eta);
    }
    eprintln!("\nDone. Encode with:");
    eprintln!(
        "  ffmpeg -framerate {fps} -i {}/frame_%05d.png -c:v libx264 -crf 14 -preset slow -pix_fmt yuv420p entity.mp4",
        out.display()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("render") => render_sequence(&args),
        Some("write-default") => {
            let path = PathBuf::from(args.get(2).map(String::as_str).unwrap_or("scene.json"));
            Scene::default().save(&path).expect("write scene");
            println!("wrote {}", path.display());
        }
        _ => {
            let scene_path: PathBuf = arg(&args, "--scene").unwrap_or_else(|| "scene.json".into());
            let scene = load_scene(&scene_path);
            app::run(scene, scene_path);
        }
    }
}
