pub mod models;
pub mod presets;

use crate::data::models::{
    AudioSettings, CrosshairSettings, FinderSession, HudSettings, PlaylistDef, Profile,
    ReplayData, RunRecord, ScenarioDef, Settings,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Storage {
    pub root: PathBuf,
}

impl Storage {
    pub fn new(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(root.join("scenarios"));
        let _ = fs::create_dir_all(root.join("playlists"));
        let _ = fs::create_dir_all(root.join("replays"));
        Self { root }
    }

    pub fn portable() -> Self {
        let root = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("data")))
            .unwrap_or_else(|| PathBuf::from("data"));
        Self::new(root)
    }

    fn write_atomic<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
        }
        let tmp = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!("serialize failed: {e}"))?;
        fs::write(&tmp, bytes).map_err(|e| format!("write failed: {e}"))?;
        fs::rename(&tmp, path).map_err(|e| format!("rename failed: {e}"))?;
        Ok(())
    }

    fn read_or_default<T: DeserializeOwned + Default>(&self, path: &Path) -> T {
        if !path.exists() {
            return T::default();
        }
        match fs::read(path).and_then(|b| {
            serde_json::from_slice::<T>(&b)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(v) => v,
            Err(_) => {
                let bak = path.with_extension("json.bak");
                let _ = fs::copy(path, bak);
                T::default()
            }
        }
    }

    pub fn load_settings(&self) -> Settings {
        let p = self.root.join("settings.json");
        if !p.exists() {
            return default_settings();
        }
        match fs::read(&p).and_then(|b| {
            serde_json::from_slice::<Settings>(&b)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(v) => v,
            Err(_) => {
                let _ = fs::copy(&p, p.with_extension("json.bak"));
                default_settings()
            }
        }
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        self.write_atomic(&self.root.join("settings.json"), s)
    }

    pub fn load_profiles(&self) -> Vec<Profile> {
        let mut profiles: Vec<Profile> = self.read_or_default(&self.root.join("profiles.json"));
        if profiles.is_empty() {
            profiles.push(Profile::default());
        }
        profiles
    }

    pub fn save_profiles(&self, profiles: &[Profile]) -> Result<(), String> {
        self.write_atomic(&self.root.join("profiles.json"), &profiles)
    }

    pub fn load_runs(&self) -> Vec<RunRecord> {
        self.read_or_default(&self.root.join("runs.json"))
    }

    pub fn save_runs(&self, runs: &[RunRecord]) -> Result<(), String> {
        self.write_atomic(&self.root.join("runs.json"), &runs)
    }

    pub fn load_finder_sessions(&self) -> Vec<FinderSession> {
        self.read_or_default(&self.root.join("finder_sessions.json"))
    }

    pub fn save_finder_sessions(&self, sessions: &[FinderSession]) -> Result<(), String> {
        self.write_atomic(&self.root.join("finder_sessions.json"), &sessions)
    }

    pub fn save_replay(&self, replay: &ReplayData) -> Result<(), String> {
        let path = self.root.join("replays").join(format!("{}.json", replay.run_id));
        self.write_atomic(&path, replay)
    }

    pub fn load_replay(&self, run_id: &str) -> Result<ReplayData, String> {
        let path = self.root.join("replays").join(format!("{run_id}.json"));
        let bytes = fs::read(&path).map_err(|e| format!("Could not read replay: {e}"))?;
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid replay file: {e}"))
    }

    pub fn delete_replay(&self, run_id: &str) {
        let path = self.root.join("replays").join(format!("{run_id}.json"));
        let _ = fs::remove_file(path);
    }

    pub fn load_custom_scenarios(&self) -> Vec<ScenarioDef> {
        let dir = self.root.join("scenarios");
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(bytes) = fs::read(&p) {
                        if let Ok(mut sc) = serde_json::from_slice::<ScenarioDef>(&bytes) {
                            sc.builtin = false;
                            out.push(sc);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn save_custom_scenario(&self, sc: &ScenarioDef) -> Result<(), String> {
        let safe_id = sanitize_id(&sc.id);
        let path = self.root.join("scenarios").join(format!("{safe_id}.scenario.json"));
        self.write_atomic(&path, sc)
    }

    pub fn delete_custom_scenario(&self, id: &str) {
        let safe_id = sanitize_id(id);
        let _ = fs::remove_file(self.root.join("scenarios").join(format!("{safe_id}.scenario.json")));
    }

    pub fn load_custom_playlists(&self) -> Vec<PlaylistDef> {
        let dir = self.root.join("playlists");
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(bytes) = fs::read(&p) {
                        if let Ok(mut pl) = serde_json::from_slice::<PlaylistDef>(&bytes) {
                            pl.builtin = false;
                            out.push(pl);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn save_custom_playlist(&self, pl: &PlaylistDef) -> Result<(), String> {
        let safe_id = sanitize_id(&pl.id);
        let path = self.root.join("playlists").join(format!("{safe_id}.playlist.json"));
        self.write_atomic(&path, pl)
    }

    pub fn delete_custom_playlist(&self, id: &str) {
        let safe_id = sanitize_id(id);
        let _ = fs::remove_file(self.root.join("playlists").join(format!("{safe_id}.playlist.json")));
    }

    pub fn export_scenario_json(sc: &ScenarioDef) -> Result<String, String> {
        serde_json::to_string_pretty(sc).map_err(|e| format!("Export failed: {e}"))
    }

    pub fn import_scenario_json(raw: &str) -> Result<ScenarioDef, String> {
        let mut sc: ScenarioDef =
            serde_json::from_str(raw).map_err(|e| format!("Invalid scenario JSON: {e}"))?;
        sc.builtin = false;
        if sc.id.trim().is_empty() {
            sc.id = format!("custom_{}", chrono::Utc::now().timestamp_millis());
        }
        sc.target_radius = sc.target_radius.clamp(0.08, 2.5);
        sc.duration_sec = sc.duration_sec.clamp(5.0, 300.0);
        sc.max_targets = sc.max_targets.clamp(1, 16);
        Ok(sc)
    }

    pub fn export_playlist_json(pl: &PlaylistDef) -> Result<String, String> {
        serde_json::to_string_pretty(pl).map_err(|e| format!("Export failed: {e}"))
    }

    pub fn import_playlist_json(raw: &str) -> Result<PlaylistDef, String> {
        let mut pl: PlaylistDef =
            serde_json::from_str(raw).map_err(|e| format!("Invalid playlist JSON: {e}"))?;
        pl.builtin = false;
        if pl.id.trim().is_empty() {
            pl.id = format!("playlist_{}", chrono::Utc::now().timestamp_millis());
        }
        Ok(pl)
    }
}

pub fn default_settings() -> Settings {
    Settings {
        active_profile_id: "default".into(),
        crosshair: CrosshairSettings::default(),
        palette: presets::builtin_themes().into_iter().next().unwrap(),
        audio: AudioSettings::default(),
        hud: HudSettings::default(),
        x_mult: 1.0,
        y_mult: 1.0,
        restart_key: "R".into(),
        fire_mouse_button: "Left Mouse".into(),
    }
}

pub fn sanitize_id(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        "item".into()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_json_roundtrip_and_clamp() {
        let mut sc = presets::builtin_scenarios()[0].clone();
        sc.id = "my_custom".into();
        sc.target_radius = 9.0; // out of bounds -> should clamp on import
        let json = Storage::export_scenario_json(&sc).unwrap();
        let imported = Storage::import_scenario_json(&json).unwrap();
        assert!(!imported.builtin);
        assert_eq!(imported.id, "my_custom");
        assert!((imported.target_radius - 2.5).abs() < 1e-5);
    }

    #[test]
    fn atomic_storage_saves_and_loads() {
        let tmp = std::env::temp_dir().join(format!("attract_test_{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1)));
        let st = Storage::new(tmp.clone());
        let mut settings = default_settings();
        settings.hud.fov_deg = 110.0;
        st.save_settings(&settings).unwrap();
        let loaded = st.load_settings();
        assert!((loaded.hud.fov_deg - 110.0).abs() < 1e-4);
        let _ = fs::remove_dir_all(&tmp);
    }
}
