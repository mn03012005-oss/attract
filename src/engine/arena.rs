use crate::data::models::{
    HitEvent, MovementPattern, ReplayData, ReplaySample, ReplayTargetSnapshot, RunMetrics,
    ScenarioDef, TargetShape,
};
use crate::math::telemetry::TelemetryTracker;
use glam::Vec3;
use rand::Rng;

pub const CAMERA_POS: Vec3 = Vec3::new(0.0, 1.7, 0.0);

#[derive(Debug, Clone)]
pub struct Target {
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub phase: f32,
    pub dir_timer: f32,
    pub hit_flash: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaEvent {
    Hit,
    Kill,
    Miss,
    MetronomeTick,
    RoundComplete,
}

pub struct ArenaSim {
    pub scenario: ScenarioDef,
    pub run_id: String,
    pub cm_per_360: f32,
    pub fov_deg: f32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub elapsed: f32,
    pub countdown: f32,
    pub targets: Vec<Target>,
    pub tracker: TelemetryTracker,
    pub firing_held: bool,
    pub finished: bool,
    pub samples: Vec<ReplaySample>,
    pub events: Vec<HitEvent>,
    next_id: u32,
    metronome_timer: f32,
    sample_timer: f32,
    tracking_sound_timer: f32,
    last_primary_id: Option<u32>,
}

impl ArenaSim {
    pub fn new(scenario: ScenarioDef, run_id: String, cm_per_360: f32, fov_deg: f32) -> Self {
        let is_tracking = scenario.category.is_tracking();
        let mut sim = Self {
            tracker: TelemetryTracker::new(is_tracking),
            scenario,
            run_id,
            cm_per_360,
            fov_deg,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            elapsed: 0.0,
            countdown: 1.5,
            targets: Vec::new(),
            firing_held: false,
            finished: false,
            samples: Vec::with_capacity(3000),
            events: Vec::new(),
            next_id: 1,
            metronome_timer: 0.0,
            sample_timer: 0.0,
            tracking_sound_timer: 0.0,
            last_primary_id: None,
        };
        sim.fill_targets();
        if let Some(t) = sim.targets.first() {
            let (ty, tp, r_deg) = world_to_angles(t.pos, t.radius);
            sim.tracker.begin_acquisition(0.0, 0.0, 0.0, ty, tp, r_deg);
            sim.last_primary_id = Some(t.id);
        }
        sim
    }

    pub fn wall_z(&self) -> f32 {
        -self.scenario.arena_size[2]
    }

    pub fn arena_center(&self) -> Vec3 {
        Vec3::new(0.0, CAMERA_POS.y + 0.6, self.wall_z() + 2.2)
    }

    pub fn look_dir(&self) -> Vec3 {
        angles_to_dir(self.yaw_deg, self.pitch_deg)
    }

    pub fn apply_mouse_delta(&mut self, dx: f32, dy: f32, deg_per_count: f32, x_mult: f32, y_mult: f32) {
        self.yaw_deg -= dx * deg_per_count * x_mult;
        self.pitch_deg = (self.pitch_deg - dy * deg_per_count * y_mult).clamp(-89.0, 89.0);
        // Wrap yaw cleanly into [-180, 180]
        if self.yaw_deg > 180.0 {
            self.yaw_deg -= 360.0;
        } else if self.yaw_deg < -180.0 {
            self.yaw_deg += 360.0;
        }
    }

    fn spawn_one(&mut self) {
        let mut rng = rand::thread_rng();
        let center = self.arena_center();
        let [hw, hh, hd] = self.scenario.spawn_bounds;
        let r = self.scenario.target_radius;

        let mut pos = center;
        if !self.scenario.peek_spots.is_empty() {
            let pick = rng.gen_range(0..self.scenario.peek_spots.len());
            pos = Vec3::from_array(self.scenario.peek_spots[pick]);
        } else {
            for _ in 0..16 {
                let cand = Vec3::new(
                    center.x + rng.gen_range(-hw..=hw),
                    (center.y + rng.gen_range(-hh..=hh)).max(r + 0.5),
                    center.z + rng.gen_range(-hd..=hd),
                );
                let min_gap = r * 2.55;
                if self.targets.iter().all(|t| t.pos.distance(cand) > min_gap) {
                    pos = cand;
                    break;
                }
                pos = cand;
            }
        }

        let dir_x = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
        let dir_y = if rng.gen_bool(0.5) { 0.6 } else { -0.6 };
        let speed = self.scenario.speed;
        let vel = match self.scenario.movement {
            MovementPattern::Static => Vec3::ZERO,
            MovementPattern::Strafe | MovementPattern::Sine => Vec3::new(dir_x * speed, 0.0, 0.0),
            MovementPattern::Bounce => Vec3::new(dir_x * speed, dir_y * speed * 0.7, 0.0).normalize_or_zero() * speed,
            MovementPattern::Orbit => Vec3::ZERO,
        };

        let id = self.next_id;
        self.next_id += 1;
        self.targets.push(Target {
            id,
            pos,
            vel,
            radius: r,
            hp: self.scenario.target_hp,
            max_hp: self.scenario.target_hp,
            phase: rng.gen_range(0.0..std::f32::consts::TAU),
            dir_timer: rng.gen_range(0.25..self.scenario.direction_change_sec.max(0.3)),
            hit_flash: 0.0,
        });
    }

    fn fill_targets(&mut self) {
        while self.targets.len() < self.scenario.max_targets {
            self.spawn_one();
        }
    }

    pub fn raycast_target_index(&self) -> Option<usize> {
        let dir = self.look_dir();
        // Check closest 3D cover wall distance so shots don't pierce walls in Pre-Aim arenas
        let mut wall_dist = f32::INFINITY;
        for cb in &self.scenario.cover_boxes {
            let c = Vec3::from_array(cb.center);
            let h = Vec3::from_array(cb.half_extents);
            if let Some(d) = intersect_aabb(CAMERA_POS, dir, c - h, c + h) {
                if d < wall_dist {
                    wall_dist = d;
                }
            }
        }

        let mut best: Option<(usize, f32)> = None;
        for (idx, t) in self.targets.iter().enumerate() {
            let hit = match self.scenario.target_shape {
                TargetShape::Sphere => intersect_sphere(CAMERA_POS, dir, t.pos, t.radius),
                TargetShape::Box => {
                    let half = Vec3::splat(t.radius * 0.92);
                    intersect_aabb(CAMERA_POS, dir, t.pos - half, t.pos + half)
                }
                TargetShape::Capsule => {
                    let half_h = t.radius * 1.15;
                    intersect_capsule_vertical(
                        CAMERA_POS,
                        dir,
                        t.pos - Vec3::Y * half_h,
                        t.pos + Vec3::Y * half_h,
                        t.radius * 0.78,
                    )
                }
            };
            if let Some(dist) = hit {
                if dist < wall_dist && best.map(|(_, bd)| dist < bd).unwrap_or(true) {
                    best = Some((idx, dist));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn primary_target(&self) -> Option<&Target> {
        let dir = self.look_dir();
        self.targets.iter().min_by(|a, b| {
            let da = (a.pos - CAMERA_POS).normalize_or_zero().dot(dir);
            let db = (b.pos - CAMERA_POS).normalize_or_zero().dot(dir);
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    pub fn fire_click(&mut self) -> Vec<ArenaEvent> {
        let mut out = Vec::new();
        if self.finished || self.countdown > 0.0 || self.scenario.category.is_tracking() {
            return out;
        }
        self.tracker.shots += 1;

        if let Some(idx) = self.raycast_target_index() {
            self.tracker.hits += 1;
            let t_id = self.targets[idx].id;
            self.targets[idx].hp -= 1.0;
            self.targets[idx].hit_flash = 1.0;
            self.tracker.score += self.scenario.score_per_hit;

            let killed = self.targets[idx].hp <= 0.0;
            let (ttk_ms, overshoot_deg, undershoot_deg) = if killed {
                self.tracker.kills += 1;
                self.tracker.finish_acquisition(self.elapsed)
            } else {
                (0.0, 0.0, 0.0)
            };

            self.events.push(HitEvent {
                t: self.elapsed,
                yaw_deg: self.yaw_deg,
                pitch_deg: self.pitch_deg,
                hit: true,
                kill: killed,
                ttk_ms,
                overshoot_deg,
                undershoot_deg,
            });

            if killed {
                self.targets.remove(idx);
                self.fill_targets();
                if let Some((nid, ty, tp, r_deg)) = self.primary_target().map(|next| {
                    let (ty, tp, r_deg) = world_to_angles(next.pos, next.radius);
                    (next.id, ty, tp, r_deg)
                }) {
                    self.tracker
                        .begin_acquisition(self.elapsed, self.yaw_deg, self.pitch_deg, ty, tp, r_deg);
                    self.last_primary_id = Some(nid);
                }
                out.push(ArenaEvent::Kill);
            } else {
                self.last_primary_id = Some(t_id);
                out.push(ArenaEvent::Hit);
            }
        } else {
            self.tracker.misses += 1;
            self.tracker.score = (self.tracker.score - self.scenario.miss_penalty).max(0.0);
            self.events.push(HitEvent {
                t: self.elapsed,
                yaw_deg: self.yaw_deg,
                pitch_deg: self.pitch_deg,
                hit: false,
                kill: false,
                ttk_ms: 0.0,
                overshoot_deg: 0.0,
                undershoot_deg: 0.0,
            });
            out.push(ArenaEvent::Miss);
        }
        out
    }

    pub fn step(&mut self, dt: f32) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        if self.finished {
            return events;
        }
        let dt = dt.clamp(0.0, 0.05);

        if self.countdown > 0.0 {
            self.countdown = (self.countdown - dt).max(0.0);
            return events;
        }

        self.elapsed += dt;
        let center = self.arena_center();
        let [hw, hh, _hd] = self.scenario.spawn_bounds;
        let speed = self.scenario.speed;
        let dir_change = self.scenario.direction_change_sec.max(0.25);
        let mut rng = rand::thread_rng();

        for t in &mut self.targets {
            t.hit_flash = (t.hit_flash - dt * 5.0).max(0.0);
            t.phase += dt;

            match self.scenario.movement {
                MovementPattern::Static => {}
                MovementPattern::Strafe => {
                    t.dir_timer -= dt;
                    if t.dir_timer <= 0.0 {
                        t.vel.x = if rng.gen_bool(0.5) { speed } else { -speed };
                        t.dir_timer = rng.gen_range(dir_change * 0.45..=dir_change * 1.45);
                    }
                    t.pos += t.vel * dt;
                    if t.pos.x > center.x + hw {
                        t.pos.x = center.x + hw;
                        t.vel.x = -speed.abs();
                    } else if t.pos.x < center.x - hw {
                        t.pos.x = center.x - hw;
                        t.vel.x = speed.abs();
                    }
                }
                MovementPattern::Sine => {
                    let freq = (speed / hw.max(2.0)).clamp(0.35, 2.2);
                    t.pos.x = center.x + (t.phase * freq).sin() * hw * 0.92;
                    t.pos.y = center.y + (t.phase * freq * 0.55).cos() * (hh * 0.25);
                }
                MovementPattern::Bounce => {
                    t.pos += t.vel * dt;
                    if t.pos.x > center.x + hw || t.pos.x < center.x - hw {
                        t.vel.x = -t.vel.x;
                        t.pos.x = t.pos.x.clamp(center.x - hw, center.x + hw);
                    }
                    if t.pos.y > center.y + hh || t.pos.y < (center.y - hh).max(t.radius + 0.5) {
                        t.vel.y = -t.vel.y;
                        t.pos.y = t
                            .pos
                            .y
                            .clamp((center.y - hh).max(t.radius + 0.5), center.y + hh);
                    }
                }
                MovementPattern::Orbit => {
                    let freq = (speed / hw.max(2.0)).clamp(0.45, 2.4);
                    t.pos.x = center.x + (t.phase * freq).sin() * hw * 0.85;
                    t.pos.y = center.y + (t.phase * freq * 1.4).sin() * hh * 0.72;
                    t.pos.z = center.z + (t.phase * freq * 0.7).cos() * 1.2;
                }
            }
        }

        let is_tracking = self.scenario.category.is_tracking();
        let hit_idx = self.raycast_target_index();
        let active_on_target = hit_idx.is_some()
            && (!is_tracking || !self.scenario.require_fire_on_track || self.firing_held);

        if is_tracking && active_on_target {
            if let Some(idx) = hit_idx {
                self.targets[idx].hit_flash = 0.65;
            }
            self.tracker.score += self.scenario.score_per_hit * dt * 10.0;
            self.tracking_sound_timer -= dt;
            if self.tracking_sound_timer <= 0.0 {
                self.tracking_sound_timer = 0.085;
                events.push(ArenaEvent::Hit);
            }
        } else if !is_tracking && self.scenario.target_hp > 1.5 && self.firing_held {
            // Automatic fire support for target switching
            self.tracking_sound_timer -= dt;
            if self.tracking_sound_timer <= 0.0 {
                self.tracking_sound_timer = 0.11;
                events.extend(self.fire_click());
            }
        }

        // Metronome pulse
        if self.scenario.metronome_bpm > 20.0 {
            let period = 60.0 / self.scenario.metronome_bpm;
            self.metronome_timer -= dt;
            if self.metronome_timer <= 0.0 {
                self.metronome_timer += period;
                events.push(ArenaEvent::MetronomeTick);
            }
        }

        let primary = self.primary_target().map(|t| (t.id, world_to_angles(t.pos, t.radius)));
        if let Some((pid, (ty, tp, r_deg))) = primary {
            if self.tracker.active_acq.is_none() && !is_tracking {
                self.tracker
                    .begin_acquisition(self.elapsed, self.yaw_deg, self.pitch_deg, ty, tp, r_deg);
                self.last_primary_id = Some(pid);
            }
        }

        self.tracker.record_frame(
            self.elapsed,
            dt,
            self.yaw_deg,
            self.pitch_deg,
            primary.map(|(_, ang)| ang),
            active_on_target,
        );

        // Record replay sample (~90 Hz cap keeps disk tiny and playback silky smooth)
        self.sample_timer -= dt;
        if self.sample_timer <= 0.0 {
            self.sample_timer = 1.0 / 90.0;
            self.samples.push(ReplaySample {
                t: self.elapsed,
                yaw_deg: self.yaw_deg,
                pitch_deg: self.pitch_deg,
                firing: self.firing_held,
                on_target: active_on_target,
                primary_target_yaw_deg: primary.map(|(_, (y, _, _))| y),
                primary_target_pitch_deg: primary.map(|(_, (_, p, _))| p),
                targets: self
                    .targets
                    .iter()
                    .map(|t| ReplayTargetSnapshot {
                        id: t.id,
                        pos: [t.pos.x, t.pos.y, t.pos.z],
                        radius: t.radius,
                        hp_ratio: (t.hp / t.max_hp.max(1.0)).clamp(0.0, 1.0),
                    })
                    .collect(),
            });
        }

        if self.elapsed >= self.scenario.duration_sec {
            self.finished = true;
            events.push(ArenaEvent::RoundComplete);
        }

        events
    }

    pub fn finalize_metrics(&self) -> RunMetrics {
        self.tracker.finalize()
    }

    pub fn build_replay(&self) -> ReplayData {
        ReplayData {
            run_id: self.run_id.clone(),
            scenario_id: self.scenario.id.clone(),
            scenario_name: self.scenario.name.clone(),
            category: self.scenario.category,
            fov_deg: self.fov_deg,
            cm_per_360: self.cm_per_360,
            duration_sec: self.elapsed.max(0.01),
            arena_size: self.scenario.arena_size,
            target_shape: self.scenario.target_shape,
            samples: self.samples.clone(),
            events: self.events.clone(),
        }
    }
}

pub fn angles_to_dir(yaw_deg: f32, pitch_deg: f32) -> Vec3 {
    let y = yaw_deg.to_radians();
    let p = pitch_deg.to_radians();
    Vec3::new(-y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()).normalize_or_zero()
}

pub fn world_to_angles(pos: Vec3, radius: f32) -> (f32, f32, f32) {
    let d = pos - CAMERA_POS;
    let dist = d.length().max(0.05);
    let yaw = (-d.x).atan2(-d.z).to_degrees();
    let pitch = (d.y / dist).clamp(-1.0, 1.0).asin().to_degrees();
    let r_deg = (radius / dist).clamp(0.0, 1.0).asin().to_degrees();
    (yaw, pitch, r_deg)
}

fn intersect_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.dot(oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    if t > 0.0 { Some(t) } else { None }
}

fn intersect_aabb(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;
    for i in 0..3 {
        if dir[i].abs() < 1e-6 {
            if origin[i] < min[i] || origin[i] > max[i] {
                return None;
            }
        } else {
            let inv = 1.0 / dir[i];
            let mut t1 = (min[i] - origin[i]) * inv;
            let mut t2 = (max[i] - origin[i]) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    if tmin > 0.0 { Some(tmin) } else { None }
}

fn intersect_capsule_vertical(
    origin: Vec3,
    dir: Vec3,
    a: Vec3,
    b: Vec3,
    radius: f32,
) -> Option<f32> {
    // Check end spheres + infinite cylinder clamped to [a.y, b.y]
    let mut best: Option<f32> = None;
    for end in [a, b] {
        if let Some(t) = intersect_sphere(origin, dir, end, radius) {
            best = Some(best.map_or(t, |cur| cur.min(t)));
        }
    }
    let ox = origin.x - a.x;
    let oz = origin.z - a.z;
    let qa = dir.x * dir.x + dir.z * dir.z;
    if qa > 1e-6 {
        let qb = 2.0 * (ox * dir.x + oz * dir.z);
        let qc = ox * ox + oz * oz - radius * radius;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc >= 0.0 {
            let t = (-qb - disc.sqrt()) / (2.0 * qa);
            if t > 0.0 {
                let y = origin.y + dir.y * t;
                if y >= a.y && y <= b.y {
                    best = Some(best.map_or(t, |cur| cur.min(t)));
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::presets::builtin_scenarios;

    #[test]
    fn angles_roundtrip_forward_and_side() {
        let d = angles_to_dir(0.0, 0.0);
        assert!((d - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-5);
        let (y, p, _) = world_to_angles(CAMERA_POS + d * 10.0, 0.4);
        assert!(y.abs() < 1e-3 && p.abs() < 1e-3);
    }

    #[test]
    fn raycast_hits_sphere_dead_center() {
        let sc = builtin_scenarios()[0].clone();
        let mut sim = ArenaSim::new(sc, "test".into(), 40.0, 103.0);
        sim.targets.clear();
        sim.targets.push(Target {
            id: 1,
            pos: CAMERA_POS + Vec3::new(0.0, 0.0, -10.0),
            vel: Vec3::ZERO,
            radius: 0.5,
            hp: 1.0,
            max_hp: 1.0,
            phase: 0.0,
            dir_timer: 1.0,
            hit_flash: 0.0,
        });
        sim.countdown = 0.0;
        assert_eq!(sim.raycast_target_index(), Some(0));
        let ev = sim.fire_click();
        assert_eq!(ev, vec![ArenaEvent::Kill]);
    }

    #[test]
    fn cover_wall_blocks_raycast_to_target_behind_wall() {
        let mut sc = builtin_scenarios()[0].clone();
        sc.cover_boxes.push(crate::data::models::CoverBox {
            center: [0.0, 1.7, -5.0],
            half_extents: [2.0, 2.0, 0.4],
            color: [0.2, 0.2, 0.2],
        });
        let mut sim = ArenaSim::new(sc, "wall_test".into(), 40.0, 103.0);
        sim.targets.clear();
        sim.targets.push(Target {
            id: 1,
            pos: CAMERA_POS + Vec3::new(0.0, 0.0, -10.0),
            vel: Vec3::ZERO,
            radius: 0.5,
            hp: 1.0,
            max_hp: 1.0,
            phase: 0.0,
            dir_timer: 1.0,
            hit_flash: 0.0,
        });
        assert_eq!(sim.raycast_target_index(), None);
    }
}
