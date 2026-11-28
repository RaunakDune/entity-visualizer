// Post-processing: subframe accumulation (motion blur), bloom chain, tonemapping.

@group(1) @binding(0) var tex_a: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(2) @binding(0) var tex_b: texture_2d<f32>;

struct FsIn {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> FsIn {
    let uv = vec2<f32>(f32((vid << 1u) & 2u), f32(vid & 2u));
    var out: FsIn;
    out.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

// Adds the current subframe into the accumulation buffer with weight 1/N.
@fragment
fn fs_accum(in: FsIn) -> @location(0) vec4<f32> {
    return textureSampleLevel(tex_a, samp, in.uv, 0.0) * G.misc.x;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Dual-Kawase style downsample.
fn down(uv: vec2<f32>) -> vec3<f32> {
    let ts = 1.0 / vec2<f32>(textureDimensions(tex_a));
    var c = textureSampleLevel(tex_a, samp, uv, 0.0).rgb * 4.0;
    c = c + textureSampleLevel(tex_a, samp, uv + vec2<f32>(-ts.x, -ts.y), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, uv + vec2<f32>(ts.x, -ts.y), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, uv + vec2<f32>(-ts.x, ts.y), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, uv + vec2<f32>(ts.x, ts.y), 0.0).rgb;
    return c / 8.0;
}

// First bloom level: soft-knee threshold so only bright glints bloom.
@fragment
fn fs_bright(in: FsIn) -> @location(0) vec4<f32> {
    let c = down(in.uv) * G.post.x;
    let l = luma(c);
    let th = G.post.z;
    let knee = th * 0.5;
    var soft = clamp(l - th + knee, 0.0, 2.0 * knee);
    soft = soft * soft / (4.0 * knee + 1e-4);
    let w = max(soft, l - th) / max(l, 1e-4);
    return vec4<f32>(c * w, 1.0);
}

@fragment
fn fs_down(in: FsIn) -> @location(0) vec4<f32> {
    return vec4<f32>(down(in.uv), 1.0);
}

@fragment
fn fs_up(in: FsIn) -> @location(0) vec4<f32> {
    let ts = 1.0 / vec2<f32>(textureDimensions(tex_a));
    var c = vec3<f32>(0.0);
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(-2.0 * ts.x, 0.0), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(2.0 * ts.x, 0.0), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(0.0, -2.0 * ts.y), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(0.0, 2.0 * ts.y), 0.0).rgb;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(-ts.x, -ts.y), 0.0).rgb * 2.0;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(ts.x, -ts.y), 0.0).rgb * 2.0;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(-ts.x, ts.y), 0.0).rgb * 2.0;
    c = c + textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(ts.x, ts.y), 0.0).rgb * 2.0;
    return vec4<f32>(c / 12.0, 1.0);
}

// ACES filmic fit (Narkowicz).
fn aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_composite(in: FsIn) -> @location(0) vec4<f32> {
    let hdr = textureSampleLevel(tex_a, samp, in.uv, 0.0).rgb * G.post.x;
    let bloom = textureSampleLevel(tex_b, samp, in.uv, 0.0).rgb;
    var c = hdr + bloom * G.post.y;
    c = aces(c);

    // Vignette.
    let q = in.uv - 0.5;
    c = c * (1.0 - G.post.w * dot(q, q) * 2.0);

    // Film grain / dither, which also hides banding in the dark void.
    var seed = pcg(u32(in.pos.x) + u32(in.pos.y) * 7919u + u32(G.cam_pos.w * 1000.0) * 131u);
    let n = rnd(&seed) + rnd(&seed) - 1.0;
    c = c + n * G.misc.y;

    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
