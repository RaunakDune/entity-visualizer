//! The egui control panel.

use egui::{CollapsingHeader, DragValue, Slider, Ui};

use crate::camera::Keyframe;
use crate::params::Scene;

pub struct UiState {
    pub playing: bool,
    pub time: f32,
    pub time_scale: f32,
    pub scene_path: String,
    pub status: String,
    pub capture_size: [u32; 2],
    pub capture_subframes: u32,
    /// Set by the UI; the app performs the action after the frame.
    pub request: Option<Request>,
    pub fps: f32,
}

pub enum Request {
    Save,
    Load,
    Capture,
}

impl UiState {
    pub fn new(scene_path: String) -> Self {
        Self {
            playing: true,
            time: 0.0,
            time_scale: 1.0,
            scene_path,
            status: String::new(),
            capture_size: [3840, 2160],
            capture_subframes: 16,
            request: None,
            fps: 0.0,
        }
    }
}

fn rgb(ui: &mut Ui, label: &str, c: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        egui::color_picker::color_edit_button_rgb(ui, c);
        ui.label(label);
    });
}

fn vec3(ui: &mut Ui, label: &str, v: &mut [f32; 3], speed: f32) {
    ui.horizontal(|ui| {
        for c in v.iter_mut() {
            ui.add(DragValue::new(c).speed(speed));
        }
        ui.label(label);
    });
}

pub fn panel(ui: &mut Ui, scene: &mut Scene, st: &mut UiState) {
    egui::Window::new("The Entity Swims Through the Void")
        .default_width(400.0)
        .min_width(400.0)
        .default_pos([12.0, 12.0])
        .show(ui.ctx(), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| contents(ui, scene, st));
        });
}

const REPO_URL: &str = "https://github.com/RaunakDune/entity-visualizer";

fn contents(ui: &mut Ui, scene: &mut Scene, st: &mut UiState) {
    ui.label(egui::RichText::new("By Raunak S").italics().strong());
    ui.label(format!("{:.0} fps, {:.1}M shards   [H] hide UI   [Space] play/pause", st.fps, scene.worms.shards_per_worm as f32 * 2e-6));

    CollapsingHeader::new("Playback").default_open(true).show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button(if st.playing { "Pause" } else { "Play" }).clicked() {
                st.playing = !st.playing;
            }
            if ui.button("Rewind").clicked() {
                st.time = 0.0;
            }
        });
        ui.add(Slider::new(&mut st.time, 0.0..=scene.timeline.duration).text("time (s)"));
        ui.add(Slider::new(&mut st.time_scale, -2.0..=4.0).text("speed"));
        ui.add(Slider::new(&mut scene.timeline.duration, 1.0..=600.0).text("duration (s)"));
        ui.add(Slider::new(&mut scene.timeline.fps, 12.0..=120.0).text("output fps"));
    });

    CollapsingHeader::new("Entities").default_open(true).show(ui, |ui| {
        let w = &mut scene.worms;
        ui.add(Slider::new(&mut w.shards_per_worm, 10_000..=8_000_000).logarithmic(true).text("shards / entity"));
        ui.add(Slider::new(&mut w.body_length, 1.0..=60.0).text("body length"));
        ui.add(Slider::new(&mut w.body_radius, 0.05..=3.0).text("body radius"));
        ui.add(Slider::new(&mut w.helix_radius, 0.0..=5.0).text("helix radius"));
        ui.add(Slider::new(&mut w.helix_turns, 0.0..=1.0).text("helix turns / unit"));
        ui.add(Slider::new(&mut w.twirl_speed, -3.0..=3.0).text("twirl speed"));
        ui.add(Slider::new(&mut w.swim_speed, -5.0..=5.0).text("swim speed"));
        ui.add(Slider::new(&mut w.meander_amp, 0.0..=10.0).text("meander amp"));
        ui.add(Slider::new(&mut w.meander_freq, 0.0..=0.5).text("meander freq"));
        ui.add(Slider::new(&mut w.wave_amp, 0.0..=2.0).text("wave amp"));
        ui.add(Slider::new(&mut w.wave_freq, 0.0..=5.0).text("wave freq"));
        ui.add(Slider::new(&mut w.body_twist, -3.0..=3.0).text("body twist"));
        ui.add(Slider::new(&mut w.twirl_chaos, 0.0..=2.0).text("twirl chaos"));
        ui.add(Slider::new(&mut w.chaos_speed, 0.0..=4.0).text("chaos speed"));
        ui.separator();
        ui.label("Entry angle");
        ui.add(Slider::new(&mut w.entry_yaw, -180.0..=180.0).text("yaw (deg)"));
        ui.add(Slider::new(&mut w.entry_pitch, -90.0..=90.0).text("pitch (deg)"));
        ui.add(Slider::new(&mut w.entry_roll, -180.0..=180.0).text("roll (deg)"));
        ui.add(Slider::new(&mut w.path_start, -200.0..=200.0).text("start position"));
        ui.separator();
        ui.label("Structure");
        ui.add(Slider::new(&mut w.density_variation, 0.0..=1.0).text("density variation"));
        ui.add(Slider::new(&mut w.density_scale, 0.05..=3.0).logarithmic(true).text("clump scale"));
        ui.add(Slider::new(&mut w.blob_count, 0..=40).text("blobs / entity"));
        ui.add(Slider::new(&mut w.blob_fraction, 0.0..=0.6).text("shards in blobs"));
        ui.add(Slider::new(&mut w.blob_size, 0.05..=2.0).text("blob size"));
        ui.add(Slider::new(&mut w.blob_speed, -5.0..=5.0).text("blob travel"));
        ui.separator();
        ui.label("Breaking off");
        ui.add(Slider::new(&mut w.shed_fraction, 0.0..=0.4).text("shards breaking off"));
        ui.add(Slider::new(&mut w.shed_lifetime, 0.5..=30.0).text("drift time (s)"));
        ui.add(Slider::new(&mut w.shed_speed, 0.0..=5.0).text("drift speed"));
        ui.separator();
        ui.add(Slider::new(&mut w.shard_size, 0.002..=0.2).logarithmic(true).text("shard size"));
        ui.add(Slider::new(&mut w.shard_size_var, 0.0..=1.0).text("size variation"));
        ui.add(Slider::new(&mut w.core_falloff, 0.05..=2.0).text("radial falloff"));
        ui.add(Slider::new(&mut w.spin_speed, 0.0..=5.0).text("shard spin"));
        ui.add(Slider::new(&mut w.drift, 0.0..=0.2).text("shard drift"));
        ui.add(Slider::new(&mut w.tail_shed, 0.0..=1.0).text("tail dust"));
        rgb(ui, "entity A tint", &mut w.tint_a);
        rgb(ui, "entity B tint", &mut w.tint_b);
    });

    CollapsingHeader::new("Glass optics").show(ui, |ui| {
        let o = &mut scene.optics;
        ui.add(Slider::new(&mut o.brightness, 0.0..=10.0).text("brightness"));
        ui.add(Slider::new(&mut o.opacity, 0.001..=1.0).logarithmic(true).text("opacity per shard"));
        ui.add(Slider::new(&mut o.ior, 1.0..=2.5).text("index of refraction"));
        ui.add(Slider::new(&mut o.dispersion, 0.0..=0.3).text("dispersion"));
        ui.add(Slider::new(&mut o.iridescence, 0.0..=3.0).text("iridescence"));
        ui.add(Slider::new(&mut o.fresnel_f0, 0.0..=1.0).text("fresnel F0"));
        ui.add(Slider::new(&mut o.glint_sharpness, 2.0..=2000.0).logarithmic(true).text("glint sharpness"));
        ui.add(Slider::new(&mut o.sparkle, 0.0..=20.0).text("sparkle"));
        ui.add(Slider::new(&mut o.env_strength, 0.0..=3.0).text("environment colour"));
        ui.add(Slider::new(&mut o.distance_fade, 0.0..=2.0).text("distance fade"));
        ui.separator();
        vec3(ui, "light 1 dir", &mut o.light0_dir, 0.01);
        rgb(ui, "light 1 colour", &mut o.light0_color);
        ui.add(Slider::new(&mut o.light0_intensity, 0.0..=20.0).text("light 1 intensity"));
        vec3(ui, "light 2 dir", &mut o.light1_dir, 0.01);
        rgb(ui, "light 2 colour", &mut o.light1_color);
        ui.add(Slider::new(&mut o.light1_intensity, 0.0..=20.0).text("light 2 intensity"));
    });

    CollapsingHeader::new("Void").show(ui, |ui| {
        let b = &mut scene.background;
        ui.add(Slider::new(&mut b.star_brightness, 0.0..=3.0).text("stars"));
        ui.add(Slider::new(&mut b.star_density, 0.0..=1.0).text("star density"));
        ui.add(Slider::new(&mut b.galaxy_brightness, 0.0..=3.0).text("galaxies"));
        ui.add(Slider::new(&mut b.galaxy_count, 0..=400).text("galaxy count"));
        ui.add(Slider::new(&mut b.galaxy_size, 0.0005..=0.05).logarithmic(true).text("galaxy size"));
        ui.add(Slider::new(&mut b.galaxy_spread, 0.0..=10.0).text("size spread"));
        ui.add(Slider::new(&mut b.nebula, 0.0..=2.0).text("nebula haze"));
        ui.add(DragValue::new(&mut scene.seed).prefix("seed "));
    });

    CollapsingHeader::new("Post").show(ui, |ui| {
        let p = &mut scene.post;
        ui.add(Slider::new(&mut p.exposure, 0.05..=10.0).logarithmic(true).text("exposure"));
        ui.add(Slider::new(&mut p.bloom_strength, 0.0..=3.0).text("bloom"));
        ui.add(Slider::new(&mut p.bloom_threshold, 0.0..=5.0).text("bloom threshold"));
        ui.add(Slider::new(&mut p.vignette, 0.0..=1.0).text("vignette"));
        ui.add(Slider::new(&mut p.grain, 0.0..=0.05).text("grain"));
        ui.add(Slider::new(&mut p.render_scale, 0.25..=2.0).text("render scale"));
        ui.add(Slider::new(&mut p.preview_subframes, 1..=16).text("preview motion blur"));
        ui.add(Slider::new(&mut p.shutter, 0.0..=1.0).text("shutter"));
    });

    CollapsingHeader::new("Camera").default_open(true).show(ui, |ui| {
        let cam = &mut scene.camera;
        ui.label("Drag: orbit. Right-drag: pan. Wheel: zoom.");
        ui.checkbox(&mut cam.follow, "follow the entities");
        ui.add(Slider::new(&mut cam.follow_point, 0.0..=1.0).text("look at (head to tail)"));
        let p = &mut cam.pose;
        ui.add(Slider::new(&mut p.fov_deg, 5.0..=120.0).text("fov"));
        ui.add(Slider::new(&mut p.roll, -180.0..=180.0).text("roll"));
        ui.add(Slider::new(&mut p.distance, 0.1..=200.0).logarithmic(true).text("distance"));
        ui.separator();
        ui.checkbox(&mut cam.use_keyframes, "play keyframe track");
        ui.horizontal(|ui| {
            if ui.button("Add keyframe here").clicked() {
                cam.keyframes.retain(|k| (k.time - st.time).abs() > 1e-3);
                cam.keyframes.push(Keyframe { time: st.time, pose: cam.pose });
                cam.sort_keyframes();
            }
            if ui.button("Clear").clicked() {
                cam.keyframes.clear();
            }
        });
        let mut remove = None;
        let mut jump = None;
        for (i, k) in cam.keyframes.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("t={:.2}s  dist {:.1}  fov {:.0}", k.time, k.pose.distance, k.pose.fov_deg));
                if ui.small_button("go").clicked() {
                    jump = Some(i);
                }
                if ui.small_button("x").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = jump {
            st.time = cam.keyframes[i].time;
            cam.pose = cam.keyframes[i].pose;
        }
        if let Some(i) = remove {
            cam.keyframes.remove(i);
        }
    });

    CollapsingHeader::new("File").default_open(true).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("scene");
            ui.text_edit_singleline(&mut st.scene_path);
        });
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                st.request = Some(Request::Save);
            }
            if ui.button("Load").clicked() {
                st.request = Some(Request::Load);
            }
            if ui.button("Reset to defaults").clicked() {
                *scene = Scene::default();
            }
        });
        ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut st.capture_size[0]).range(16..=16384));
            ui.label("x");
            ui.add(DragValue::new(&mut st.capture_size[1]).range(16..=16384));
            ui.add(DragValue::new(&mut st.capture_subframes).range(1..=64).suffix(" subframes"));
        });
        if ui.button("Capture still (PNG)").clicked() {
            st.request = Some(Request::Capture);
        }
        if !st.status.is_empty() {
            ui.label(&st.status);
        }
    });

    CollapsingHeader::new("About").show(ui, |ui| {
        ui.label(egui::RichText::new("The Entity Swims Through the Void").strong());
        ui.label("By Raunak S");
        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
        ui.hyperlink_to("Source code on GitHub", REPO_URL);
    });
}
