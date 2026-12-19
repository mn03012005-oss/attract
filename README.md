# Attract

**Attract** is a native Windows 3D aim trainer and mouse sensitivity finder written in pure **Rust** (`winit` + `wgpu` + `egui` + `egui_plot` + `rodio`).

> Inspired by modern sensitivity-finder aim training workflows, rebuilt cleanly from scratch with transparent math, realistic guardrails, outlier exclusion, and zero webview overhead.

## Download
Grab the latest **`attract-windows-x86_64.zip`** from the **[Releases page](https://github.com/mn03012005-oss/attract/releases)**, unzip it, and run `attract.exe`. No installer required — all settings, profiles, runs, replays, and custom scenarios are stored portably in `./data/`.

## Features
- **Sensitivity Finder (Multi-Round Calibration)**
  - Stratified log-space exploration + adaptive refinement rounds across flicking, static clicking, tracking, precision, and target switching
  - Realistic `cm/360` & mousepad-width guardrails so recommendations stay playable in real games
  - Real-time telemetry per frame: score, accuracy, time-to-target (TTK), **overshoot**, **undershoot**, **smoothness**, and **path deviation**
  - Interactive **Advanced Results** screen with smoothed Gaussian kernel regression curves (`Performance`, `Score`, `Accuracy`, `Deviation`), confidence band, **sweet-spot range**, **outlier run toggles**, **timeline convergence slider**, and flick-vs-tracking weights
- **Native 3D Aim Engine**
  - Raw mouse deltas (`DeviceEvent::MouseMotion` + locked cursor, zero OS acceleration)
  - Built-in scenarios: Static Clicking, Grid Flick, Micro Precision, Smooth Tracking, Reactive Strafe, 3D Orbit Tracking, Target Switching, Mouse Pathing, Metronome Aiming
  - Custom playlists & warmup routines
- **Multi-Game Sensitivity Converter**
  - Exact yaw-based conversion (`cm/360` & `eDPI`) across CS2, Valorant, Apex Legends, Overwatch 2, Rainbow Six Siege, Fortnite, Call of Duty, PUBG, Quake/Source, and Custom Yaw
  - X/Y multipliers, FOV override, and ADS/scope scaling (0% focal-length + monitor distance coefficient)
- **Replay & Analysis Viewer**
  - Scrubber timeline, playback speed (`0.25x`–`2x`), 2D/3D actual vs. ideal mouse path overlay, overshoot/undershoot markers, per-target hit breakdown
- **Scenario Creator & Portable Packs**
  - Visual editor for arena bounds, target shape/size/HP/count, movement pattern (`static`, `strafe`, `sine`, `bounce`, `orbit`), speed/accel, scoring, metronome BPM, live playtest, and `.scenario.json` / `.playlist.json` export & import
- **Customization & Settings**
  - Live crosshair builder (lines, gap, thickness, dot, outline, color, opacity)
  - Arena/wall/target/accent color presets, procedural WASAPI hit/kill/miss/metronome audio (`rodio`), FOV, FPS cap, keybinds, and live mouse polling Hz readout
- **Multi-Profile Local Leaderboards & History**
  - Track personal bests and progression per scenario in portable local JSON (`./data/`)

## Controls During Play
- **Mouse:** Aim (raw unaccelerated deltas)
- **Left Click:** Fire (tracking scenarios score automatically on target or while holding fire)
- **Esc:** Pause / release cursor (Resume, Restart Round, Skip Round, Quit to Menu)
- **R:** Instant round restart

## Build From Source
```bash
cargo test
cargo build --release
./target/release/attract.exe
```

## License
MIT
