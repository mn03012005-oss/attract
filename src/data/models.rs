use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AimStyle {
    Arm,
    Hybrid,
    Wrist,
}

impl AimStyle {
    pub fn label(self) -> &'static str {
        match self {
            AimStyle::Arm => "Arm",
            AimStyle::Hybrid => "Hybrid",
            AimStyle::Wrist => "Wrist",
        }
    }

    pub fn default_range_cm(self) -> (f32, f32) {
        match self {
            AimStyle::Arm => (38.0, 80.0),
            AimStyle::Hybrid => (25.0, 58.0),
            AimStyle::Wrist => (16.0, 42.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdsPreset {
    pub name: String,
    pub fov_deg: f32,
    pub default_coeff: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDef {
    pub id: String,
    pub name: String,
    /// Degrees rotated per raw mouse count at sens = 1.0
    pub yaw_deg_per_count: f32,
    /// Default horizontal FOV (degrees at 16:9)
    pub default_hfov_deg: f32,
    pub recommended_min_cm: f32,
    pub recommended_max_cm: f32,
    pub is_tactical: bool,
    pub ads_presets: Vec<AdsPreset>,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScenarioCategory {
    Flick,
    Static,
    Tracking,
    Precision,
    Switching,
    Pathing,
    Metronome,
    Reaction,
    CrosshairPlacement,
}

impl ScenarioCategory {
    pub fn all() -> &'static [ScenarioCategory] {
        &[
            ScenarioCategory::Flick,
            ScenarioCategory::Static,
            ScenarioCategory::Tracking,
            ScenarioCategory::Precision,
            ScenarioCategory::Switching,
            ScenarioCategory::Pathing,
            ScenarioCategory::Metronome,
            ScenarioCategory::Reaction,
            ScenarioCategory::CrosshairPlacement,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            ScenarioCategory::Flick => "Flick",
            ScenarioCategory::Static => "Static",
            ScenarioCategory::Tracking => "Tracking",
            ScenarioCategory::Precision => "Precision",
            ScenarioCategory::Switching => "Switching",
            ScenarioCategory::Pathing => "Pathing",
            ScenarioCategory::Metronome => "Metronome",
            ScenarioCategory::Reaction => "Reaction",
            ScenarioCategory::CrosshairPlacement => "Crosshair Placement",
        }
    }

    pub fn is_tracking(self) -> bool {
        matches!(self, ScenarioCategory::Tracking | ScenarioCategory::Pathing)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverBox {
    pub center: [f32; 3],
    pub half_extents: [f32; 3],
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::Hard => "Hard",
        }
    }

    pub fn radius_scale(self) -> f32 {
        match self {
            Difficulty::Easy => 1.25,
            Difficulty::Medium => 1.0,
            Difficulty::Hard => 0.78,
        }
    }

    pub fn speed_scale(self) -> f32 {
        match self {
            Difficulty::Easy => 0.78,
            Difficulty::Medium => 1.0,
            Difficulty::Hard => 1.28,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetShape {
    Sphere,
    Capsule,
    Box,
}

impl TargetShape {
    pub fn label(self) -> &'static str {
        match self {
            TargetShape::Sphere => "Sphere",
            TargetShape::Capsule => "Capsule",
            TargetShape::Box => "Box",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovementPattern {
    Static,
    Strafe,
    Sine,
    Bounce,
    Orbit,
}

impl MovementPattern {
    pub fn all() -> &'static [MovementPattern] {
        &[
            MovementPattern::Static,
            MovementPattern::Strafe,
            MovementPattern::Sine,
            MovementPattern::Bounce,
            MovementPattern::Orbit,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            MovementPattern::Static => "Static",
            MovementPattern::Strafe => "Reactive Strafe",
            MovementPattern::Sine => "Sine Wave",
            MovementPattern::Bounce => "3D Bounce",
            MovementPattern::Orbit => "Orbit",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: ScenarioCategory,
    pub builtin: bool,
    pub duration_sec: f32,
    /// Arena dimensions in meters (X width, Y height, Z depth)
    pub arena_size: [f32; 3],
    pub target_shape: TargetShape,
    pub target_radius: f32,
    pub target_hp: f32,
    pub max_targets: usize,
    /// Spawn bounds relative to arena center: [half_w, half_h, depth_variation]
    pub spawn_bounds: [f32; 3],
    pub movement: MovementPattern,
    pub speed: f32,
    pub accel: f32,
    pub direction_change_sec: f32,
    pub metronome_bpm: f32,
    pub score_per_hit: f32,
    pub miss_penalty: f32,
    pub require_fire_on_track: bool,
    /// Optional 3D cover walls/boxes for crosshair placement & angle holding drills
    #[serde(default)]
    pub cover_boxes: Vec<CoverBox>,
    /// Optional fixed head-height spawn spots ([x, y, z]) for pre-aim peeking bots
    #[serde(default)]
    pub peek_spots: Vec<[f32; 3]>,
    /// Draw horizontal head-level guide line (H-Line) across the 3D arena
    #[serde(default)]
    pub show_head_line: bool,
    /// Optional pack tag: "aimlab", "okiaimx", "spikeatlas", or ""
    #[serde(default)]
    pub pack: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub scenario_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrosshairSettings {
    pub show_lines: bool,
    pub length: f32,
    pub gap: f32,
    pub thickness: f32,
    pub show_dot: bool,
    pub dot_size: f32,
    pub outline: bool,
    pub color: [u8; 4],
}

impl Default for CrosshairSettings {
    fn default() -> Self {
        Self {
            show_lines: true,
            length: 7.0,
            gap: 3.0,
            thickness: 2.0,
            show_dot: true,
            dot_size: 2.0,
            outline: true,
            color: [45, 240, 210, 255],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemePalette {
    pub name: String,
    pub wall_color: [f32; 3],
    pub grid_color: [f32; 3],
    pub floor_color: [f32; 3],
    pub target_color: [f32; 3],
    pub target_hit_color: [f32; 3],
    pub accent_color: [u8; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSettings {
    pub enabled: bool,
    pub master_volume: f32,
    pub hit_volume: f32,
    pub hit_pitch_hz: f32,
    pub kill_volume: f32,
    pub kill_pitch_hz: f32,
    pub miss_volume: f32,
    pub metronome_volume: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            master_volume: 0.55,
            hit_volume: 0.45,
            hit_pitch_hz: 760.0,
            kill_volume: 0.65,
            kill_pitch_hz: 1120.0,
            miss_volume: 0.15,
            metronome_volume: 0.45,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudSettings {
    pub show_timer: bool,
    pub show_score: bool,
    pub show_accuracy: bool,
    pub show_fps: bool,
    pub show_polling_hz: bool,
    pub show_ideal_path: bool,
    pub hide_sens_in_finder: bool,
    pub fov_deg: f32,
    pub fps_cap: u32,
    pub aspect_lock_16_9: bool,
}

impl Default for HudSettings {
    fn default() -> Self {
        Self {
            show_timer: true,
            show_score: true,
            show_accuracy: true,
            show_fps: true,
            show_polling_hz: true,
            show_ideal_path: true,
            hide_sens_in_finder: true,
            fov_deg: 103.0,
            fps_cap: 0,
            aspect_lock_16_9: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile_id: String,
    pub crosshair: CrosshairSettings,
    pub palette: ThemePalette,
    pub audio: AudioSettings,
    pub hud: HudSettings,
    pub x_mult: f32,
    pub y_mult: f32,
    pub restart_key: String,
    pub fire_mouse_button: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub dpi: f32,
    pub preferred_game_id: String,
    pub aim_style: AimStyle,
    pub mousepad_width_cm: f32,
    pub active_cm_per_360: f32,
    pub created_at: DateTime<Utc>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Player 1".to_string(),
            dpi: 800.0,
            preferred_game_id: "valorant".to_string(),
            aim_style: AimStyle::Hybrid,
            mousepad_width_cm: 45.0,
            active_cm_per_360: 40.82,
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunMetrics {
    pub score: f32,
    pub accuracy: f32,
    pub ttk_ms: f32,
    pub overshoot_deg: f32,
    pub overshoot_rate: f32,
    pub undershoot_count: u32,
    pub undershoot_deg: f32,
    pub smoothness: f32,
    pub path_deviation_deg: f32,
    pub hits: u32,
    pub shots: u32,
    pub misses: u32,
    pub kills: u32,
    pub duration_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub id: String,
    pub profile_id: String,
    pub scenario_id: String,
    pub scenario_name: String,
    pub category: ScenarioCategory,
    pub finder_session_id: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub cm_per_360: f32,
    pub dpi: f32,
    pub metrics: RunMetrics,
    pub included: bool,
    pub has_replay: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayTargetSnapshot {
    pub id: u32,
    pub pos: [f32; 3],
    pub radius: f32,
    pub hp_ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaySample {
    pub t: f32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub firing: bool,
    pub on_target: bool,
    pub primary_target_yaw_deg: Option<f32>,
    pub primary_target_pitch_deg: Option<f32>,
    pub targets: Vec<ReplayTargetSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HitEvent {
    pub t: f32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub hit: bool,
    pub kill: bool,
    pub ttk_ms: f32,
    pub overshoot_deg: f32,
    pub undershoot_deg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayData {
    pub run_id: String,
    pub scenario_id: String,
    pub scenario_name: String,
    pub category: ScenarioCategory,
    pub fov_deg: f32,
    pub cm_per_360: f32,
    pub duration_sec: f32,
    pub arena_size: [f32; 3],
    pub target_shape: TargetShape,
    pub samples: Vec<ReplaySample>,
    pub events: Vec<HitEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinderWeights {
    pub flick_vs_tracking: f32, // 0.0 = pure tracking, 0.5 = balanced, 1.0 = pure flick
    pub score_w: f32,
    pub accuracy_w: f32,
    pub speed_w: f32,
    pub control_w: f32, // overshoot + undershoot
    pub smoothness_w: f32,
    pub deviation_w: f32,
}

impl Default for FinderWeights {
    fn default() -> Self {
        Self {
            flick_vs_tracking: 0.5,
            score_w: 1.0,
            accuracy_w: 0.85,
            speed_w: 0.6,
            control_w: 0.7,
            smoothness_w: 0.6,
            deviation_w: 0.55,
        }
    }
}

impl FinderWeights {
    pub fn tactical() -> Self {
        Self {
            flick_vs_tracking: 0.78,
            score_w: 0.9,
            accuracy_w: 1.0,
            speed_w: 0.55,
            control_w: 1.0,
            smoothness_w: 0.4,
            deviation_w: 0.6,
        }
    }

    pub fn tracking() -> Self {
        Self {
            flick_vs_tracking: 0.22,
            score_w: 1.0,
            accuracy_w: 0.9,
            speed_w: 0.35,
            control_w: 0.5,
            smoothness_w: 1.0,
            deviation_w: 0.9,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinderConfig {
    pub game_id: String,
    pub dpi: f32,
    pub aim_style: AimStyle,
    pub mousepad_width_cm: f32,
    pub min_cm_per_360: f32,
    pub max_cm_per_360: f32,
    pub exploration_rounds: usize,
    pub refinement_rounds: usize,
    pub round_duration_sec: f32,
    pub scenario_ids: Vec<String>,
    pub weights: FinderWeights,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinderSession {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub config: FinderConfig,
    pub run_ids: Vec<String>,
    pub estimated_cm_per_360: Option<f32>,
    pub sweet_spot_min_cm: Option<f32>,
    pub sweet_spot_max_cm: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct FinderCurvePoint {
    pub cm_per_360: f32,
    pub performance: f32,
    pub band_low: f32,
    pub band_high: f32,
    pub score_norm: f32,
    pub accuracy_norm: f32,
    pub deviation_norm: f32,
}

#[derive(Debug, Clone)]
pub struct FinderAnalysis {
    pub curve: Vec<FinderCurvePoint>,
    pub recommended_cm_per_360: f32,
    pub sweet_spot_min_cm: f32,
    pub sweet_spot_max_cm: f32,
    pub confidence: f32,
    pub included_runs: usize,
    pub total_runs: usize,
    pub points: Vec<(f32, f32, f32, f32, f32, bool)>, // (cm, perf, score_n, acc_n, dev_n, included)
}
