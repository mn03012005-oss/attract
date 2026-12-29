use crate::data::models::{
    Difficulty, FinderConfig, FinderSession, FinderWeights, GameDef, PlaylistDef, Profile,
    ReplayData, RunRecord, ScenarioCategory, ScenarioDef, Settings,
};
use crate::data::presets::{
    builtin_games, builtin_playlists, builtin_scenarios, default_finder_scenarios,
};
use crate::data::Storage;
use crate::engine::arena::{ArenaEvent, ArenaSim};
use crate::engine::audio::AudioEngine;
use crate::math::finder::{generate_exploration_plan, pick_refinement_cm, FinderRoundPlan};
use crate::math::sens::deg_per_count;
use crate::ui::{
    accent, apply_theme, converter_ui, creator_ui, finder_ui, home, hud, practice_hub, replay_ui,
    settings_ui, stats_ui, training_ui,
};
use chrono::Utc;
use egui::{Color32, RichText};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PracticeTab {
    AimLab,
    AimPro,
    Okiaimx,
    PreAim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    FinderSetup,
    FinderResults,
    PracticeHub,
    Training,
    Converter,
    Replay,
    Creator,
    Stats,
    Settings,
}

#[derive(Debug, Clone)]
pub enum PlayQueue {
    Single,
    Playlist {
        name: String,
        scenario_ids: Vec<String>,
        current_idx: usize,
    },
    Finder {
        session_id: String,
        dpi: f32,
        plan: Vec<FinderRoundPlan>,
        current_idx: usize,
        total: usize,
        is_refinement: bool,
    },
}

pub struct ConverterState {
    pub source_game_id: String,
    pub target_game_id: String,
    pub source_sens: f32,
    pub source_dpi: f32,
    pub target_dpi: f32,
    pub custom_source_yaw: f32,
    pub custom_target_yaw: f32,
    pub hip_hfov_deg: f32,
    pub md_coeff: f32,
}

impl Default for ConverterState {
    fn default() -> Self {
        Self {
            source_game_id: "valorant".into(),
            target_game_id: "cs2".into(),
            source_sens: 0.4,
            source_dpi: 800.0,
            target_dpi: 800.0,
            custom_source_yaw: 0.022,
            custom_target_yaw: 0.022,
            hip_hfov_deg: 103.0,
            md_coeff: 0.0,
        }
    }
}

pub struct AppState {
    pub storage: Storage,
    pub audio: AudioEngine,
    pub games: Vec<GameDef>,
    pub builtin_scenarios: Vec<ScenarioDef>,
    pub custom_scenarios: Vec<ScenarioDef>,
    pub builtin_playlists: Vec<PlaylistDef>,
    pub custom_playlists: Vec<PlaylistDef>,
    pub settings: Settings,
    pub profiles: Vec<Profile>,
    pub runs: Vec<RunRecord>,
    pub finder_sessions: Vec<FinderSession>,

    pub screen: Screen,
    pub arena: Option<ArenaSim>,
    pub play_queue: Option<PlayQueue>,
    pub play_paused: bool,
    pub want_cursor_locked: bool,

    // Performance / polling telemetry
    pub fps_smoothed: f32,
    pub polling_hz_smoothed: f32,
    pub last_mouse_event: Option<Instant>,

    // Screen UI states
    pub finder_draft: FinderConfig,
    pub selected_finder_idx: usize,
    pub finder_timeline_limit: usize,
    pub finder_show_perf: bool,
    pub finder_show_score: bool,
    pub finder_show_acc: bool,
    pub finder_show_dev: bool,
    pub finder_show_band: bool,

    pub training_filter: Option<ScenarioCategory>,
    pub training_search: String,
    pub playlist_draft_name: String,
    pub playlist_draft_scenarios: Vec<String>,
    pub import_json_buf: String,

    pub converter: ConverterState,

    pub active_replay: Option<ReplayData>,
    pub replay_playing: bool,
    pub replay_time: f32,
    pub replay_speed: f32,
    pub replay_show_ideal: bool,
    pub replay_show_events: bool,

    pub creator_draft: ScenarioDef,
    pub creator_import_buf: String,

    pub new_profile_name: String,
    pub stats_selected_scenario: String,

    pub practice_tab: PracticeTab,
    pub practice_difficulty: Difficulty,
    pub preaim_show_head_line: bool,
    pub preaim_duration_sec: f32,

    pub toast: Option<(String, Instant)>,
    pub theme_dirty: bool,
}

impl AppState {
    pub fn new() -> Self {
        let storage = Storage::portable();
        let games = builtin_games();
        let builtin_scenarios = builtin_scenarios();
        let custom_scenarios = storage.load_custom_scenarios();
        let builtin_playlists = builtin_playlists();
        let custom_playlists = storage.load_custom_playlists();
        let settings = storage.load_settings();
        let profiles = storage.load_profiles();
        let runs = storage.load_runs();
        let finder_sessions = storage.load_finder_sessions();

        let active_p = profiles
            .iter()
            .find(|p| p.id == settings.active_profile_id)
            .cloned()
            .unwrap_or_else(|| profiles[0].clone());

        let finder_draft = FinderConfig {
            game_id: active_p.preferred_game_id.clone(),
            dpi: active_p.dpi,
            aim_style: active_p.aim_style,
            mousepad_width_cm: active_p.mousepad_width_cm,
            min_cm_per_360: 25.0,
            max_cm_per_360: 68.0,
            exploration_rounds: 10,
            refinement_rounds: 4,
            round_duration_sec: 20.0,
            scenario_ids: default_finder_scenarios(),
            weights: FinderWeights::default(),
        };

        let creator_draft = builtin_scenarios[0].clone();
        let stats_selected_scenario = builtin_scenarios[0].id.clone();

        Self {
            storage,
            audio: AudioEngine::new(),
            games,
            builtin_scenarios,
            custom_scenarios,
            builtin_playlists,
            custom_playlists,
            settings,
            profiles,
            runs,
            finder_sessions,
            screen: Screen::Home,
            arena: None,
            play_queue: None,
            play_paused: false,
            want_cursor_locked: false,
            fps_smoothed: 60.0,
            polling_hz_smoothed: 0.0,
            last_mouse_event: None,
            finder_draft,
            selected_finder_idx: 0,
            finder_timeline_limit: usize::MAX,
            finder_show_perf: true,
            finder_show_score: true,
            finder_show_acc: true,
            finder_show_dev: false,
            finder_show_band: true,
            training_filter: None,
            training_search: String::new(),
            playlist_draft_name: String::new(),
            playlist_draft_scenarios: Vec::new(),
            import_json_buf: String::new(),
            converter: ConverterState::default(),
            active_replay: None,
            replay_playing: false,
            replay_time: 0.0,
            replay_speed: 1.0,
            replay_show_ideal: true,
            replay_show_events: true,
            creator_draft,
            creator_import_buf: String::new(),
            new_profile_name: String::new(),
            stats_selected_scenario,
            practice_tab: PracticeTab::AimLab,
            practice_difficulty: Difficulty::Medium,
            preaim_show_head_line: true,
            preaim_duration_sec: 45.0,
            toast: None,
            theme_dirty: true,
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn active_profile(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.id == self.settings.active_profile_id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn active_profile_mut(&mut self) -> &mut Profile {
        let id = self.settings.active_profile_id.clone();
        if let Some(pos) = self.profiles.iter().position(|p| p.id == id) {
            &mut self.profiles[pos]
        } else {
            &mut self.profiles[0]
        }
    }

    pub fn save_profiles(&self) {
        let _ = self.storage.save_profiles(&self.profiles);
    }

    pub fn save_runs(&self) {
        let _ = self.storage.save_runs(&self.runs);
    }

    pub fn save_finder_sessions(&self) {
        let _ = self.storage.save_finder_sessions(&self.finder_sessions);
    }

    pub fn find_game(&self, id: &str) -> Option<&GameDef> {
        self.games.iter().find(|g| g.id == id)
    }

    pub fn find_builtin_scenario(&self, id: &str) -> Option<&ScenarioDef> {
        self.builtin_scenarios.iter().find(|s| s.id == id)
    }

    pub fn all_scenarios(&self) -> Vec<ScenarioDef> {
        let mut v = self.builtin_scenarios.clone();
        v.extend(self.custom_scenarios.clone());
        v
    }

    pub fn find_scenario(&self, id: &str) -> Option<ScenarioDef> {
        self.builtin_scenarios
            .iter()
            .chain(self.custom_scenarios.iter())
            .find(|s| s.id == id)
            .cloned()
    }

    pub fn all_playlists(&self) -> Vec<PlaylistDef> {
        let mut v = self.builtin_playlists.clone();
        v.extend(self.custom_playlists.clone());
        v
    }

    pub fn load_scenario_into_creator(&mut self, id: &str) {
        if let Some(mut sc) = self.find_scenario(id) {
            if sc.builtin {
                sc.id = format!("{}_copy", sc.id);
                sc.name = format!("{} (Custom)", sc.name);
                sc.builtin = false;
            }
            self.creator_draft = sc;
        }
    }

    pub fn open_replay(&mut self, run_id: &str) {
        match self.storage.load_replay(run_id) {
            Ok(rep) => {
                self.active_replay = Some(rep);
                self.replay_time = 0.0;
                self.replay_playing = true;
                self.screen = Screen::Replay;
            }
            Err(e) => self.notify(e),
        }
    }

    pub fn is_in_arena(&self) -> bool {
        self.arena.is_some()
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.play_paused = paused;
        self.want_cursor_locked = self.arena.is_some() && !paused;
        if paused {
            if let Some(sim) = self.arena.as_mut() {
                sim.firing_held = false;
            }
        }
    }

    fn begin_arena(&mut self, scenario: ScenarioDef, cm_per_360: f32) {
        let run_id = format!("run_{}", Utc::now().timestamp_millis());
        let fov = self.settings.hud.fov_deg;
        self.arena = Some(ArenaSim::new(scenario, run_id, cm_per_360, fov));
        self.play_paused = false;
        self.want_cursor_locked = true;
    }

    pub fn launch_single_scenario(&mut self, id: &str) {
        if let Some(sc) = self.find_scenario(id) {
            let cm = self.active_profile().active_cm_per_360;
            self.play_queue = Some(PlayQueue::Single);
            self.begin_arena(sc, cm);
        }
    }

    pub fn launch_custom_scenario_direct(&mut self, sc: ScenarioDef) {
        let cm = self.active_profile().active_cm_per_360;
        self.play_queue = Some(PlayQueue::Single);
        self.begin_arena(sc, cm);
    }

    pub fn launch_playlist(&mut self, id: &str) {
        let Some(pl) = self.all_playlists().into_iter().find(|p| p.id == id) else {
            return;
        };
        if let Some(first_id) = pl.scenario_ids.first().cloned() {
            if let Some(sc) = self.find_scenario(&first_id) {
                let cm = self.active_profile().active_cm_per_360;
                self.play_queue = Some(PlayQueue::Playlist {
                    name: pl.name,
                    scenario_ids: pl.scenario_ids,
                    current_idx: 0,
                });
                self.begin_arena(sc, cm);
            }
        }
    }

    pub fn start_finder_session(&mut self) {
        let mut rng = rand::thread_rng();
        let cfg = self.finder_draft.clone();
        // Keep active profile hardware settings synced with Finder config so simulation DPI matches output DPI
        {
            let p = self.active_profile_mut();
            p.dpi = cfg.dpi;
            p.preferred_game_id = cfg.game_id.clone();
            p.aim_style = cfg.aim_style;
            p.mousepad_width_cm = cfg.mousepad_width_cm;
        }
        self.save_profiles();

        let plan = generate_exploration_plan(&cfg, &mut rng);
        if plan.is_empty() {
            self.notify("Pick at least one scenario for the Finder.");
            return;
        }
        let session_id = format!("finder_{}", Utc::now().timestamp_millis());
        let total = plan.len() + cfg.refinement_rounds;
        let game_name = self
            .find_game(&cfg.game_id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| "Custom".into());

        let session = FinderSession {
            id: session_id.clone(),
            profile_id: self.active_profile().id.clone(),
            name: format!("{game_name} — {}", Utc::now().format("%b %d %H:%M")),
            created_at: Utc::now(),
            config: cfg.clone(),
            run_ids: Vec::new(),
            estimated_cm_per_360: None,
            sweet_spot_min_cm: None,
            sweet_spot_max_cm: None,
        };
        self.finder_sessions.push(session);
        self.save_finder_sessions();

        let first = plan[0].clone();
        let mut sc = self
            .find_scenario(&first.scenario_id)
            .unwrap_or_else(|| self.builtin_scenarios[0].clone());
        sc.duration_sec = cfg.round_duration_sec;

        self.play_queue = Some(PlayQueue::Finder {
            session_id,
            dpi: cfg.dpi,
            plan,
            current_idx: 0,
            total,
            is_refinement: false,
        });
        self.begin_arena(sc, first.cm_per_360);
    }

    pub fn restart_current_round(&mut self) {
        if let Some(sim) = self.arena.as_ref() {
            let sc = sim.scenario.clone();
            let cm = sim.cm_per_360;
            self.begin_arena(sc, cm);
        }
    }

    pub fn abort_play_to_menu(&mut self) {
        self.arena = None;
        self.play_queue = None;
        self.play_paused = false;
        self.want_cursor_locked = false;
    }

    pub fn skip_current_round(&mut self) {
        self.advance_queue(false);
    }

    pub fn handle_raw_mouse_motion(&mut self, dx: f64, dy: f64) {
        let now = Instant::now();
        if let Some(prev) = self.last_mouse_event {
            let dt = now.duration_since(prev).as_secs_f32();
            if dt > 0.0002 && dt < 0.25 {
                let hz = 1.0 / dt;
                self.polling_hz_smoothed = self.polling_hz_smoothed * 0.92 + hz * 0.08;
            }
        }
        self.last_mouse_event = Some(now);

        if self.play_paused {
            return;
        }
        let dpi = match &self.play_queue {
            Some(PlayQueue::Finder { dpi, .. }) => *dpi,
            _ => self.active_profile().dpi,
        };
        let xm = self.settings.x_mult;
        let ym = self.settings.y_mult;
        if let Some(sim) = self.arena.as_mut() {
            let dpc = deg_per_count(dpi, sim.cm_per_360);
            sim.apply_mouse_delta(dx as f32, dy as f32, dpc, xm, ym);
        }
    }

    pub fn handle_mouse_button(&mut self, pressed: bool) {
        if self.play_paused {
            return;
        }
        let Some(sim) = self.arena.as_mut() else {
            return;
        };
        sim.firing_held = pressed;
        if pressed {
            let events = sim.fire_click();
            self.dispatch_audio_events(&events);
        }
    }

    fn dispatch_audio_events(&self, events: &[ArenaEvent]) {
        for e in events {
            match e {
                ArenaEvent::Hit => self.audio.play_hit(&self.settings.audio),
                ArenaEvent::Kill => self.audio.play_kill(&self.settings.audio),
                ArenaEvent::Miss => self.audio.play_miss(&self.settings.audio),
                ArenaEvent::MetronomeTick => self.audio.play_metronome(&self.settings.audio),
                ArenaEvent::RoundComplete => self.audio.play_round_end(&self.settings.audio),
            }
        }
    }

    pub fn tick(&mut self, dt: f32) {
        // Update replay playback
        if self.arena.is_none() && self.screen == Screen::Replay && self.replay_playing {
            if let Some(rep) = &self.active_replay {
                self.replay_time += dt * self.replay_speed;
                if self.replay_time >= rep.duration_sec {
                    self.replay_time = rep.duration_sec;
                    self.replay_playing = false;
                }
            }
        }

        // Update active 3D arena
        if self.arena.is_some() && !self.play_paused {
            let events = self.arena.as_mut().unwrap().step(dt);
            let done = events.contains(&ArenaEvent::RoundComplete);
            self.dispatch_audio_events(&events);
            if done {
                self.advance_queue(true);
            }
        }
    }

    fn advance_queue(&mut self, save_completed: bool) {
        let finished_sim = self.arena.take();
        let (finder_session_id, session_dpi) = match &self.play_queue {
            Some(PlayQueue::Finder { session_id, dpi, .. }) => (Some(session_id.clone()), *dpi),
            _ => (None, self.active_profile().dpi),
        };

        let mut saved_run_id: Option<String> = None;
        if save_completed {
            if let Some(sim) = finished_sim {
                let metrics = sim.finalize_metrics();
                let replay = sim.build_replay();
                let has_replay = self.storage.save_replay(&replay).is_ok();
                let record = RunRecord {
                    id: sim.run_id.clone(),
                    profile_id: self.active_profile().id.clone(),
                    scenario_id: sim.scenario.id.clone(),
                    scenario_name: sim.scenario.name.clone(),
                    category: sim.scenario.category,
                    finder_session_id: finder_session_id.clone(),
                    timestamp: Utc::now(),
                    cm_per_360: sim.cm_per_360,
                    dpi: session_dpi,
                    metrics,
                    included: true,
                    has_replay,
                };
                saved_run_id = Some(record.id.clone());
                self.runs.push(record);
                self.save_runs();

                if let Some(sid) = finder_session_id {
                    if let Some(s) = self.finder_sessions.iter_mut().find(|s| s.id == sid) {
                        s.run_ids.push(sim.run_id);
                    }
                    self.save_finder_sessions();
                }
            }
        }

        let Some(queue) = self.play_queue.take() else {
            self.want_cursor_locked = false;
            return;
        };

        match queue {
            PlayQueue::Single => {
                self.want_cursor_locked = false;
                if let Some(rid) = saved_run_id {
                    self.open_replay(&rid);
                    self.notify("Round complete — inspect your replay & metrics!");
                }
            }
            PlayQueue::Playlist { name, scenario_ids, current_idx } => {
                let next_idx = current_idx + 1;
                if next_idx < scenario_ids.len() {
                    if let Some(sc) = self.find_scenario(&scenario_ids[next_idx]) {
                        let cm = self.active_profile().active_cm_per_360;
                        self.play_queue = Some(PlayQueue::Playlist { name, scenario_ids, current_idx: next_idx });
                        self.begin_arena(sc, cm);
                        return;
                    }
                }
                self.want_cursor_locked = false;
                self.screen = Screen::Stats;
                self.notify(format!("Completed playlist: {name}"));
            }
            PlayQueue::Finder { session_id, dpi, plan, current_idx, total, .. } => {
                let next_idx = current_idx + 1;
                if next_idx < plan.len() {
                    let next = plan[next_idx].clone();
                    let mut sc = self
                        .find_scenario(&next.scenario_id)
                        .unwrap_or_else(|| self.builtin_scenarios[0].clone());
                    if let Some(s) = self.finder_sessions.iter().find(|s| s.id == session_id) {
                        sc.duration_sec = s.config.round_duration_sec;
                    }
                    self.play_queue = Some(PlayQueue::Finder {
                        session_id,
                        dpi,
                        plan,
                        current_idx: next_idx,
                        total,
                        is_refinement: false,
                    });
                    self.begin_arena(sc, next.cm_per_360);
                    return;
                } else if next_idx < total {
                    // Adaptive refinement phase
                    let Some(s_pos) = self.finder_sessions.iter().position(|s| s.id == session_id) else {
                        self.want_cursor_locked = false;
                        return;
                    };
                    let cfg = self.finder_sessions[s_pos].config.clone();
                    let existing: Vec<&RunRecord> = self.finder_sessions[s_pos]
                        .run_ids
                        .iter()
                        .filter_map(|id| self.runs.iter().find(|r| &r.id == id))
                        .collect();
                    let mut rng = rand::thread_rng();
                    let ref_cm = pick_refinement_cm(&cfg, &existing, &cfg.weights, &mut rng);
                    let sc_id = cfg.scenario_ids[next_idx % cfg.scenario_ids.len()].clone();
                    let mut sc = self
                        .find_scenario(&sc_id)
                        .unwrap_or_else(|| self.builtin_scenarios[0].clone());
                    sc.duration_sec = cfg.round_duration_sec;
                    self.play_queue = Some(PlayQueue::Finder {
                        session_id,
                        dpi,
                        plan,
                        current_idx: next_idx,
                        total,
                        is_refinement: true,
                    });
                    self.begin_arena(sc, ref_cm);
                    return;
                }

                // Finder finished! Jump straight to Advanced Results
                self.want_cursor_locked = false;
                if let Some(pos) = self.finder_sessions.iter().position(|s| s.id == session_id) {
                    self.selected_finder_idx = pos;
                }
                self.finder_timeline_limit = usize::MAX;
                self.screen = Screen::FinderResults;
                self.notify("Sensitivity calibration complete!");
            }
        }
    }

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        if self.theme_dirty {
            apply_theme(ctx, &self.settings.palette);
            self.theme_dirty = false;
        }

        if self.is_in_arena() {
            hud::render(ctx, self);
            return;
        }

        let acc = accent(&self.settings.palette);
        let active_cm = self.active_profile().active_cm_per_360;
        let active_dpi = self.active_profile().dpi;

        egui::SidePanel::left("attract_sidebar")
            .resizable(false)
            .exact_width(210.0)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.label(RichText::new("ATTRACT").size(22.0).strong().color(acc));
                ui.label(RichText::new("Aim & Sensitivity Studio").size(11.0).color(Color32::from_rgb(132, 148, 170)));
                ui.add_space(14.0);

                let nav_items = [
                    (Screen::Home, "Home"),
                    (Screen::FinderSetup, "Sensitivity Finder"),
                    (Screen::FinderResults, "Finder Results"),
                    (Screen::PracticeHub, "Aim Lab & VALORANT"),
                    (Screen::Training, "Training & Playlists"),
                    (Screen::Converter, "Game Converter"),
                    (Screen::Replay, "Replay & Analysis"),
                    (Screen::Creator, "Scenario Creator"),
                    (Screen::Stats, "Profiles & Stats"),
                    (Screen::Settings, "Settings"),
                ];
                for (scr, label) in nav_items {
                    let selected = self.screen == scr;
                    let text = if selected {
                        RichText::new(label).strong().color(acc)
                    } else {
                        RichText::new(label).color(Color32::from_rgb(210, 220, 234))
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        self.screen = scr;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgb(20, 26, 36))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(RichText::new("ACTIVE SENS").size(10.0).color(Color32::from_rgb(130, 146, 168)));
                            ui.label(RichText::new(format!("{active_cm:.2} cm/360")).strong().color(acc));
                            ui.label(RichText::new(format!("{} DPI", active_dpi as u32)).size(11.0).color(Color32::from_rgb(155, 170, 190)));
                        });
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.screen {
                    Screen::Home => home::render(ui, self),
                    Screen::FinderSetup => finder_ui::render_setup(ui, self),
                    Screen::FinderResults => finder_ui::render_results(ui, self),
                    Screen::PracticeHub => practice_hub::render(ui, self),
                    Screen::Training => training_ui::render(ui, self),
                    Screen::Converter => converter_ui::render(ui, self),
                    Screen::Replay => replay_ui::render(ui, self),
                    Screen::Creator => creator_ui::render(ui, self),
                    Screen::Stats => stats_ui::render(ui, self),
                    Screen::Settings => {
                        let prev_acc = self.settings.palette.accent_color;
                        settings_ui::render(ui, self);
                        if self.settings.palette.accent_color != prev_acc {
                            self.theme_dirty = true;
                        }
                    }
                }
            });
        });

        // Toast notification overlay
        if let Some((msg, at)) = self.toast.clone() {
            if at.elapsed().as_secs_f32() < 3.2 {
                egui::Area::new(egui::Id::new("attract_toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-18.0, -18.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(24, 34, 48))
                            .stroke(egui::Stroke::new(1.0_f32, acc))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).color(Color32::WHITE));
                            });
                    });
            } else {
                self.toast = None;
            }
        }
    }
}
