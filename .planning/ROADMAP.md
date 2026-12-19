# Attract — GSD Roadmap

- **Wave 1: Environment, Core Math & Data Models**
  - Ensure working Rust linker (VS 2022 Build Tools or GNU fallback)
  - Scaffold `Cargo.toml` with compatible `winit`/`wgpu`/`egui`/`egui_plot`/`glam`/`rodio`/`serde`
  - Implement `math/sens.rs`, `math/telemetry.rs`, `math/finder.rs`, `data/models.rs`, `data/presets.rs`, `data/mod.rs`
  - Unit tests green (`cargo test`)

- **Wave 2: 3D Aim Engine & Audio**
  - Implement `engine/arena.rs` (all scenario categories & movement patterns, hit/raycast, scoring, replay sampling)
  - Implement `engine/renderer.rs` (`wgpu` arena walls, grid, shaded 3D targets, ideal-path overlay)
  - Implement `engine/audio.rs` (procedural hit/kill/miss/metronome via `rodio`)
  - Wire raw mouse delta camera (`DeviceEvent::MouseMotion`) + safe cursor grab/release

- **Wave 3: Full UI (Screens S01–S10)**
  - `ui/mod.rs` (dark studio theme, sidebar, KPI cards, live crosshair painter)
  - S01 Home, S02 Finder Setup, S03 Live 3D HUD, S04 Advanced Finder Results (`egui_plot` curves + outlier toggles + timeline)
  - S05 Training & Playlists, S06 Converter (incl. ADS/FOV/X-Y)
  - S07 Replay & Analysis (path overlay, scrubber, speed, hit breakdown)
  - S08 Scenario Creator (live playtest + JSON export/import), S09 Stats & Local Leaderboards, S10 Settings & Customizer

- **Wave 4: Verification & Release Build**
  - `cargo test`, `cargo clippy`, `cargo build --release`
  - Verify all `features.csv` rows updated & smoke-test live executable
  - Write run instructions & summary
