# Attract — Clean-Room Recon Map (Oblivity Feature Parity)

## Scope
- **Reference product:** Oblivity — Find your perfect Sensitivity (Steam App ID `1389990`)
- **Platform:** Native Windows desktop app in Rust (`winit` + `wgpu` + `egui`)
- **Slice:** Full single-player feature parity (Sensitivity Finder, 3D Aim Engine, Training & Playlists, Replay & Analysis, Converter, Scenario Creator, Local Profiles/Leaderboards, Customization/Settings)
- **Clean-room note:** Original branding (`Attract`), original Rust code, procedural audio, procedural 3D textures/UI. No proprietary binaries, trademarks, or Steam Workshop catalogue copied.

## Public Sources
| Source | URL | What it provides |
|---|---|---|
| Oblivity Official Site | https://oblivity.app/ | Core Sensitivity Finder pitch, workflow |
| Steam Store Page | https://store.steampowered.com/app/1389990/ | Feature list: scenarios, converter, settings, replay, leaderboards, workshop |
| Steam News Hub (v1.6) | https://store.steampowered.com/news/app/1389990 | Advanced Sensitivity Finder screen, curves (performance, score, accuracy, deviation), timeline slider, run toggles |
| Steam Community Guides/Hub | https://steamcommunity.com/app/1389990/discussions/ | Mouse path visualization, scenario creator, playlists, stats |
| Community Reviews (Reddit) | r/FPSAimTrainer, r/VALORANT, r/aimlab | Known issues: extreme cm/360 outputs, fatigue bias, flick vs tracking weighting |

## Screen Inventory
| ID | Screen | Navigation | Purpose | Key Components | States |
|---|---|---|---|---|---|
| S01 | Home / Dashboard | Sidebar: Home | Quick launch, recent sessions, current optimal cm/360 & game sens | Profile card, Quick Start Finder, Recent Runs table, Daily Warmup button | empty (first run), filled |
| S02 | Sensitivity Finder Setup | Sidebar: Finder | Configure game, DPI, aim style, mousepad width, min/max cm/360, scenario mix, round count | Game selector, numeric inputs, guardrail slider, weight preset, scenario checklist | default, validation error, ready |
| S03 | Live 3D Arena (HUD) | Active play (Finder / Training / Playtest) | Fullscreen/windowed low-latency 3D aim session | Raw mouse camera, crosshair, targets, timer, live round badge, pause overlay (`Esc`), sensitivity readout (hidden during blind Finder rounds, optional) | countdown, active, paused, round transition |
| S04 | Advanced Sensitivity Finder Results | After Finder / Sidebar: Finder → Results | Analyze curves, inspect runs, toggle outliers, apply optimal sens | `egui_plot` curves (Performance, Score, Accuracy, Deviation) + confidence band, timeline convergence slider, run toggle table, optimal cm/360 + converted game sens card, weight sliders | incomplete (<3 runs), filled, filtered |
| S05 | Training & Playlists | Sidebar: Training | Browse built-in & custom scenarios and playlists, launch runs | Category filter tabs, search, scenario cards, playlist queue builder, import/export JSON | empty custom, filled |
| S06 | Converter | Sidebar: Converter | Convert sens across games with FOV, X/Y, ADS/scope scaling | Source/target game dropdowns, DPI, sens, cm/360, eDPI, X/Y mult, hFOV/vFOV, ADS monitor distance coefficient table | filled, invalid input |
| S07 | Replay & Analysis | Sidebar: Replay / Click any saved run | Review recorded run with path overlay & diagnostics | Run picker, 3D/2D replay viewport (actual vs ideal path, overshoot/undershoot markers), timeline scrubber, speed (`0.25x–2x`), hit/kill breakdown charts | empty, loading, playing, paused |
| S08 | Scenario Creator | Sidebar: Creator | Build, edit, playtest, export custom scenarios | Arena size, target shape/size/HP/spawn bounds, movement profile (static/strafe/sine/bounce/3D), scoring & duration, preset templates, live Test button | new, editing, unsaved warning, validation error |
| S09 | Profiles & Local Leaderboards | Sidebar: Stats | Compare personal scores over time & across scenarios | Profile switcher, per-scenario rank table, score progression chart, run delete/export | empty, filled |
| S10 | Settings & Customizer | Sidebar: Settings | Match game feel, visuals, audio, keybinds | Crosshair builder w/ live preview, color theme & target/wall colors, hit/kill/metronome sound synth controls, FOV/aspect ratio, keybinds, FPS cap, mouse polling Hz readout | default, unsaved/applied |

## User Flows
- **F01 Find Optimal Sensitivity:** S01 → S02 (configure game, DPI, range, mix) → S03 (10 exploration + 4 refinement rounds) → S04 (inspect curves, toggle bad runs, adjust flick/tracking weight, apply/copy game sens).
- **F02 Quick Training / Playlist Run:** S05 (select scenario or playlist) → S03 (play rounds, Esc to pause/skip/restart) → S07 (post-run breakdown & replay).
- **F03 Convert Sensitivity:** S06 (pick source game, sens, DPI → pick target game, FOV, ADS coeff → copy exact value & cm/360).
- **F04 Replay & Diagnose Mistakes:** S07 (select saved run → scrub timeline → toggle ideal path / overshoot highlights / slow-mo).
- **F05 Create & Share Custom Scenario:** S08 (pick template → tune arena/target/movement → playtest in S03 → save to `data/scenarios/` or export `.scenario.json`).
- **F06 Customize Crosshair & Feel:** S10 (adjust crosshair/colors/FOV/audio → preview live → persisted in `data/settings.json`).
- **F07 Track Progress Over Time:** S09 (switch profile → pick scenario → view high scores & progression chart).

## Shared Components
- Left navigation sidebar (compact icon + label rail, active indicator, current `cm/360` pill)
- Metric KPI card (label, value, unit, delta/confidence badge)
- Game + DPI selector combo
- Interactive multi-curve plot widget (`egui_plot` with hover tooltip, toggleable series, vertical optimal marker)
- Crosshair preview canvas (used in S10 and S03)
- Confirm / Import / Export modals & toast notifications

## Inferred Data Model (Local JSON Storage in `data/`)
- `Settings` — crosshair, palette, audio volumes/pitches, FOV (`deg` + mode), aspect override, keybinds, FPS cap, active profile ID.
- `Profile` — `id`, `name`, `dpi`, `preferred_game_id`, `aim_style`, `mousepad_width_cm`, `active_cm_per_360`.
- `GameDef` — `id`, `name`, `yaw_deg_per_count`, `default_hfov_deg`, `default_fov_mode`, `ads_presets`, `recommended_range_cm`.
- `ScenarioDef` — `id`, `name`, `category` (`flick` | `static` | `tracking` | `precision` | `switching` | `pathing` | `metronome`), `builtin`, `duration_sec`, `arena_size`, `target_shape`, `target_radius`, `target_hp`, `max_targets`, `spawn_bounds`, `movement` (`static` | `strafe` | `sine` | `bounce` | `orbit`), `speed`, `accel`, `direction_change_sec`, `metronome_bpm`, `scoring_weights`.
- `PlaylistDef` — `id`, `name`, `description`, `scenario_ids[]`.
- `RunRecord` — `id`, `profile_id`, `scenario_id`, `finder_session_id?`, `timestamp`, `cm_per_360`, `metrics` (`score`, `accuracy`, `ttk_ms`, `overshoot_deg`, `overshoot_rate`, `undershoot_count`, `undershoot_deg`, `smoothness`, `path_deviation_deg`, `hits`, `misses`, `kills`), `included` (bool), `samples` (optional/separate replay file).
- `ReplayData` (`data/replays/<run_id>.json`) — fixed/raw-timestamped array of `{ t, yaw, pitch, fire, hit, target_id, targets: [{id, x, y, z, r}] }`.
- `FinderSession` — `id`, `profile_id`, `created_at`, `config` (game, dpi, min/max cm, exploration_rounds, refinement_rounds, scenario_ids, weights), `run_ids[]`, `estimated_cm_per_360`, `sweet_spot_min`, `sweet_spot_max`.

## What Cannot Be Cloned (Honest Skips)
- **Steam Workshop & Global Online Leaderboards** — require Oblivity's servers and Steamworks. Replaced by local multi-profile leaderboards and portable `.scenario.json` / `.playlist.json` import/export.
- **Oblivity brand, logos, proprietary assets, copyrighted audio** — replaced with original Attract branding and procedural audio/rendering.

## Sizing
- **Screens:** 10 | **Flows:** 7 | **Entities:** 8
- **Hardest parts:** (1) ultra-low-latency raw mouse delta + `wgpu` 3D arena loop cleanly sharing window with `egui`, (2) accurate overshoot/undershoot/smoothness/path-deviation telemetry & 3D/2D replay sync, (3) statistically sane Sensitivity Finder curve fitting & multi-scenario normalization.
- **Size:** **M** (modular single-binary Rust app, phased across 4 GSD waves).
