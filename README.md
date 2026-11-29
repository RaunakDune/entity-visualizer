# The Entity Swims Through the Void

Two entities made of millions of glittering shards swim through a dark void, twisting around each other like a strand of DNA.

Written in Rust with wgpu (runs on DirectX 12, Vulkan or Metal). Every parameter and the
camera are controllable live, saved as JSON, and the same scene renders offline to a PNG
sequence for video.

## Build and run

Install Rust from https://rustup.rs, then in this folder:

```
cargo run --release
```

The first build takes a few minutes. Always use `--release`, because the debug build is much slower.

## Controls

| Input | Action |
| --- | --- |
| Left drag | Orbit the camera |
| Right drag | Pan the look-at point |
| Mouse wheel | Zoom |
| Space | Play or pause |
| H | Hide or show the control panel |

Every parameter is in the **The Entity Swims Through the Void** panel. **File > Save** writes `scene.json`, and
**Capture still** writes a high-resolution, motion-blurred PNG to `captures/`.

## Camera moves

1. Untick **play keyframe track**, scrub the time slider, and frame a shot with the mouse.
2. Click **Add keyframe here**. Repeat at other times.
3. Tick **play keyframe track** to fly the camera through the keyframes (Catmull-Rom spline).

Keyframes are saved in `scene.json`, so you can also write or generate camera paths by hand.
With **follow the entities** on, the camera position is relative to a point on the worms
(**look at** slides that point from the heads to the tails).

## Shaping the entities

Under **Entities** in the panel:

* **Twirl chaos** and **chaos speed** make the double helix irregular. The two strands drift
  in and out of phase, change spacing, and surge ahead of each other. At 0 you get a perfect
  helix.
* **Entry angle** (yaw, pitch, roll) sets the direction the worms swim in, and **start
  position** sets where along that path they are at time 0. With **follow the entities** off,
  a negative start position makes them swim in from a distance toward the centre of the view.
* **Structure**: **density variation** and **clump scale** carve gaps, wisps and thick/thin
  sections into the bodies. **Blobs** are dense knots of shards that pulse and travel slowly
  down each body.
* **Breaking off**: a fraction of shards detach, fly outward, tumble faster and fade over the
  **drift time**. The worms keep swimming, so the fragments trail behind them.

## Life

The **Life** section of the panel makes the entities feel more like creatures.

* **Thickness**: each entity has its own thickness and shard size, so one can be heavy and
  slow-looking while the other is thin and wiry.
* **Touching and merging**: the timeline is divided into windows a little longer than
  **lasts**. In each window, **touch chance** is the probability that the entities close in until
  their surfaces meet, and **merge chance** the probability that they fuse into one body for a
  moment, their colours mixing. **Body involved** sets how much of their length takes part, and
  **contact glow** lights up the moment of touching. The events are picked by the seed, so a scene
  always plays out the same way.
* **Breathing**: the bodies slowly swell and brighten, each at its own rate.
* **Heartbeat**: double pulses of light ("lub-dub") start at the head and travel to the tail.

## Beyond

The **Beyond** section suggests that the entities exist in more than three dimensions, or in
space that isn't flat. All of these are off by default. `scenes/otherworldly.json` turns them all
on at moderate levels; load it from the File section to see them together.

* **Fourth dimension**: **depth in 4D** gives the bodies extent in a fourth direction, w, and
  **4D rotation** turns them through the planes that mix w with x, y and z. The result is
  projected back into 3D, so parts of the bodies swell, shrink, fold through each other, or
  collapse into rings when their length points along w. **3D slice** shows only the part of each
  body that crosses our 3D slice of 4D space, so pieces appear and vanish as they turn.
* **Phasing**: segments of a body slip out of our space and reappear displaced, then return.
  Their shards cross over one at a time, so a segment dissolves in one place as it forms in the
  other.
* **Curved space**: negative **curvature** is hyperbolic: distant parts are squeezed toward a
  horizon they never reach. Positive curvature is spherical: distances grow too slowly and far
  parts wrap back around. **Swirl** twists space more the further it is from the entities.
* **Echoes**: fainter, colour-shifted ghost copies of the entities as they were a moment earlier,
  fanning out around them. **Echo detail** sets what fraction of the shards each echo draws,
  since every echo adds to the work the GPU does.

## Offline render

```
cargo run --release -- render --scene scene.json --out frames --width 3840 --height 2160 --fps 30 --duration 30 --subframes 16
ffmpeg -framerate 30 -i frames/frame_%05d.png -c:v libx264 -crf 14 -preset slow -pix_fmt yuv420p entity.mp4
```

`--subframes` averages that many renders spread across the shutter interval (the
`post.shutter` setting), which gives smooth motion blur on the glints. `--start` lets you render
a section. Each frame depends only on its own time value, so frames can be rendered in any order or
split across several runs.

`cargo run --release -- write-default scene.json` writes the default scene to start from.

## Shrinking the video and adding music

A 4K render straight from ffmpeg is large (a 30 s clip is about 1.4 GB). The scripts in
`scripts/` shrink it and add a soundtrack. Run them from the project folder. Every argument
is optional and falls back to the default shown in each script's header.

| Script | What it does |
| --- | --- |
| `scripts\compress_nvenc.bat [in] [out] [bitrate]` | HEVC on an NVIDIA GPU. Takes seconds. |
| `scripts\compress_x265.bat [in] [out] [bitrate]` | Two-pass HEVC on the CPU. Slightly better quality per MB, but slow at 4K. |
| `scripts\add_music.bat [video] [music] [out] [start]` | Adds music starting `start` seconds into the track, with a fade in and a fade out timed to the video's length. The video is copied without re-encoding. |
| `scripts\bluesky.bat [in] [music] [out] [bitrate] [start]` | Runs compress_nvenc and then add_music, producing a file under Bluesky's 300 MB limit. |

For example:

```
scripts\compress_nvenc.bat entity.mp4 entity_small.mp4 120M
scripts\add_music.bat entity_small.mp4 "Moonlight Sonata.mp3" entity_with_music.mp4 10
scripts\bluesky.bat entity.mp4 "Moonlight Sonata.mp3" entity_bluesky.mp4 75M 10
```

File size is roughly bitrate × duration, so a 30 s clip at 120M is about 450 MB and at 75M
about 280 MB. All scripts output HEVC tagged `hvc1` so the files also play on Apple devices.
The scripts need `ffmpeg` and `ffprobe` on your PATH. Music and video files are not
included in the repository.

## How it works

| File | Role |
| --- | --- |
| `src/shaders/common.wgsl` | Uniform block, hashing, the swim path and double-helix centerlines |
| `src/shaders/shards.wgsl` | Places and shades every shard |
| `src/shaders/background.wgsl` | Stars, procedural galaxies, faint nebula haze |
| `src/shaders/post.wgsl` | Motion-blur accumulation, bloom, ACES tonemap, grain |
| `src/params.rs` | All parameters (the JSON schema) and the packing into the GPU uniform |
| `src/camera.rs` | Orbit and follow camera, keyframe track |
| `src/renderer.rs` | wgpu pipelines and passes, PNG capture |
| `src/app.rs`, `src/ui.rs` | Window, input, egui panel |

* **No simulation state.** Shard *i* derives everything (which worm, position along the body,
  position in the cross-section, size, tumble axis, drift) from a hash of *i*, then evaluates
  the worm's centerline at time *t*. The vertex shader does all of this, so no per-particle
  buffers are needed and millions of shards cost almost no memory.
* **Double helix.** Both worms follow a shared meandering axis (rotated by the entry angle),
  offset by a helix whose phase is fixed in space, so each body follows the path its head took.
  A global twirl rotates the pair around each other. The two worms start half a turn apart,
  and chaos adds separate wobbles to each one's phase, radius and position along the path.
* **Life and Beyond.** These effects draw their random numbers from a second stream, so they
  never reshuffle the shard layout: with them all at 0, a scene looks exactly as it did before
  they existed. The 4D rotation and curved space are applied last, to the finished vertex
  positions, around the middle of the pair. Echoes are extra instances in the same draw call.
* **Structure.** Body shards are thinned by a noise field that moves along the body, and some
  shards belong to blobs instead of the tube. A shard that breaks off is placed where the body
  was when it detached, then carried away from that point, so no extra state is needed.
* **Glass.** Each shard is an irregular flattened tetrahedron, drawn with additive HDR
  blending, so its millions of transparent pieces need no sorting. The fragment shader
  computes Fresnel reflection, specular glints, per-wavelength refraction through the front
  and back faces (dispersion "fire"), and thin-film iridescence whose thickness flows through
  the body. That flow keeps the colour bands coherent instead of averaging out to white.
* **Void.** Stars come from a hashed 3D grid on the view direction and stay one pixel wide at
  any resolution. Galaxies are a few hundred procedural spirals and ellipticals, each only a
  few pixels across.

## Tuning notes

* With more shards, lower **opacity per shard** to keep the same overall brightness.
* **shard size** together with **size variation** sets the look, from fine glitter (small, low
  variation) to broken glass (larger, high variation).
* **dispersion** and **glint sharpness** control the rainbow sparkle. **iridescence** and
  **environment colour** control the colour that flows through the bodies.

## License

MIT. See [LICENSE](LICENSE).
