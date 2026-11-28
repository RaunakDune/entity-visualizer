// Shared declarations. This file is prepended to every other shader at load time.
// The layout of `Globals` must match `Globals` in src/params.rs exactly.

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,     // xyz = eye position, w = time (seconds)
    resolution: vec4<f32>,  // w, h, 1/w, 1/h
    body: vec4<f32>,        // body_length, body_radius, helix_radius, helix_turns (per unit length)
    motion: vec4<f32>,      // twirl_speed, swim_speed, meander_amp, meander_freq
    shard: vec4<f32>,       // shard_size, shard_size_var, shards_per_worm, core_falloff
    anim: vec4<f32>,        // spin_speed, drift, wave_amp, wave_freq
    optics: vec4<f32>,      // ior, dispersion, iridescence, brightness
    optics2: vec4<f32>,     // fresnel_f0, glint_sharpness, opacity, distance_fade
    tint_a: vec4<f32>,      // rgb, w = body_twist
    tint_b: vec4<f32>,      // rgb, w = env_strength
    light0_dir: vec4<f32>,  // xyz normalized, w = unused
    light0_col: vec4<f32>,  // rgb * intensity
    light1_dir: vec4<f32>,
    light1_col: vec4<f32>,
    bg: vec4<f32>,          // star_brightness, galaxy_brightness, galaxy_count, galaxy_size
    bg2: vec4<f32>,         // nebula, seed, star_density, galaxy_spread
    post: vec4<f32>,        // exposure, bloom_strength, bloom_threshold, vignette
    misc: vec4<f32>,        // accum_weight, grain, sparkle, tail_shed
    path_rot: mat4x4<f32>,  // rotation of the swim path (entry angle); column 1 = path "up"
    chaos: vec4<f32>,       // twirl_chaos, chaos_speed, density_var, density_scale
    blobs: vec4<f32>,       // blob_count, blob_fraction, blob_size, blob_speed
    shed: vec4<f32>,        // shed_fraction, shed_lifetime, shed_speed, path_start
};

@group(0) @binding(0) var<uniform> G: Globals;

const PI: f32 = 3.14159265358979;
const TAU: f32 = 6.28318530717959;

// ---------- hashing ----------

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// Uniform float in [0, 1). Advances the seed.
fn rnd(seed: ptr<function, u32>) -> f32 {
    *seed = pcg(*seed);
    return f32(*seed >> 8u) / 16777216.0;
}

fn rnd_unit_vec(seed: ptr<function, u32>) -> vec3<f32> {
    let z = rnd(seed) * 2.0 - 1.0;
    let a = rnd(seed) * TAU;
    let r = sqrt(max(0.0, 1.0 - z * z));
    return vec3<f32>(r * cos(a), r * sin(a), z);
}

fn hash3(p: vec3<i32>) -> u32 {
    let u = bitcast<vec3<u32>>(p);
    return pcg(u.x ^ pcg(u.y ^ pcg(u.z ^ u32(G.bg2.y))));
}

// ---------- worm geometry ----------
// Everything is a pure function of time, so any frame can be rendered independently.
// `axis`, `axis_frame` and `worm_center` are mirrored on the CPU in src/camera.rs (follow target).

// The shared swim path: along local +z with a slow meander, then rotated by the entry angle.
fn axis(p: f32) -> vec3<f32> {
    let a = G.motion.z;
    let f = G.motion.w;
    let local = vec3<f32>(
        a * (sin(p * f) + 0.5 * sin(p * f * 2.31 + 1.7)),
        a * 0.8 * (sin(p * f * 1.37 + 0.6) + 0.4 * sin(p * f * 3.1 + 2.2)),
        p
    );
    return (G.path_rot * vec4<f32>(local, 1.0)).xyz;
}

// Distance along the path of body coordinate s at time t.
fn path_pos(s: f32, t: f32) -> f32 {
    return G.motion.y * t + G.shed.w - s * G.body.x;
}

struct Frame {
    t: vec3<f32>,
    n: vec3<f32>,
    b: vec3<f32>,
};

fn axis_frame(p: f32) -> Frame {
    let t = normalize(axis(p + 0.05) - axis(p - 0.05));
    let n = normalize(cross(t, G.path_rot[1].xyz));
    let b = cross(t, n);
    return Frame(t, n, b);
}

// Body radius profile along s in [0, 1] (0 = head, 1 = tail tip).
fn body_profile(s: f32) -> f32 {
    let head = sqrt(clamp(s / 0.07, 0.0, 1.0));
    let tail = pow(clamp(1.0 - s, 0.0, 1.0), 0.85);
    return head * tail;
}

// Centerline of worm k (0 or 1) at body coordinate s, time t.
// Returns the position, and writes the helix radial direction into `radial`.
fn worm_center(k: f32, s: f32, t: f32, radial: ptr<function, vec3<f32>>) -> vec3<f32> {
    let L = G.body.x;
    let p = path_pos(s, t);
    let fr = axis_frame(p);
    // Helix phase is fixed in space (the body follows the path its head took),
    // plus a global twirl so the pair spins around each other over time.
    // Chaos: incommensurate wobbles, different for each worm, so the two strands
    // drift in and out of phase, speed up, slow down and change their spacing.
    let c = G.chaos.x;
    let ct = t * G.chaos.y;
    let wob = sin(0.37 * ct + p * 0.21 + k * 1.3) + 0.6 * sin(0.71 * ct - p * 0.13 + k * 4.1)
            + 0.3 * sin(1.31 * ct + p * 0.47 + k * 2.2);
    let theta = TAU * G.body.w * p + G.motion.x * t + k * PI + c * 1.1 * wob;
    let breathe = 1.0 + 0.15 * sin(0.7 * t + p * 0.31)
            + c * 0.4 * (sin(0.53 * ct + p * 0.29 + k * 2.7) + 0.5 * sin(1.1 * ct - p * 0.41 + k * 0.8));
    let rh = G.body.z * max(breathe, 0.1);
    let h = fr.n * cos(theta) + fr.b * sin(theta);
    *radial = h;
    // A travelling lateral wave down the body, like a swimming snake.
    let wave = G.anim.z * sin(G.anim.w * s * L - 2.5 * t) * s;
    let side = fr.n * -sin(theta) + fr.b * cos(theta);
    // Chaos also pushes each strand along the path, so the strands are not locked side by side.
    let surge = c * 0.35 * G.body.z * sin(0.43 * ct + p * 0.17 + k * 3.3);
    return axis(p) + h * rh + side * wave + fr.t * surge;
}

struct BodyFrame {
    center: vec3<f32>,
    n: vec3<f32>,
    b: vec3<f32>,
};

// Centerline point plus a cross-section frame that rotates with the helix.
fn body_frame(k: f32, s: f32, t: f32) -> BodyFrame {
    var radial: vec3<f32>;
    var r_tmp: vec3<f32>;
    let c = worm_center(k, s, t, &radial);
    let ds = 0.004;
    let tang = normalize(worm_center(k, max(s - ds, 0.0), t, &r_tmp) - worm_center(k, s + ds, t, &r_tmp));
    let n2 = normalize(radial - tang * dot(radial, tang));
    return BodyFrame(c, n2, cross(tang, n2));
}

// 3D value noise in [0, 1].
fn vnoise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    var acc = 0.0;
    for (var z = 0; z < 2; z = z + 1) {
        for (var y = 0; y < 2; y = y + 1) {
            for (var x = 0; x < 2; x = x + 1) {
                let o = vec3<i32>(x, y, z);
                let h = f32(hash3(i + o) >> 8u) / 16777216.0;
                let w = mix(1.0 - u, u, vec3<f32>(o));
                acc = acc + h * w.x * w.y * w.z;
            }
        }
    }
    return acc;
}
