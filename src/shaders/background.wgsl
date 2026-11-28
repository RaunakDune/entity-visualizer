// The void: faint stars, extremely tiny distant galaxies and a whisper of nebular haze.

struct FsIn {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> FsIn {
    let uv = vec2<f32>(f32((vid << 1u) & 2u), f32(vid & 2u));
    let ndc = uv * 2.0 - 1.0;
    var out: FsIn;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    return out;
}

fn view_dir(ndc: vec2<f32>) -> vec3<f32> {
    let far = G.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - G.cam_pos.xyz);
}

fn fbm(p: vec3<f32>) -> f32 {
    var a = 0.5;
    var q = p;
    var s = 0.0;
    for (var i = 0; i < 5; i = i + 1) {
        s = s + a * vnoise(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a = a * 0.5;
    }
    return s;
}

// Point stars from a 3D cell hash on the view direction.
fn stars(d: vec3<f32>, pix: f32) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    let density = G.bg2.z;
    for (var layer = 0; layer < 3; layer = layer + 1) {
        let scale = 60.0 * pow(2.2, f32(layer));
        let q = d * scale;
        let cell = vec3<i32>(floor(q));
        var seed = hash3(cell + vec3<i32>(layer * 1000));
        if rnd(&seed) > density { continue; }
        let sp = vec3<f32>(cell) + 0.2 + 0.6 * vec3<f32>(rnd(&seed), rnd(&seed), rnd(&seed));
        let sd = normalize(sp);
        let ang = length(d - sd);
        let radius = pix * (0.6 + 0.6 * rnd(&seed));
        let b = exp(-(ang * ang) / (radius * radius)) * pow(rnd(&seed), 3.0) / f32(layer + 1);
        let temp = rnd(&seed);
        let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.78, 1.0), temp);
        col = col + tint * b;
    }
    return col * G.bg.x;
}

// Tiny procedural galaxies: spirals and ellipticals at random orientations.
fn galaxies(d: vec3<f32>) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    let count = u32(G.bg.z);
    for (var i = 0u; i < count; i = i + 1u) {
        var seed = pcg(i * 9781u + u32(G.bg2.y) * 31u + 17u);
        let g = rnd_unit_vec(&seed);
        let size = G.bg.w * (0.25 + pow(rnd(&seed), 3.0) * G.bg2.w);
        let cd = dot(d, g);
        if cd < cos(size * 6.0) { continue; }

        // Local frame on the sky around the galaxy direction, with random roll.
        var up = vec3<f32>(0.0, 1.0, 0.0);
        if abs(g.y) > 0.9 { up = vec3<f32>(1.0, 0.0, 0.0); }
        let ex0 = normalize(cross(up, g));
        let ey0 = cross(g, ex0);
        let roll = rnd(&seed) * TAU;
        let ex = ex0 * cos(roll) + ey0 * sin(roll);
        let ey = -ex0 * sin(roll) + ey0 * cos(roll);
        let incl = 0.15 + 0.85 * rnd(&seed);

        var x = dot(d, ex) / size;
        var y = dot(d, ey) / (size * incl);
        let r = sqrt(x * x + y * y);
        let a = atan2(y, x);
        let spiral = rnd(&seed) < 0.7;
        let bright = 0.4 + rnd(&seed);
        let tight = 2.0 + 3.0 * rnd(&seed);

        var b = 0.0;
        let disk = exp(-r * 3.2);
        if spiral {
            let arms = 0.55 + 0.45 * cos(2.0 * a - tight * log(r + 0.02));
            b = disk * arms * 0.8 + exp(-r * r * 40.0) * 1.2;
        } else {
            b = exp(-r * r * 6.0) * 0.9 + exp(-r * r * 60.0);
        }
        let core_col = vec3<f32>(1.0, 0.86, 0.66);
        let arm_col = vec3<f32>(0.62, 0.72, 1.0);
        let c = mix(arm_col, core_col, exp(-r * 4.0));
        col = col + c * b * bright;
    }
    return col * G.bg.y;
}

@fragment
fn fs_main(in: FsIn) -> @location(0) vec4<f32> {
    let d = view_dir(in.ndc);
    // Angular size of one pixel, so stars stay pin-sharp at any resolution or FOV.
    let pix = length(view_dir(in.ndc + vec2<f32>(2.0 * G.resolution.z, 0.0)) - d);

    var col = stars(d, pix) + galaxies(d);

    let neb = fbm(d * 2.5 + vec3<f32>(0.0, 0.0, 0.003 * G.cam_pos.w));
    let neb2 = fbm(d * 5.0 + vec3<f32>(4.0));
    let haze = pow(max(neb - 0.45, 0.0), 2.0) * 4.0;
    col = col + mix(vec3<f32>(0.10, 0.05, 0.22), vec3<f32>(0.02, 0.10, 0.20), neb2) * haze * G.bg2.x;

    return vec4<f32>(col, 1.0);
}
