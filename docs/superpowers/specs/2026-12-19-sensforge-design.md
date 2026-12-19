# Attract — Design Specification

Date: 2026-12-19
Status: Draft — awaiting user approval
Project root: `C:\Users\mn030\.gemini\antigravity\scratch\Attract`

## 1. Intent & Why
Build **Attract**, a native Windows desktop aim trainer and sensitivity finder in **Rust** with clean-room parity to **Oblivity**: same core workflow, math, telemetry, replay diagnostics, converter, scenario creator, playlists, customization, and local leaderboards—plus fixes for known community complaints (unrealistic extreme recommendations, fatigue/outlier skew, and lack of flick-vs-tracking weighting).

## 2. Goals, Non-Goals & Anti-Goals
**Goals**
- Low-latency native 3D FPS arena running at high refresh rates (240–500+ FPS capable) with raw mouse deltas.
- Accurate, transparent Sensitivity Finder with multi-metric telemetry, smoothed curves, confidence band, outlier run toggling, and timeline convergence playback.
- Complete single-player toolkit: Training playlists, Replay viewer (actual vs. ideal mouse path), Game Converter (incl. ADS/FOV/X-Y), Scenario Creator, Customizer, Local Profiles & Leaderboards.
- Zero external cloud dependencies, zero webview overhead, clean portable JSON storage.

**Non-Goals**
- Steam Workshop network sync or global multiplayer leaderboards (replaced with local `.scenario.json` / `.playlist.json` import & export).
- Cloud accounts or telemetry phoning home.

**Anti-Goals**
- Recommending absurd unplayable sensitivities (e.g. 110 cm/360 for a tactical shooter) without explicit user opt-in.
- Blocking UI threads with disk I/O or audio generation during active 3D play.
- Over-engineered ECS/abstractions when direct, readable Rust modules do the job cleanly.

## 3. Environment & Toolchain Plan
- **Detected:** `rustc 1.100.1` (`stable-x86_64-pc-windows-msvc`), no MSVC linker / Windows SDK installed yet.
- **Setup call:** Install **Visual Studio 2022 Build Tools** (C++ Desktop workload + Windows SDK) via `winget` so `wgpu`, `winit`, `egui`, and `rodio` compile cleanly on the standard `x86_64-pc-windows-msvc` target. (Fallback if user denies/prefers no VS install: `rustup toolchain install stable-x86_64-pc-windows-gnu` + MinGW.)

## 4. Approaches Considered
| Approach | Pros | Trade-offs | Decision |
|---|---|---|---|
| **A. `winit` + `wgpu` + `egui` (+ `egui_plot`, `glam`, `rodio`)** | Pure Rust native 3D (DX12/Vulkan), raw `DeviceEvent::MouseMotion`, tiny binary, fast compiles, crisp analytics charts/forms | Custom ~400-line 3D arena/camera/raycaster | **Selected** — best latency, smallest footprint, ideal for data-heavy aim tools |
| B. Bevy (ECS Engine) | Built-in 3D scene graph & editors | Slow compiles, larger binary, heavier UI boilerplate | Rejected |
| C. Tauri (Rust + Three.js) | Easy HTML/CSS styling | WebView2 latency, JS Pointer Lock quirks, not pure Rust rendering | Rejected |

## 5. Architecture & Crate Layout
Single clean Rust crate (`Attract`), modularized by responsibility:

```text
src/
  main.rs              # winit event loop, raw mouse delta, wgpu + egui host
  app.rs               # AppState, screen router (S01–S10), modals/toasts
  math/
    mod.rs
    sens.rs            # cm/360, eDPI, game table, yaw & ADS/FOV scaling
    finder.rs          # log-space sampling, normalization, Gaussian kernel regression, confidence band, timeline replay
    telemetry.rs       # overshoot, undershoot, TTK, smoothness/jerk, path deviation
  engine/
    mod.rs
    arena.rs           # 3D target simulation, movement patterns, hit/raycast detection, scoring
    renderer.rs        # wgpu 3D pipeline (arena grid walls, lit shaded spheres/cylinders/capsules, ideal-path line overlay)
    audio.rs           # procedural WAV/sample synth via rodio (hit, kill, miss, metronome, round start)
  data/
    mod.rs             # atomic JSON persistence under data/ (settings, profiles, runs, replays, scenarios, playlists)
    models.rs          # serde structs for all 8 entities
    presets.rs         # built-in games, scenarios, playlists, color themes
  ui/
    mod.rs             # theme styling, sidebar, shared KPI widgets, crosshair renderer
    home.rs            # S01
    finder_ui.rs       # S02 + S04 (Advanced curves + run toggle + timeline slider)
    hud.rs             # S03 (live crosshair, timer, pause overlay)
    training_ui.rs     # S05
    converter_ui.rs    # S06
    replay_ui.rs       # S07 (2D/3D path viewer + scrubber + breakdown charts)
    creator_ui.rs      # S08
    stats_ui.rs        # S09
    settings_ui.rs     # S10
```

**Key Crates (minimal, pure-Rust where possible):**
- `winit = "0.30"` — windowing & raw `DeviceEvent::MouseMotion` / `CursorGrabMode::Locked`
- `wgpu = "24"` (or latest compatible with `egui-wgpu`) — DX12/Vulkan 3D renderer
- `egui`, `egui-winit`, `egui-wgpu`, `egui_plot` — native UI & interactive curves
- `glam = "0.29"` — vectors, matrices, ray-sphere/ray-capsule math
- `serde`, `serde_json` — storage & portable `.scenario.json` / `.playlist.json`
- `rodio = "0.20"` — procedural low-latency hit/kill/metronome sounds (optional graceful fallback if no audio device)
- `uuid` (v4 simple) / `chrono` — IDs & timestamps
- `bytemuck` — GPU vertex/uniform buffers

## 6. Core Math & Algorithms (Exact)
### 6.1 Sensitivity & Conversion
- `cm_per_360 = (360.0 / (dpi * sens * yaw)) * 2.54`
- `deg_per_count = (360.0 * 2.54) / (dpi * cm_per_360)`
- `target_sens = source_sens * (source_yaw / target_yaw) * (source_dpi / target_dpi)`
- **ADS / Scope Scaling:**
  - `md_coeff == 0.0` (0% focal length): `ads_mult = tan(ads_fov/2) / tan(hip_fov/2)`
  - `md_coeff > 0.0` (Monitor Distance): `ads_mult = atan(md_coeff * tan(ads_fov/2)) / atan(md_coeff * tan(hip_fov/2))`
- **Built-in Game Table (`yaw` °/count):**
  CS2 `0.022`, Valorant `0.07`, Apex Legends `0.022`, Overwatch 2 `0.0066`, Rainbow Six Siege `0.00572957795` (multiplier `0.02`), Fortnite `0.5555` (`slider %` scaled), Call of Duty `0.0066`, PUBG `0.002222` (note: documented per-game formula), Quake/Source `0.022`, Custom Yaw.

### 6.2 Real-Time Aim Telemetry
- **Accuracy:** Flick/Static/Switch = `hits / shots`; Tracking = `time_on_target / elapsed`.
- **Time-to-Target (`ttk_ms`):** Median ms between target spawn (or last kill) and first hit/acquisition.
- **Overshoot:** For each target acquisition, define unit geodesic/screen-angle vector `u` from starting aim angle `a0` to target angle `t0`, distance `D = |t0 - a0|`. Track max signed projection `p_max` before kill/confirm; if `p_max > D + r_ang`, `overshoot_deg = p_max - (D + r_ang)`.
- **Undershoot:** Count pauses/reversals (`speed` dip + re-acceleration toward target) occurring when `p < D - r_ang` before target acquisition; accumulate remaining angular gap `undershoot_deg`.
- **Smoothness (`0..100`):** From angular velocity series while tracking/moving toward target, compute RMS normalized jerk `J`; `smoothness = 100.0 / (1.0 + J * k)`.
- **Path Deviation (`path_deviation_deg`):** RMS perpendicular angular distance from the straight ideal path between consecutive targets (flick) or from the moving target center (tracking).

### 6.3 Sensitivity Finder Engine
1. **Guardrails:** Clamp default search bounds by game archetype (`Tactical`: 25–75 cm/360, `Tracking/Arena`: 18–55 cm/360, `Custom`: user-specified). Warn if `cm/360 > mousepad_width_cm * 1.4` (cannot comfortably turn ~130–180°).
2. **Sampling (in `log(cm/360)` space):**
   - **Exploration (default 10 rounds, 5–15 configurable):** Stratified random Latin-hypercube draws across `[ln(min), ln(max)]`, rotated across selected scenario types so every category is tested across the range.
   - **Refinement (default 4 rounds, 0–8 configurable):** Adaptive draws near the current best peak and largest uncertainty gap.
3. **Normalization:** Robust min-max / z-score **per scenario type** so tracking % and flick score combine cleanly.
4. **Composite Score:** User-weighted sum using preset/sliders (`flick`, `tracking`, `accuracy`, `speed`, `control/overshoot`, `smoothness`).
5. **Curve Fitting:** Gaussian kernel regression (Nadaraya-Watson estimator in `log(cm/360)` space, adaptive bandwidth `h = 0.22 * span`) producing continuous curves for **Performance**, **Score**, **Accuracy**, **Deviation**, plus local weighted std-dev confidence band.
6. **Sweet-Spot Output:** Argmax of smoothed composite curve = `recommended_cm_per_360`; contiguous band where curve ≥ 95% of peak = `sweet_spot_min..max`.
7. **Timeline & Outlier Exclusion:** Recompute instantaneously whenever a user toggles `included` on any run or scrubs the `round 1..N` timeline slider.

## 7. Data Storage & Failure Modes
- Stored under `./data/` next to executable (portable mode) or `%APPDATA%/Attract/`:
  - `settings.json`, `profiles.json`, `finder_sessions.json`, `runs.json`
  - `scenarios/*.scenario.json`, `playlists/*.playlist.json`
  - `replays/<run_id>.json` (downsampled safely if >120Hz? No — keep full sample rate capped at 240Hz recording for bounded disk size, typically <200 KB/min).
- Atomic write (`write temp` → `rename`) to prevent corruption on crash.
- Graceful fallback when audio device is unavailable (mute flag, no panic).
- Corrupt JSON file backed up as `.bak` and safely defaulted instead of crashing.

## 8. Builder Check (Self-Review)
Questions a builder would ask — settled here:
- **Exact `wgpu`/`egui` version compatibility:** Pin matching versions in `Cargo.toml` (`egui 0.31` + `egui-wgpu 0.31` + `egui-winit 0.31` + `egui_plot 0.31` + `wgpu 24` + `winit 0.30`) and verify with `cargo check` first.
- **3D Arena coordinate system:** Right-handed Y-up; camera at `(0, 1.7, 0)`, arena wall ahead at `-Z`, default distance `12m`, customizable width/height/depth.
- **Blind Finder rounds:** Hide exact `cm/360` during active play by default (toggleable) to prevent confirmation bias; show only round number & scenario name.
- **Cursor grab safety:** Always release cursor (`CursorGrabMode::None`, visible) on `Esc`, window focus loss, round completion, or screen change — never trap the user's mouse.
- **Zero-latency render loop:** `ControlFlow::Poll` during active 3D play (with optional FPS cap limiter); `ControlFlow::Wait` / low-CPU redraw on menus.

## 9. Verification Plan
- **Unit tests (`cargo test`):**
  - `sens.rs`: exact round-trip `cm/360` ↔ game sens for every game, DPI scaling, ADS 0% and MDH coefficients.
  - `telemetry.rs`: synthetic trajectories verifying overshoot detection, undershoot count, zero deviation on ideal line, lower smoothness on jittery signal.
  - `finder.rs`: synthetic noisy bell curve in `log(cm/360)` recovers true peak within ±8%, outlier exclusion restores peak, timeline progression monotonic in sample count.
  - `data/`: JSON round-trip & atomic save/load, built-in scenario/playlist validation.
- **Build & Static Check:** `cargo clippy --all-targets` + `cargo build --release`.
- **Interactive Smoke Test:** Launch binary, verify all 10 screens render without panics, run a live 3D round (raw mouse movement, shooting, pause/resume via `Esc`), confirm saved replay loads and scrubs cleanly, confirm Converter values match expected constants.
