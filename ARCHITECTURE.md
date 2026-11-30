# Feather Studio Architecture

Feather keeps the v0.2.x frontend and data contracts stable while separating responsibilities into explicit modules.

## Frontend layers

- `index.html` and `dist/index.html` are synchronized application entry points.
- `frontend/components/ui.js` contains shared icons and reusable pill controls.
- `frontend/state/store.js` owns the observable application state boundary.
- `frontend/models/workspace.js` owns workspace, chapter, paragraph normalization, migration, and conflict merging.
- `frontend/models/validation.js` validates workspace, backup, settings, and updater payloads before they reach the editor.
- `frontend/services/storage.js` owns the native persistence queue; workspace access stays on SQLite-backed commands, while settings retain a filesystem compatibility path.
- `frontend/services/manuscript.js` owns paragraph splitting primitives.
- `frontend/services/ai.js` owns translation and alignment API requests.
- `frontend/services/updater.js` owns signed update checking and relaunch calls.

Every frontend module has an identical copy under `dist/frontend/`. `npm run lint:frontend` enforces this.

## Native layers

- `src-tauri/src/lib.rs` is the composition root and registers plugins, shared state, and commands.
- `src-tauri/src/commands.rs` exposes the stable Tauri command API used by the frontend.
- `src-tauri/src/state.rs` injects the workspace and settings repositories.
- `src-tauri/src/storage.rs` owns atomic JSON persistence, rolling snapshots, legacy recovery, and R: drive backups.
- `src-tauri/src/sqlite.rs` owns the normalized SQLite mirror and recovery payload.

SQLite is the authoritative workspace source: each valid workspace save commits the complete payload and normalized book/chapter/paragraph tables transactionally. `feather-workspace.json` remains an atomic recovery and migration mirror, so older installations and portable backups can be restored without making JSON the active read path. English source paragraphs are immutable during alignment, while non-empty Burmese content is preserved during normalization and conflict merging.

The frontend workspace gateway never falls back to direct JSON filesystem access after a native persistence error; this prevents a stale JSON mirror from bypassing SQLite. Settings may still use the filesystem compatibility path, and browser preview continues to use its existing local fallback.

## Verification and release rules

Run `npm run lint` and `npm test` before changes are released. Rust changes must pass `cargo fmt -- --check` and `cargo clippy -- -D warnings`. Production builds must terminate `app.exe` and `feather-studio.exe` before `npx tauri build`, and signed updater artifacts are published through `.github/workflows/release.yml`.
