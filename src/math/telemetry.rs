use crate::data::models::RunMetrics;

#[derive(Debug, Clone)]
pub struct AcquisitionState {
    pub start_t: f32,
    pub start_yaw: f32,
    pub start_pitch: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    pub target_r_deg: f32,
    pub max_proj: f32,
    pub total_dist: f32,
    pub dir_x: f32,
    pub dir_y: f32,
    pub prev_proj: f32,
    pub prev_speed: f32,
    pub last_undershoot_t: f32,
    pub slowing_before_target: bool,
    pub undershoot_count: u32,
    pub undershoot_deg: f32,
    pub perp_sq_sum: f32,
    pub perp_samples: u32,
}

impl AcquisitionState {
    pub fn new(t: f32, ay: f32, ap: f32, ty: f32, tp: f32, r_deg: f32) -> Self {
        let dx = angle_diff(ty, ay);
        let dy = tp - ap;
        let dist = (dx * dx + dy * dy).sqrt().max(0.01);
        Self {
            start_t: t,
            start_yaw: ay,
            start_pitch: ap,
            target_yaw: ty,
            target_pitch: tp,
            target_r_deg: r_deg,
            max_proj: 0.0,
            total_dist: dist,
            dir_x: dx / dist,
            dir_y: dy / dist,
            prev_proj: 0.0,
            prev_speed: 0.0,
            last_undershoot_t: -1.0,
            slowing_before_target: false,
            undershoot_count: 0,
            undershoot_deg: 0.0,
            perp_sq_sum: 0.0,
            perp_samples: 0,
        }
    }
}

pub fn angle_diff(target_deg: f32, current_deg: f32) -> f32 {
    let mut d = (target_deg - current_deg) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

#[derive(Debug, Default)]
pub struct TelemetryTracker {
    pub is_tracking: bool,
    pub active_acq: Option<AcquisitionState>,
    pub ttk_samples_ms: Vec<f32>,
    pub overshoot_samples_deg: Vec<f32>,
    pub overshoot_events: u32,
    pub total_acquisitions: u32,
    pub undershoot_count: u32,
    pub undershoot_deg_sum: f32,
    pub perp_err_sq_sum: f64,
    pub perp_err_samples: u64,
    pub track_err_sq_sum: f64,
    pub track_err_samples: u64,
    pub on_target_time: f32,
    pub total_time: f32,
    pub hits: u32,
    pub shots: u32,
    pub misses: u32,
    pub kills: u32,
    pub score: f32,
    // For smoothness / normalized jerk
    prev_t: Option<f32>,
    prev_yaw: f32,
    prev_pitch: f32,
    has_prev_vel: bool,
    prev_vx: f32,
    prev_vy: f32,
    jerk_sq_sum: f64,
    vel_sq_sum: f64,
    jerk_samples: u64,
}

impl TelemetryTracker {
    pub fn new(is_tracking: bool) -> Self {
        Self {
            is_tracking,
            ..Default::default()
        }
    }

    pub fn begin_acquisition(&mut self, t: f32, ay: f32, ap: f32, ty: f32, tp: f32, r_deg: f32) {
        self.active_acq = Some(AcquisitionState::new(t, ay, ap, ty, tp, r_deg));
    }

    pub fn record_frame(
        &mut self,
        t: f32,
        dt: f32,
        ay: f32,
        ap: f32,
        target: Option<(f32, f32, f32)>,
        on_target: bool,
    ) {
        self.total_time += dt.max(0.0);
        if on_target {
            self.on_target_time += dt.max(0.0);
        }

        // Compute polling-rate-independent angular velocity & jerk in ~20ms bins (50 Hz)
        if let Some(pt) = self.prev_t {
            let fdt = t - pt;
            if fdt >= 0.018 && fdt < 0.25 {
                let vx = angle_diff(ay, self.prev_yaw) / fdt;
                let vy = (ap - self.prev_pitch) / fdt;
                let speed = (vx * vx + vy * vy).sqrt();

                // Only compute acceleration once we have a real previous velocity sample
                if self.has_prev_vel && speed > 4.0 {
                    let ax = (vx - self.prev_vx) / fdt;
                    let ay_acc = (vy - self.prev_vy) / fdt;
                    let acc_mag = (ax * ax + ay_acc * ay_acc).sqrt();
                    self.jerk_sq_sum += (acc_mag as f64) * (acc_mag as f64);
                    self.vel_sq_sum += (speed as f64) * (speed as f64);
                    self.jerk_samples += 1;
                }

                // Update active flick acquisition geometry (capped & debounced undershoot detection)
                if let Some(acq) = self.active_acq.as_mut() {
                    if let Some((ty, tp, r_deg)) = target {
                        acq.target_yaw = ty;
                        acq.target_pitch = tp;
                        acq.target_r_deg = r_deg;
                    }
                    let rx = angle_diff(ay, acq.start_yaw);
                    let ry = ap - acq.start_pitch;
                    let proj = rx * acq.dir_x + ry * acq.dir_y;
                    let perp = (-rx * acq.dir_y + ry * acq.dir_x).abs();

                    if proj > acq.max_proj {
                        acq.max_proj = proj;
                    }
                    acq.perp_sq_sum += perp * perp;
                    acq.perp_samples += 1;

                    let gap = acq.total_dist - acq.target_r_deg - proj;
                    if gap > 0.6 && acq.prev_proj > 0.8 && acq.undershoot_count < 3 {
                        if speed < acq.prev_speed * 0.4 && acq.prev_speed > 24.0 {
                            acq.slowing_before_target = true;
                        } else if acq.slowing_before_target
                            && speed > 16.0
                            && proj > acq.prev_proj + 0.1
                            && (t - acq.last_undershoot_t) > 0.08
                        {
                            acq.undershoot_count += 1;
                            acq.undershoot_deg += gap.min(20.0);
                            acq.last_undershoot_t = t;
                            acq.slowing_before_target = false;
                        }
                    }
                    acq.prev_proj = proj;
                    acq.prev_speed = speed;
                }

                self.prev_vx = vx;
                self.prev_vy = vy;
                self.has_prev_vel = true;
                self.prev_t = Some(t);
                self.prev_yaw = ay;
                self.prev_pitch = ap;
            } else if fdt >= 0.25 {
                self.has_prev_vel = false;
                self.prev_t = Some(t);
                self.prev_yaw = ay;
                self.prev_pitch = ap;
            }
        } else {
            self.prev_t = Some(t);
            self.prev_yaw = ay;
            self.prev_pitch = ap;
        }

        // Tracking error relative to target center
        if let Some((ty, tp, _)) = target {
            if self.is_tracking {
                let ex = angle_diff(ty, ay);
                let ey = tp - ap;
                let err2 = (ex * ex + ey * ey) as f64;
                self.track_err_sq_sum += err2;
                self.track_err_samples += 1;
            }
        }
    }

    /// Call on kill (or confirmed hit acquisition) to finalize overshoot/undershoot/TTK.
    /// Returns `(ttk_ms, overshoot_deg, undershoot_deg)`.
    pub fn finish_acquisition(&mut self, t: f32) -> (f32, f32, f32) {
        let Some(acq) = self.active_acq.take() else {
            return (0.0, 0.0, 0.0);
        };
        let ttk_ms = ((t - acq.start_t) * 1000.0).clamp(20.0, 10_000.0);
        let overshoot_deg = (acq.max_proj - (acq.total_dist + acq.target_r_deg)).max(0.0);
        self.ttk_samples_ms.push(ttk_ms);
        self.overshoot_samples_deg.push(overshoot_deg);
        self.total_acquisitions += 1;
        if overshoot_deg > 0.15 {
            self.overshoot_events += 1;
        }
        self.undershoot_count += acq.undershoot_count;
        self.undershoot_deg_sum += acq.undershoot_deg;
        self.perp_err_sq_sum += acq.perp_sq_sum as f64;
        self.perp_err_samples += acq.perp_samples as u64;
        (ttk_ms, overshoot_deg, acq.undershoot_deg)
    }

    pub fn finalize(&self) -> RunMetrics {
        let accuracy = if self.is_tracking {
            if self.total_time > 1e-4 {
                (self.on_target_time / self.total_time).clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else if self.shots > 0 {
            (self.hits as f32 / self.shots as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let ttk_ms = if !self.ttk_samples_ms.is_empty() {
            let mut s = self.ttk_samples_ms.clone();
            s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            s[s.len() / 2]
        } else {
            0.0
        };

        let overshoot_deg = if !self.overshoot_samples_deg.is_empty() {
            self.overshoot_samples_deg.iter().sum::<f32>() / self.overshoot_samples_deg.len() as f32
        } else {
            0.0
        };

        let overshoot_rate = if self.total_acquisitions > 0 {
            self.overshoot_events as f32 / self.total_acquisitions as f32
        } else {
            0.0
        };

        let path_deviation_deg = if self.is_tracking {
            if self.track_err_samples > 0 {
                (self.track_err_sq_sum / self.track_err_samples as f64).sqrt() as f32
            } else {
                0.0
            }
        } else if self.perp_err_samples > 0 {
            (self.perp_err_sq_sum / self.perp_err_samples as f64).sqrt() as f32
        } else {
            0.0
        };

        // Smoothness 0..100: lower accel/velocity ratio => smoother motion
        let smoothness = if self.jerk_samples > 0 && self.vel_sq_sum > 1e-3 {
            let rms_acc = (self.jerk_sq_sum / self.jerk_samples as f64).sqrt();
            let rms_vel = (self.vel_sq_sum / self.jerk_samples as f64).sqrt().max(1.0);
            let norm_ratio = (rms_acc / rms_vel) as f32;
            (100.0 / (1.0 + norm_ratio * 0.065)).clamp(0.0, 100.0)
        } else {
            50.0
        };

        RunMetrics {
            score: self.score.max(0.0),
            accuracy,
            ttk_ms,
            overshoot_deg,
            overshoot_rate,
            undershoot_count: self.undershoot_count,
            undershoot_deg: self.undershoot_deg_sum,
            smoothness,
            path_deviation_deg,
            hits: self.hits,
            shots: self.shots,
            misses: self.misses,
            kills: self.kills,
            duration_sec: self.total_time,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_overshoot_and_perfect_line() {
        let mut tr = TelemetryTracker::new(false);
        tr.begin_acquisition(0.0, 0.0, 0.0, 10.0, 0.0, 1.0);
        // Move straight along yaw 0 -> 13.0 -> back to 10.0 (overshoot of ~2.0 deg)
        for i in 1..=20 {
            let t = i as f32 * 0.02;
            let yaw = if i <= 14 {
                i as f32 * (13.0 / 14.0)
            } else {
                13.0 - (i - 14) as f32 * (3.0 / 6.0)
            };
            tr.record_frame(t, 0.02, yaw, 0.0, Some((10.0, 0.0, 1.0)), (yaw - 10.0).abs() <= 1.0);
        }
        let (_ttk, over, _under) = tr.finish_acquisition(0.42);
        assert!(over > 1.5 && over < 2.5, "expected ~2.0 deg overshoot, got {over}");
        let m = tr.finalize();
        assert!(m.path_deviation_deg < 0.05, "straight line should have ~0 deviation");
    }

    #[test]
    fn smoothness_higher_for_steady_tracking_than_jitter() {
        let mut smooth = TelemetryTracker::new(true);
        let mut jitter = TelemetryTracker::new(true);
        for i in 0..100 {
            let t = i as f32 * 0.01;
            smooth.record_frame(t, 0.01, t * 20.0, 0.0, Some((t * 20.0, 0.0, 1.5)), true);
            let wob = if (i / 2) % 2 == 0 { 1.2 } else { -1.2 };
            jitter.record_frame(t, 0.01, t * 20.0 + wob, 0.0, Some((t * 20.0, 0.0, 1.5)), true);
        }
        let ms = smooth.finalize();
        let mj = jitter.finalize();
        assert!(
            ms.smoothness > mj.smoothness + 15.0,
            "smooth {} should beat jitter {}",
            ms.smoothness,
            mj.smoothness
        );
    }
}
