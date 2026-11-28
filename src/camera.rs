//! Camera: an orbit camera that can follow the worms, plus a keyframed track
//! (Catmull-Rom interpolated) for scripted, repeatable camera moves.

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::params::Scene;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CamPose {
    /// Degrees around the vertical axis.
    pub yaw: f32,
    /// Degrees above the horizon.
    pub pitch: f32,
    pub distance: f32,
    pub fov_deg: f32,
    /// Degrees of roll around the view direction.
    pub roll: f32,
    /// Offset of the look-at point from the follow target (or from the origin when not following).
    pub offset: [f32; 3],
}

impl Default for CamPose {
    fn default() -> Self {
        Self { yaw: 70.0, pitch: 14.0, distance: 14.0, fov_deg: 45.0, roll: 0.0, offset: [0.0; 3] }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: f32,
    pub pose: CamPose,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraRig {
    /// The pose used when the keyframe track is off (driven by the mouse).
    pub pose: CamPose,
    /// Look at the worms as they swim instead of a fixed point.
    pub follow: bool,
    /// Where along the bodies to look: 0 = heads, 1 = tail tips.
    pub follow_point: f32,
    pub use_keyframes: bool,
    pub keyframes: Vec<Keyframe>,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            pose: CamPose::default(),
            follow: true,
            follow_point: 0.4,
            use_keyframes: false,
            keyframes: Vec::new(),
        }
    }
}

/// CPU mirror of `axis()` in shaders/common.wgsl.
pub fn axis(scene: &Scene, p: f32) -> Vec3 {
    let a = scene.worms.meander_amp;
    let f = scene.worms.meander_freq;
    let local = Vec3::new(
        a * ((p * f).sin() + 0.5 * (p * f * 2.31 + 1.7).sin()),
        a * 0.8 * ((p * f * 1.37 + 0.6).sin() + 0.4 * (p * f * 3.1 + 2.2).sin()),
        p,
    );
    scene.path_rotation() * local
}

fn catmull_rom(p0: f32, p1: f32, p2: f32, p3: f32, u: f32) -> f32 {
    let u2 = u * u;
    let u3 = u2 * u;
    0.5 * ((2.0 * p1) + (-p0 + p2) * u + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * u3)
}

impl CamPose {
    fn to_array(self) -> [f32; 8] {
        [self.yaw, self.pitch, self.distance, self.fov_deg, self.roll, self.offset[0], self.offset[1], self.offset[2]]
    }
    fn from_array(a: [f32; 8]) -> Self {
        Self { yaw: a[0], pitch: a[1], distance: a[2], fov_deg: a[3], roll: a[4], offset: [a[5], a[6], a[7]] }
    }
}

impl CameraRig {
    /// Pose at time `t`: either the manual pose or the interpolated keyframe track.
    pub fn pose_at(&self, t: f32) -> CamPose {
        if !self.use_keyframes || self.keyframes.is_empty() {
            return self.pose;
        }
        let k = &self.keyframes;
        if k.len() == 1 || t <= k[0].time {
            return k[0].pose;
        }
        if t >= k[k.len() - 1].time {
            return k[k.len() - 1].pose;
        }
        let i = k.windows(2).position(|w| t >= w[0].time && t < w[1].time).unwrap_or(0);
        let get = |j: isize| k[j.clamp(0, k.len() as isize - 1) as usize].pose.to_array();
        let (a0, a1, a2, a3) = (get(i as isize - 1), get(i as isize), get(i as isize + 1), get(i as isize + 2));
        let span = (k[i + 1].time - k[i].time).max(1e-6);
        let u = (t - k[i].time) / span;
        let mut out = [0.0; 8];
        for c in 0..8 {
            out[c] = catmull_rom(a0[c], a1[c], a2[c], a3[c], u);
        }
        CamPose::from_array(out)
    }

    /// Keep keyframes sorted by time. Call after editing.
    pub fn sort_keyframes(&mut self) {
        self.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    pub fn target(&self, scene: &Scene, t: f32, pose: &CamPose) -> Vec3 {
        let base = if self.follow {
            let p = scene.worms.swim_speed * t + scene.worms.path_start - self.follow_point * scene.worms.body_length;
            axis(scene, p)
        } else {
            Vec3::ZERO
        };
        base + Vec3::from(pose.offset)
    }

    pub fn view_proj(&self, scene: &Scene, t: f32, aspect: f32) -> (Mat4, Vec3) {
        let pose = self.pose_at(t);
        let target = self.target(scene, t, &pose);
        let (yaw, pitch) = (pose.yaw.to_radians(), pose.pitch.to_radians().clamp(-1.55, 1.55));
        let dir = Vec3::new(pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos());
        let eye = target + dir * pose.distance.max(0.01);
        let fwd = (target - eye).normalize();
        let up = glam::Quat::from_axis_angle(fwd, pose.roll.to_radians()) * Vec3::Y;
        let view = glam::camera::rh::view::look_at_mat4(eye, target, up);
        let proj = glam::camera::rh::proj::directx::perspective(pose.fov_deg.clamp(1.0, 170.0).to_radians(), aspect, 0.05, 2000.0);
        (proj * view, eye)
    }
}
