// Glass shards. One instance = one shard = an irregular flattened tetrahedron.
// No vertex or instance buffers: everything is derived from instance_index and time.

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) seed: u32,
    @location(2) @interpolate(flat) info: vec4<f32>, // worm k, body s, radial fraction, merge weight
    @location(3) @interpolate(flat) fade: f32,       // brightness: shedding, breathing, pulses, echoes
    @location(4) @interpolate(flat) echo: f32,       // 0 for the entities, 1, 2, ... for their echoes
};

// Tetrahedron corners before jitter: a thin triangular sliver with a low apex.
fn base_corner(i: u32) -> vec3<f32> {
    switch i {
        case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
        case 1u: { return vec3<f32>(-0.5, 0.866, 0.0); }
        case 2u: { return vec3<f32>(-0.5, -0.866, 0.0); }
        default: { return vec3<f32>(0.0, 0.0, 0.28); }
    }
}

fn rotate(v: vec3<f32>, axis_: vec3<f32>, ang: f32) -> vec3<f32> {
    let c = cos(ang);
    let s = sin(ang);
    return v * c + cross(axis_, v) * s + axis_ * dot(axis_, v) * (1.0 - c);
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> VsOut {
    let n_per = u32(G.shard.z);
    let n_main = 2u * n_per;

    // Echoes: instances past the main set redraw a subset of the shards as they were
    // `echo_delay` seconds earlier (two delays for the second echo, and so on).
    var echo = 0u;
    var src = iid;
    if iid >= n_main {
        let m = max(u32(G.echo.w), 1u);
        let q = iid - n_main;
        echo = q / m + 1u;
        let stride = f32(n_main) / f32(m);
        src = min(u32(f32(q % m) * stride), n_main - 1u);
    }
    let t = G.cam_pos.w - f32(echo) * G.echo.y;

    let k_u = select(0u, 1u, src >= n_per);
    let k = f32(k_u);
    let local = src - k_u * n_per;
    let seed0 = u32(G.bg2.y);

    var seed = pcg(local * 2u + k_u + seed0 * 7919u);
    // A second stream for the newer effects, so turning them on leaves the shard layout as it was.
    var seed2 = pcg(seed ^ 0x9e3779b9u);

    // What kind of shard is this?
    //   blob: part of a dense knot inside the body
    //   shed: broke off the body and is drifting away
    //   body: everything else, thinned out by a density field so the body has voids and clumps
    let kind_r = rnd(&seed);
    let is_blob = kind_r < G.blobs.y && G.blobs.x >= 1.0;
    let is_shed = !is_blob && kind_r < G.blobs.y + G.shed.x;

    // Shed shards are evaluated at the moment they detached, then carried away from there.
    // Each repeats on its own cycle, so there is a steady stream of new fragments.
    var t_eval = t;
    var age = 0.0;
    var life = 1.0;
    if is_shed {
        life = G.shed.y * (0.6 + 0.8 * rnd(&seed));
        age = fract(t / life + rnd(&seed));
        t_eval = t - age * life;
    }

    var s = 1.0 - pow(1.0 - rnd(&seed), 0.7);
    let dust = rnd(&seed) < G.misc.w * s * s; // loose particles haloing the tail
    var rho = pow(rnd(&seed), G.shard.w);
    if dust { rho = rho * (1.0 + 3.0 * rnd(&seed)); }
    var phi = rnd(&seed) * TAU + G.tint_a.w * t_eval + s * 4.0;

    let thick_k = entity_thickness(k);

    var center: vec3<f32>;
    var outward: vec3<f32>;
    var prof: f32;
    var w_off = 0.0;
    if is_blob {
        // Pick one of the worm's blobs. Each drifts slowly down the body and pulses.
        let j = u32(rnd(&seed) * G.blobs.x);
        var bs = pcg(j * 131u + k_u * 977u + seed0 * 31u + 5u);
        let s_b = 0.06 + 0.88 * fract(rnd(&bs) + G.blobs.w * t * 0.004 * (0.5 + rnd(&bs)));
        let pb = body_profile(s_b);
        let pulse = 1.0 + 0.25 * sin(t * (0.8 + rnd(&bs)) + rnd(&bs) * TAU);
        let rad_b = G.blobs.z * G.body.y * thick_k * (0.3 + 0.7 * pb) * (0.5 + rnd(&bs)) * pulse;
        let off = rnd(&bs) * 0.8 * G.body.y * thick_k * pb;
        let ang_b = rnd(&bs) * TAU + t * 0.3 * (rnd(&bs) - 0.5);
        let fr = body_frame(k, s_b, t);
        let bc = fr.center + (fr.n * cos(ang_b) + fr.b * sin(ang_b)) * off;
        // Dense core, soft edge.
        let d = rnd_unit_vec(&seed);
        let rr = rad_b * pow(rnd(&seed), 0.75);
        center = bc + d * rr;
        outward = d;
        s = s_b;
        rho = 0.3;
        prof = pb;
        w_off = rr * (rnd(&seed2) * 2.0 - 1.0);
    } else {
        // Thickness varies along the body: swellings and pinches that slide toward the tail.
        let tn = vnoise(vec3<f32>(s * G.body.x * G.chaos.w * 0.6 - 0.12 * t, k * 31.0, 3.0));
        prof = body_profile(s) * mix(1.0, 0.45 + 1.1 * tn, G.chaos.z * 0.8);
        let fr = body_frame(k, s, t_eval);
        outward = fr.n * cos(phi) + fr.b * sin(phi);
        // Breathing and the heartbeat both swell the body a little.
        let swell = 1.0 + G.life.x * breath_wave(k, s, t_eval) + 0.08 * G.life.z * heartbeat(k, s, t_eval);
        let r = rho * prof * G.body.y * thick_k * max(swell, 0.2);
        // In 4D the cross-section is a sphere, not a disc: part of each shard's offset points
        // along w. Blend that in with the w depth so the 3D look is unchanged at 0.
        let hw = clamp(G.hyper.z, 0.0, 1.0);
        let psi = (rnd(&seed2) * 2.0 - 1.0) * PI * 0.5;
        center = fr.center + outward * r * mix(1.0, cos(psi), hw);
        w_off = r * sin(psi) * hw;
    }

    // Density field: noise moving along the body. Body shards in thin regions are dropped,
    // leaving gaps, wisps and clumps instead of a uniform tube.
    var keep = true;
    if !is_blob && !is_shed {
        let q = vec3<f32>(s * G.body.x * G.chaos.w, cos(phi) * rho * 1.5, sin(phi) * rho * 1.5 + k * 17.0)
              + vec3<f32>(-0.15 * t, 0.05 * t, 0.0);
        let n = vnoise(q) * 0.65 + vnoise(q * 2.3 + 7.0) * 0.35;
        let d0 = smoothstep(0.38, 0.62, n);
        let density = mix(1.0, d0 * d0, G.chaos.z);
        keep = rnd(&seed) < density;
    }

    // Slow drift so the shards shimmer and breathe rather than sitting rigidly.
    let dfreq = vec3<f32>(rnd(&seed), rnd(&seed), rnd(&seed)) * 1.5 + 0.3;
    let dph = vec3<f32>(rnd(&seed), rnd(&seed), rnd(&seed)) * TAU;
    let drift_amp = G.anim.y * (1.0 + select(0.0, 6.0, dust));
    center = center + sin(dfreq * t + dph) * drift_amp;

    // Broken-off shards: fly outward with some scatter, slowing down, fading as they go.
    var fade = 1.0;
    if is_shed {
        let elapsed = age * life;
        let dir = normalize(outward + rnd_unit_vec(&seed) * 0.8);
        let speed = G.shed.z * (0.4 + 1.2 * rnd(&seed));
        // Decelerating travel: distance grows like 1 - exp(-t).
        center = center + dir * speed * 2.0 * (1.0 - exp(-elapsed * 0.5));
        center = center + sin(dfreq * elapsed * 0.7 + dph) * 0.08 * elapsed;
        fade = pow(1.0 - age, 1.5) * smoothstep(0.0, 0.05, age);
    }

    // Phasing: the body is cut into segments. Now and then a segment slips out of our space
    // and reappears displaced, as if it had looped through another dimension, then returns.
    // Its shards cross over one by one, so the segment dissolves here as it forms there.
    if G.phase.x > 0.0 && !is_shed {
        let seg_len = max(G.phase.w, 0.02);
        let j = floor(s / seg_len);
        let dur = max(G.phase.y, 0.2);
        let win = dur * 2.0;
        let wi = floor(t / win);
        var ps = pcg(bitcast<u32>(i32(j)) * 2654435761u ^ pcg(bitcast<u32>(i32(wi)) * 40503u + k_u * 7u + seed0 * 13u + 3u));
        if rnd(&ps) < G.phase.x {
            let start = rnd(&ps) * (win - dur);
            let u = clamp((t - wi * win - start) / dur, 0.0, 1.0);
            let env = smoothstep(0.0, 0.3, u) * (1.0 - smoothstep(0.7, 1.0, u));
            let sl = fract(s / seg_len);
            let edge = smoothstep(0.0, 0.2, sl) * (1.0 - smoothstep(0.8, 1.0, sl));
            let off = rnd_unit_vec(&ps) * G.phase.z * (0.5 + rnd(&ps));
            let off_w = (rnd(&ps) * 2.0 - 1.0) * G.phase.z;
            let crossing = env * edge;
            if rnd(&seed2) < crossing {
                center = center + off;
                w_off = w_off + off_w * clamp(G.hyper.z, 0.0, 1.0);
            }
            // A shimmer while the segment is between places.
            fade = fade * (1.0 + 3.0 * crossing * (1.0 - crossing));
        }
    }

    // Shard size and tumbling orientation.
    let size_r = rnd(&seed);
    // Power-law sizes: mostly fine glitter, a few large facets.
    let size_f = mix(1.0, pow(size_r, 4.0), G.shard.y) * (0.35 + 0.65 * prof) * select(1.0, 0.5, dust);
    var size = G.shard.x * size_f * entity_shard_scale(k);
    if !keep { size = 0.0; }
    let rot_axis = rnd_unit_vec(&seed);
    let spin = select(1.0, 3.0, is_shed);
    let ang = rnd(&seed) * TAU + G.anim.x * t * (0.4 + rnd(&seed)) * spin;

    // Per-shard irregular corners. Draw the jitter in a fixed order so all 4 vertices agree.
    var jit: array<vec3<f32>, 4>;
    for (var j = 0u; j < 4u; j = j + 1u) {
        jit[j] = (vec3<f32>(rnd(&seed), rnd(&seed), rnd(&seed)) - 0.5) * 0.8;
    }
    let corner = base_corner(vid) + jit[vid];
    var world = center + rotate(corner * size, rot_axis, ang);

    // Into four dimensions and back, then through curved space. Both act around the pair's middle.
    let pivot = space_pivot(t);
    var rel = world - pivot;
    if G.hyper.z > 0.0 || G.hyper.x > 0.0 {
        // The two strands also spiral around each other through w.
        let w_helix = G.body.z * sin(TAU * G.body.w * path_pos(s, t) + 0.5 * t + k * PI) * clamp(G.hyper.z, 0.0, 1.0);
        var w_rot = 0.0;
        rel = hyper_project(rel, (w_off + w_helix) * max(G.hyper.z, 1.0), t, &w_rot);
        // Slicing: only shards near our 3D slice of 4D space are bright.
        if G.hyper2.x > 0.0 {
            let sw = G.hyper2.x;
            fade = fade * exp(-(w_rot * w_rot) / (sw * sw));
        }
    }
    world = pivot + curve_space(rel);

    // Echoes peel away from the body: each one sits further out, in a direction that
    // turns slowly so the ghosts fan around the entities.
    if echo > 0u {
        let fr = axis_frame(path_pos(s, t));
        let a = 0.35 * G.cam_pos.w + f32(echo) * 2.1 + k * PI;
        world = world + (fr.n * cos(a) + fr.b * sin(a)) * G.hyper2.y * f32(echo);
    }

    // Living light: breathing brightens the swell, the heartbeat sends pulses down the body,
    // and contact between the two entities glows.
    let ev = contact(s, t);
    fade = fade * (1.0 + 0.8 * G.life.x * breath_wave(k, s, t));
    fade = fade * (1.0 + G.life.z * heartbeat(k, s, t));
    // Merged stretches hold both bodies' shards, so halve their light to keep them from
    // blowing out; the glow belongs mostly to the moment of touching.
    fade = fade * (1.0 - 0.5 * ev.y) * (1.0 + G.life2.z * ev.x * (1.0 - 0.7 * ev.y));
    // Each echo is fainter than the last.
    fade = fade * pow(G.echo.z, f32(echo));

    var out: VsOut;
    out.clip = G.view_proj * vec4<f32>(world, 1.0);
    if !keep {
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); // outside the clip volume: culled
    }
    out.world = world;
    out.seed = seed;
    out.info = vec4<f32>(k, s, rho, ev.y);
    out.fade = max(fade, 0.0);
    out.echo = f32(echo);
    return out;
}

// A soft, slowly rotating colour environment the glass reflects and refracts.
fn env(d: vec3<f32>) -> vec3<f32> {
    let t = G.cam_pos.w;
    let band = d.y * 0.6 + d.x * 0.25 + 0.04 * t;
    let hue = 0.5 + 0.5 * cos(TAU * (band + vec3<f32>(0.0, 0.33, 0.67)));
    let mask = pow(0.5 + 0.5 * sin(d.x * 3.0 + d.z * 2.0 + 0.1 * t), 3.0);
    return hue * mask;
}

fn refract_or_reflect(i: vec3<f32>, n: vec3<f32>, eta: f32) -> vec3<f32> {
    let r = refract(i, n, eta);
    if dot(r, r) < 1e-6 {
        return reflect(i, n); // total internal reflection
    }
    return r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var seed = in.seed;
    let eye = G.cam_pos.xyz;
    let v = normalize(eye - in.world);

    // Flat face normal from screen-space derivatives, oriented toward the viewer.
    var n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    if dot(n, v) < 0.0 { n = -n; }
    let cosv = clamp(dot(n, v), 0.0, 1.0);

    let f0 = G.optics2.x;
    let fres = f0 + (1.0 - f0) * pow(1.0 - cosv, 5.0);

    // The back face of the shard: roughly opposite, randomly tilted. Gives each shard its own "fire".
    let nb = normalize(-n + (vec3<f32>(rnd(&seed), rnd(&seed), rnd(&seed)) - 0.5) * 0.9);

    let ior = G.optics.x;
    let disp = G.optics.y;
    var iors = vec3<f32>(ior - disp, ior, ior + disp);
    let sharp = G.optics2.y;

    var glint = vec3<f32>(0.0);
    var fire = vec3<f32>(0.0);
    var refr_env = vec3<f32>(0.0);
    var lights_dir = array<vec3<f32>, 2>(G.light0_dir.xyz, G.light1_dir.xyz);
    var lights_col = array<vec3<f32>, 2>(G.light0_col.rgb, G.light1_col.rgb);

    let refl = reflect(-v, n);
    for (var li = 0; li < 2; li = li + 1) {
        let L = lights_dir[li];
        glint = glint + lights_col[li] * pow(max(dot(refl, L), 0.0), sharp) * fres;
    }

    // Per-wavelength path through the shard: in through the front, out through the back.
    for (var c = 0; c < 3; c = c + 1) {
        let eta = iors[c];
        let t_in = refract_or_reflect(-v, n, 1.0 / eta);
        let t_out = refract_or_reflect(t_in, -nb, eta);
        var e = 0.0;
        for (var li = 0; li < 2; li = li + 1) {
            e = e + lights_col[li][c] * pow(max(dot(t_out, lights_dir[li]), 0.0), sharp * 0.35);
        }
        fire[c] = e;
        refr_env[c] = env(t_out)[c];
    }
    fire = fire * (1.0 - fres);

    // Thin-film iridescence: hue depends on film thickness and viewing angle. The thickness
    // flows smoothly through the body so colour forms coherent bands instead of averaging to white.
    let t = G.cam_pos.w;
    let flow = sin(in.info.y * 9.0 - t * 0.6 + in.info.x * 2.1 + in.info.z * 2.5)
             + 0.5 * sin(in.info.y * 23.0 + t * 0.9 + in.info.z * 5.0);
    let thick = 1.0 + 0.55 * flow + 0.25 * rnd(&seed);
    let cos_t = sqrt(max(0.0, 1.0 - (1.0 - cosv * cosv) / (ior * ior)));
    let phase = thick * cos_t * 2.0;
    let irid = 0.5 + 0.5 * cos(TAU * (phase + vec3<f32>(0.0, 0.33, 0.67)));

    // Where the entities merge, their colours mix.
    let own = select(G.tint_a.rgb, G.tint_b.rgb, in.info.x > 0.5);
    let other = select(G.tint_b.rgb, G.tint_a.rgb, in.info.x > 0.5);
    var tint = mix(own, other, 0.5 * in.info.w);
    // Echoes drift in hue, each a step further around the colour wheel.
    if in.echo > 0.0 {
        let ang = in.echo * G.hyper2.z * TAU;
        let kk = vec3<f32>(0.57735);
        tint = tint * cos(ang) + cross(kk, tint) * sin(ang) + kk * dot(kk, tint) * (1.0 - cos(ang));
        tint = max(tint, vec3<f32>(0.0));
    }
    let env_s = G.tint_b.w;

    // Inner glow: brighter toward the body core.
    let core = 1.0 - 0.7 * min(in.info.z, 1.0);
    // Each shard catches light differently; a few are much brighter than the rest.
    let r = rnd(&seed);
    let facet = 0.3 + 2.5 * r * r * r;

    // Body light: tinted glow, thin-film colour, and the environment seen through the glass.
    var body = tint * core * 0.3;
    body = body + irid * irid * (0.25 + fres) * G.optics.z;
    body = body + (env(refl) * fres + refr_env * (1.0 - fres) * 0.6) * env_s;
    body = body * facet;

    // Distance fade keeps far shards from piling up into flat white.
    let dist = length(eye - in.world);
    let fade = 1.0 / (1.0 + G.optics2.w * dist * dist * 0.01);

    // Body light is spread over millions of shards (scaled by opacity); glints are rare
    // and individually bright, so they are scaled separately by sparkle.
    let col = body * G.optics2.z + (glint + fire) * G.misc.z * 0.15;
    return vec4<f32>(col * G.optics.w * fade * in.fade, 0.0);
}
