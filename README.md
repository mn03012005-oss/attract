# Attract

**Attract** is a native Windows 3D aim trainer and mouse sensitivity finder written in pure **Rust** (`winit` + `wgpu` + `egui` + `egui_plot` + `rodio`).

> Inspired by modern sensitivity-finder aim training workflows, rebuilt cleanly from scratch with transparent math, realistic guardrails, outlier exclusion, and zero webview overhead.

## Download
Grab the latest **`attract-windows-x86_64.zip`** from the **[Releases page](https://github.com/mn03012005-oss/attract/releases)**, unzip it, and run `attract.exe`. No installer required — all settings, profiles, runs, replays, and custom scenarios are stored portably in `./data/`.

## Features
- **Aim Lab & VALORANT Practice Hub**
  - **Aim Lab Setup:** Gridshot, Sixshot, Microshot, Spidershot, Motionshot, Strafetrack + live **Rank Tier badge** (`Bronze`–`Grandmaster`), 6-skill breakdown chart, and **Aim Lab** profile in the Game Converter
  - **AimPro (`aimpro.world`) — New in v0.3.0:** Dedicated widget/tab + Home shortcut, 4 VALORANT map-angle drills (*Ascent A Main — Angle Hold*, *Haven C Long — Peek Clear*, *Split Mid — Slice & Reset*, *Smoke Edge — Pop-Peek*), **AimPro Val Drills** playlist, 1:1 sens copy (`0.XXX`), H-Line toggle, best pre-aim accuracy card, and quick link to `https://aimpro.world/`
  - **OKIAIMX-Style Tactical Warmup:** Close & long reaction duels, first-shot snap flicks, multi-opponent switching, live `Easy` / `Medium` / `Hard` difficulty scaling, reaction TTK readout, 5-min pre-queue routine, and quick link to `okiaimx.app`
  - **3D Crosshair Placement (SpikeAtlas-Style):** Real 3D cover walls & pillars rendered in `wgpu` with **shot occlusion** and a **Head-Level Horizon Line (`H-Line`, y = 1.70m)** + live `±X.X°` head-height deviation HUD across *Chokepoint Hold (A Main)*, *Multi-Angle Peek (Site Clear)*, and *Site Retake (Off-Angles)*, plus quick link to `spikeatlas.com/en-us/trainer/`
- **Sensitivity Finder & Big Hero Result Card**
  - Stratified log-space exploration + adaptive refinement rounds across flicking, static clicking, tracking, precision, and target switching
  - Unmistakable top **Hero Sensitivity Card** with large **3-decimal game sens (`0.XXX`)**, `cm/360`, sweet-spot range, eDPI, confidence, and one-click Copy/Apply buttons
  - Realistic `cm/360` & mousepad-width guardrails, synced simulation DPI, 20ms-binned smoothness & debounced undershoot telemetry
  - Interactive **Advanced Results** screen with smoothed Gaussian kernel regression curves (`Performance`, `Score`, `Accuracy`, `Deviation`), confidence band, **outlier run toggles**, **timeline convergence slider**, and flick-vs-tracking weights
- **Native 3D Aim Engine**
  - Raw mouse deltas (`DeviceEvent::MouseMotion` + locked cursor, zero OS acceleration)
  - **22 built-in scenarios** (Sensitivity Finder, Aim Lab, OKIAIMX, and SpikeAtlas 3D Pre-Aim packs) + 6 curated playlists
- **Multi-Game Sensitivity Converter**
  - Exact yaw-based conversion (`cm/360` & `eDPI`) across CS2, VALORANT, Aim Lab, Apex Legends, Overwatch 2, Rainbow Six Siege, Fortnite, Call of Duty, PUBG, Quake/Source, and Custom Yaw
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
