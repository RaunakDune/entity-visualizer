//! Every tweakable parameter of the scene. A `Scene` round-trips to JSON, so you can
//! edit `scene.json` by hand, generate it from a script, or save it from the UI.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::camera::CameraRig;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    /// Changes every random choice (shard layout, star field, galaxies).
    pub seed: u32,
    pub worms: WormParams,
    /// Breathing, heartbeat, per-entity thickness, and touch/merge events.
    pub life: LifeParams,
    /// Effects that suggest more than three dimensions: 4D rotation, phasing,
    /// curved space and echoes.
    pub beyond: BeyondParams,
    pub optics: OpticsParams,
    pub background: BackgroundParams,
    pub post: PostParams,
    pub camera: CameraRig,
    pub timeline: Timeline,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WormParams {
    /// Shards in each of the two worms.
    pub shards_per_worm: u32,
    pub body_length: f32,
    pub body_radius: f32,
    /// Distance of each worm from the shared axis (the double-helix radius).
    pub helix_radius: f32,
    /// Helix turns per world unit along the swim path.
    pub helix_turns: f32,
    /// How fast the pair spins around each other (radians per second).
    pub twirl_speed: f32,
    /// Forward swimming speed (world units per second).
    pub swim_speed: f32,
    pub meander_amp: f32,
    pub meander_freq: f32,
    /// Lateral snake-like wave travelling down each body.
    pub wave_amp: f32,
    pub wave_freq: f32,
    /// Rotation of each body's cross-section over time (radians per second).
    pub body_twist: f32,
    pub shard_size: f32,
    /// 0 = all shards the same size, 1 = sizes vary down to nearly zero.
    pub shard_size_var: f32,
    /// Exponent on the radial distribution. 0.5 fills the body evenly,
    /// lower values push shards to the skin, higher values pack the core.
    pub core_falloff: f32,
    /// Tumbling speed of individual shards.
    pub spin_speed: f32,
    /// Amplitude of each shard's slow wandering.
    pub drift: f32,
    /// Fraction of tail shards shed as loose dust.
    pub tail_shed: f32,
    pub tint_a: [f32; 3],
    pub tint_b: [f32; 3],

    /// How irregular the twirl is. 0 = perfect double helix.
    pub twirl_chaos: f32,
    /// How quickly the irregularities evolve.
    pub chaos_speed: f32,
    /// 0 = uniformly filled bodies, 1 = strong gaps and clumps.
    pub density_variation: f32,
    /// Spatial frequency of the gaps and clumps along the body (higher = smaller features).
    pub density_scale: f32,
    /// Dense knots of shards inside each body.
    pub blob_count: u32,
    /// Fraction of all shards that belong to blobs.
    pub blob_fraction: f32,
    /// Blob radius relative to the body radius.
    pub blob_size: f32,
    /// How fast blobs travel down the body.
    pub blob_speed: f32,
    /// Fraction of shards that break off and drift away.
    pub shed_fraction: f32,
    /// Seconds a broken-off shard takes to fade out.
    pub shed_lifetime: f32,
    /// How fast broken-off shards fly away.
    pub shed_speed: f32,
    /// Direction the worms swim in: degrees around the vertical axis.
    pub entry_yaw: f32,
    /// Degrees up (positive) or down (negative) from horizontal.
    pub entry_pitch: f32,
    /// Degrees of roll of the helix around the swim direction.
    pub entry_roll: f32,
    /// Where along the path the heads are at time 0. Negative values start the worms
    /// further back, so with "follow" off they swim in toward the origin.
    pub path_start: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OpticsParams {
    pub ior: f32,
    /// Spread of the index of refraction between red and blue. Drives the rainbow "fire".
    pub dispersion: f32,
    pub iridescence: f32,
    /// Overall shard brightness.
    pub brightness: f32,
    pub fresnel_f0: f32,
    /// Higher = smaller, sharper glints.
    pub glint_sharpness: f32,
    /// How much light each shard adds. With millions of shards this should be small.
    pub opacity: f32,
    pub distance_fade: f32,
    /// Strength of the coloured environment reflected/refracted by the glass.
    pub env_strength: f32,
    /// Multiplier on glints and fire.
    pub sparkle: f32,
    pub light0_dir: [f32; 3],
    pub light0_color: [f32; 3],
    pub light0_intensity: f32,
    pub light1_dir: [f32; 3],
    pub light1_color: [f32; 3],
    pub light1_intensity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundParams {
    pub star_brightness: f32,
    /// Probability that a sky cell contains a star (0..1).
    pub star_density: f32,
    pub galaxy_brightness: f32,
    pub galaxy_count: u32,
    /// Base angular radius of a galaxy, in radians.
    pub galaxy_size: f32,
    /// How much larger the rare big galaxies get.
    pub galaxy_spread: f32,
    pub nebula: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PostParams {
    pub exposure: f32,
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub vignette: f32,
    pub grain: f32,
    /// Internal resolution relative to the window in interactive mode.
    pub render_scale: f32,
    /// Motion-blur subframes in the interactive preview (offline renders set their own).
    pub preview_subframes: u32,
    /// Fraction of a frame interval the virtual shutter stays open (0 = no motion blur).
    pub shutter: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    pub duration: f32,
    pub fps: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            seed: 1,
            worms: WormParams::default(),
            life: LifeParams::default(),
            beyond: BeyondParams::default(),
            optics: OpticsParams::default(),
            background: BackgroundParams::default(),
            post: PostParams::default(),
            camera: CameraRig::default(),
            timeline: Timeline::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LifeParams {
    /// Body thickness of entity A relative to the shared body radius.
    pub thickness_a: f32,
    /// Body thickness of entity B relative to the shared body radius.
    pub thickness_b: f32,
    /// Shard size of entity A relative to the shared shard size.
    pub shard_scale_a: f32,
    pub shard_scale_b: f32,
    /// Chance, per event window, that the entities come together until their surfaces touch.
    pub touch_chance: f32,
    /// Chance, per event window, that they fully merge into one body for a moment.
    pub merge_chance: f32,
    /// Seconds a touch or merge lasts (event windows are 1.6x this long).
    pub event_duration: f32,
    /// How much of the body length is involved (0..1).
    pub event_extent: f32,
    /// Extra glow where the entities touch.
    pub contact_glow: f32,
    /// How much the bodies swell and brighten with each breath.
    pub breath_amount: f32,
    /// Breaths per second (entity B breathes a little faster).
    pub breath_rate: f32,
    /// Brightness of the heartbeat pulses.
    pub pulse_amount: f32,
    /// Heartbeats per second.
    pub pulse_rate: f32,
    /// Body lengths per second that a pulse travels from head to tail.
    pub pulse_speed: f32,
    /// Width of each pulse, as a fraction of the beat.
    pub pulse_width: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BeyondParams {
    /// How far the bodies rotate through the 4D planes (radians, roughly).
    pub rotation_4d: f32,
    pub rotation_speed: f32,
    /// How far the bodies extend into the fourth dimension. 0 keeps them flat in 3D.
    pub w_depth: f32,
    /// Distance of the 4D "camera" used to project back to 3D. Smaller = stronger swelling.
    pub projection_distance: f32,
    /// When above 0, only shards near our 3D slice of 4D space are bright, so the bodies
    /// appear and vanish as they move through the hidden dimension.
    pub slice_width: f32,
    /// Chance, per segment and window, that a body segment phases out and reappears elsewhere.
    pub phase_chance: f32,
    /// Seconds a phasing lasts.
    pub phase_duration: f32,
    /// How far a phased segment jumps.
    pub phase_distance: f32,
    /// Length of a phasing segment as a fraction of the body.
    pub phase_segment: f32,
    /// Curvature of space: positive is spherical, negative is hyperbolic, 0 is flat.
    pub curvature: f32,
    /// Scale over which the curvature acts.
    pub curve_radius: f32,
    /// Twist of space that grows with distance.
    pub swirl: f32,
    /// Number of delayed ghost copies.
    pub echo_count: u32,
    /// Seconds between echoes.
    pub echo_delay: f32,
    /// Brightness of each echo relative to the previous one.
    pub echo_falloff: f32,
    /// Fraction of the shards each echo draws (keeps echoes affordable).
    pub echo_density: f32,
    /// How far each echo sits from the one before it.
    pub echo_spread: f32,
    /// Hue shift per echo (fraction of the colour wheel).
    pub echo_hue: f32,
}

impl Default for LifeParams {
    fn default() -> Self {
        Self {
            thickness_a: 1.0,
            thickness_b: 1.0,
            shard_scale_a: 1.0,
            shard_scale_b: 1.0,
            touch_chance: 0.35,
            merge_chance: 0.2,
            event_duration: 4.0,
            event_extent: 0.35,
            contact_glow: 0.6,
            breath_amount: 0.12,
            breath_rate: 0.18,
            pulse_amount: 0.6,
            pulse_rate: 0.8,
            pulse_speed: 0.5,
            pulse_width: 0.05,
        }
    }
}

impl Default for BeyondParams {
    fn default() -> Self {
        Self {
            rotation_4d: 0.0,
            rotation_speed: 1.0,
            w_depth: 0.0,
            projection_distance: 16.0,
            slice_width: 0.0,
            phase_chance: 0.0,
            phase_duration: 3.0,
            phase_distance: 1.5,
            phase_segment: 0.12,
            curvature: 0.0,
            curve_radius: 6.0,
            swirl: 0.0,
            echo_count: 0,
            echo_delay: 0.6,
            echo_falloff: 0.5,
            echo_density: 0.25,
            echo_spread: 0.8,
            echo_hue: 0.12,
        }
    }
}

impl Default for WormParams {
    fn default() -> Self {
        Self {
            shards_per_worm: 1_500_000,
            body_length: 14.0,
            body_radius: 0.42,
            helix_radius: 1.1,
            helix_turns: 0.16,
            twirl_speed: 0.35,
            swim_speed: 1.2,
            meander_amp: 1.5,
            meander_freq: 0.07,
            wave_amp: 0.25,
            wave_freq: 0.9,
            body_twist: 0.4,
            shard_size: 0.075,
            shard_size_var: 0.9,
            core_falloff: 0.4,
            spin_speed: 0.6,
            drift: 0.012,
            tail_shed: 0.08,
            tint_a: [0.35, 0.75, 1.0],
            tint_b: [1.0, 0.45, 0.85],
            twirl_chaos: 0.5,
            chaos_speed: 1.0,
            density_variation: 0.9,
            density_scale: 0.55,
            blob_count: 7,
            blob_fraction: 0.12,
            blob_size: 0.9,
            blob_speed: 1.0,
            shed_fraction: 0.06,
            shed_lifetime: 7.0,
            shed_speed: 0.6,
            entry_yaw: 0.0,
            entry_pitch: 0.0,
            entry_roll: 0.0,
            path_start: 0.0,
        }
    }
}

impl Default for OpticsParams {
    fn default() -> Self {
        Self {
            ior: 1.5,
            dispersion: 0.06,
            iridescence: 1.0,
            brightness: 1.0,
            fresnel_f0: 0.04,
            glint_sharpness: 200.0,
            opacity: 0.007,
            distance_fade: 0.15,
            env_strength: 0.8,
            sparkle: 1.0,
            light0_dir: [0.4, 0.7, -0.5],
            light0_color: [1.0, 0.95, 0.9],
            light0_intensity: 4.0,
            light1_dir: [-0.6, -0.3, 0.7],
            light1_color: [0.55, 0.7, 1.0],
            light1_intensity: 2.0,
        }
    }
}

impl Default for BackgroundParams {
    fn default() -> Self {
        Self {
            star_brightness: 0.3,
            star_density: 0.035,
            galaxy_brightness: 0.25,
            galaxy_count: 160,
            galaxy_size: 0.0035,
            galaxy_spread: 3.0,
            nebula: 0.25,
        }
    }
}

impl Default for PostParams {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            bloom_strength: 0.6,
            bloom_threshold: 0.7,
            vignette: 0.35,
            grain: 0.004,
            render_scale: 1.0,
            preview_subframes: 1,
            shutter: 0.5,
        }
    }
}

impl Default for Timeline {
    fn default() -> Self {
        Self { duration: 30.0, fps: 30.0 }
    }
}

impl Scene {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Pack everything the shaders need for one (sub)frame at time `t`.
    pub fn globals(&self, t: f32, width: u32, height: u32, accum_weight: f32) -> Globals {
        let aspect = width as f32 / height.max(1) as f32;
        let (view_proj, eye) = self.camera.view_proj(self, t, aspect);
        let w = &self.worms;
        let o = &self.optics;
        let b = &self.background;
        let p = &self.post;
        let l = &self.life;
        let x = &self.beyond;
        let dir = |d: [f32; 3]| {
            let v = Vec3::from(d).normalize_or(Vec3::Y);
            [v.x, v.y, v.z, 0.0]
        };
        let col = |c: [f32; 3], i: f32| [c[0] * i, c[1] * i, c[2] * i, 0.0];
        Globals {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            cam_pos: [eye.x, eye.y, eye.z, t],
            resolution: [width as f32, height as f32, 1.0 / width as f32, 1.0 / height as f32],
            body: [w.body_length, w.body_radius, w.helix_radius, w.helix_turns],
            motion: [w.twirl_speed, w.swim_speed, w.meander_amp, w.meander_freq],
            shard: [w.shard_size, w.shard_size_var, w.shards_per_worm as f32, w.core_falloff],
            anim: [w.spin_speed, w.drift, w.wave_amp, w.wave_freq],
            optics: [o.ior, o.dispersion, o.iridescence, o.brightness],
            optics2: [o.fresnel_f0, o.glint_sharpness, o.opacity, o.distance_fade],
            tint_a: [w.tint_a[0], w.tint_a[1], w.tint_a[2], w.body_twist],
            tint_b: [w.tint_b[0], w.tint_b[1], w.tint_b[2], o.env_strength],
            light0_dir: dir(o.light0_dir),
            light0_col: col(o.light0_color, o.light0_intensity),
            light1_dir: dir(o.light1_dir),
            light1_col: col(o.light1_color, o.light1_intensity),
            bg: [b.star_brightness, b.galaxy_brightness, b.galaxy_count as f32, b.galaxy_size],
            bg2: [b.nebula, self.seed as f32, b.star_density, b.galaxy_spread],
            post: [p.exposure, p.bloom_strength, p.bloom_threshold, p.vignette],
            misc: [accum_weight, p.grain, o.sparkle, w.tail_shed],
            path_rot: Mat4::from_mat3(self.path_rotation()).to_cols_array_2d(),
            chaos: [w.twirl_chaos, w.chaos_speed, w.density_variation, w.density_scale],
            blobs: [w.blob_count as f32, w.blob_fraction, w.blob_size, w.blob_speed],
            shed: [w.shed_fraction, w.shed_lifetime.max(0.05), w.shed_speed, w.path_start],
            events: [l.touch_chance, l.merge_chance, l.event_duration, l.event_extent],
            entity: [l.thickness_a, l.thickness_b, l.shard_scale_a, l.shard_scale_b],
            hyper: [x.rotation_4d, x.rotation_speed, x.w_depth, x.projection_distance],
            hyper2: [x.slice_width, x.echo_spread, x.echo_hue, 0.0],
            phase: [x.phase_chance, x.phase_duration, x.phase_distance, x.phase_segment],
            curve: [x.curvature, x.curve_radius, x.swirl, 0.0],
            echo: [x.echo_count as f32, x.echo_delay, x.echo_falloff, self.instances_per_echo() as f32],
            life: [l.breath_amount, l.breath_rate, l.pulse_amount, l.pulse_rate],
            life2: [l.pulse_speed, l.pulse_width, l.contact_glow, 0.0],
        }
    }

    /// Shards drawn by each echo copy.
    pub fn instances_per_echo(&self) -> u32 {
        let main = self.worms.shards_per_worm.saturating_mul(2) as f32;
        (main * self.beyond.echo_density.clamp(0.0, 1.0)).ceil().max(1.0) as u32
    }

    /// Total shard instances to draw: both entities plus any echoes.
    pub fn instance_count(&self) -> u32 {
        let main = self.worms.shards_per_worm.saturating_mul(2);
        main.saturating_add(self.beyond.echo_count.saturating_mul(self.instances_per_echo()))
    }

    /// Rotation of the swim path from the entry angles.
    pub fn path_rotation(&self) -> Mat3 {
        let w = &self.worms;
        Mat3::from_rotation_y(w.entry_yaw.to_radians())
            * Mat3::from_rotation_x(-w.entry_pitch.to_radians())
            * Mat3::from_rotation_z(w.entry_roll.to_radians())
    }

    /// Times of the `n` motion-blur subframes for a frame centred at `t`.
    pub fn subframe_times(&self, t: f32, n: u32) -> Vec<f32> {
        let n = n.max(1);
        if n == 1 {
            return vec![t];
        }
        let open = self.post.shutter / self.timeline.fps.max(1.0);
        (0..n).map(|i| t + open * ((i as f32 + 0.5) / n as f32 - 0.5)).collect()
    }
}

/// GPU uniform block. Must match `struct Globals` in shaders/common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub cam_pos: [f32; 4],
    pub resolution: [f32; 4],
    pub body: [f32; 4],
    pub motion: [f32; 4],
    pub shard: [f32; 4],
    pub anim: [f32; 4],
    pub optics: [f32; 4],
    pub optics2: [f32; 4],
    pub tint_a: [f32; 4],
    pub tint_b: [f32; 4],
    pub light0_dir: [f32; 4],
    pub light0_col: [f32; 4],
    pub light1_dir: [f32; 4],
    pub light1_col: [f32; 4],
    pub bg: [f32; 4],
    pub bg2: [f32; 4],
    pub post: [f32; 4],
    pub misc: [f32; 4],
    pub path_rot: [[f32; 4]; 4],
    pub chaos: [f32; 4],
    pub blobs: [f32; 4],
    pub shed: [f32; 4],
    pub events: [f32; 4],
    pub entity: [f32; 4],
    pub hyper: [f32; 4],
    pub hyper2: [f32; 4],
    pub phase: [f32; 4],
    pub curve: [f32; 4],
    pub echo: [f32; 4],
    pub life: [f32; 4],
    pub life2: [f32; 4],
}
