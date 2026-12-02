# Feather Studio Architecture

Feather keeps the v0.2.x frontend and data contracts stable while separating responsibilities into explicit modules.

## Frontend layers

- `index.html` and `dist/index.html` are synchronized application entry points.
- `frontend/components/ui.js` contains shared icons and reusable pill controls.
- `frontend/state/store.js` owns the observable application state boundary.
- `frontend/models/workspace.js` owns workspace, chapter, paragraph normalization, migration, and conflict merging.
- `frontend/models/validation.js` validates workspace, backup, settings, and updater payloads before they reach the editor.
- `frontend/services/storage.js` owns the native persistence queue; workspace access stays on SQLite-backed commands, while settings retain a filesystem compatibility path.
- `frontend/services/autosave.js` coalesces rapid payload writes and serializes SQLite mutations so paragraph autosave, chapter transactions, imports, and alignment commits cannot race each other.
- `frontend/services/workspaceGateway.js` is the stable frontend workspace boundary. Rendering and editor actions use named CRUD/mutation operations (`createBook`, `updateBook`, `deleteBook`, `createChapter`, `updateChapter`, `deleteChapter`, `saveChapter`, `updateParagraph`, `importChapters`, and `applyAlignment`) instead of depending on Tauri command names or SQLite details.
- `frontend/services/manuscript.js` owns paragraph splitting primitives.
- `frontend/services/manuscript.js` owns DOCX paragraph-record, TXT/MD text, section-heading, ornament filtering, and independent EN/MY chapter pairing rules.
- `frontend/services/alignment.js` owns rule/order alignment and strict AI index parsing; it returns Burmese target text only and never mutates English source arrays.
- `frontend/services/ai.js` owns translation and alignment API requests.
- `frontend/services/updater.js` owns signed update checking and relaunch calls.
- `frontend/services/cloudSync.js` provides opt-in local-first Firebase Firestore sync with validated pull/merge and coalesced pushes. Personal snapshots are isolated by Firebase UID; team snapshots require Firestore membership rules.
- `frontend/services/nativeJobs.js` persists AI/import job status to SQLite while the existing AbortController remains the cancellation mechanism for active work.
- `frontend/views/registry.js` is the first extracted view registry; route metadata can move out of the legacy shell without changing UI behavior.
- `src-tauri/src/services/secrets.rs` stores account-scoped API keys in Windows Credential Manager; API keys are intentionally blank in workspace/settings JSON on Tauri.
- Secret storage uses Windows Credential Manager, macOS Keychain, or Linux Secret Service (`security` / `secret-tool`) depending on the host platform.
- Account-scoped SQLite files (`feather-workspace-<account>.db`) isolate signed-in workspaces; the legacy local database remains the `local` scope and mismatched JSON mirrors are never imported into another account.
- `frontend/services/diagnostics.js` and `src-tauri/src/services/diagnostics.rs` provide a redacted JSONL health log for startup/errors without recording manuscript text or credentials.

Every frontend module has an identical copy under `dist/frontend/`. `npm run lint:frontend` enforces this.

## Native layers

- `src-tauri/src/lib.rs` is the composition root and registers plugins, shared state, and commands.
- `src-tauri/src/commands/` exposes the stable Tauri command API used by the frontend, split into workspace, books, chapters, paragraphs, imports, alignment, and backups modules.
- `src-tauri/src/commands/error.rs` provides the shared `CommandError`/`CommandResult<T>` response contract and operation-level error mapping.
- `src-tauri/src/state.rs` injects the workspace and settings repositories.
- `src-tauri/src/storage.rs` owns atomic JSON persistence, rolling snapshots, legacy recovery, and R: drive backups.
- `src-tauri/src/sqlite.rs` owns the normalized SQLite mirror and recovery payload.
- `src-tauri/src/repositories/` is the explicit persistence boundary for workspace documents, books, chapters, paragraphs, imports, alignment, and audit records. Repositories receive an existing connection/transaction and never open connections themselves.
- `src-tauri/src/services/backups.rs` writes validated JSON through synced temporary files and atomic renames; failed SQLite migrations quarantine the old database and rebuild from the JSON mirror.

SQLite is the authoritative workspace source: each valid workspace save commits the complete payload and normalized book/chapter/paragraph tables transactionally. `feather-workspace.json` remains an atomic recovery and migration mirror, so older installations and portable backups can be restored without making JSON the active read path. English source paragraphs are immutable during alignment, while non-empty Burmese content is preserved during normalization and conflict merging.

Firebase cloud snapshots are split into revisioned Firestore chunks under personal UID or team paths, with the manifest written after all chunks. Deploy `firestore.rules` to the configured Firebase project before enabling sync. Team owners grant access using each member's Firebase UID.

## CRUD, migration, and audit contract

- Normal book/chapter create, rename, and delete actions use typed Tauri commands and small SQLite transactions. The native mutation also updates the authoritative workspace document, so the frontend does not need to resend the entire workspace for those edits.
- SQLite schema version 3 adds nullable `deleted_at` columns and an `audit_log` table. User-facing delete operations are soft deletes; normal queries hide tombstoned rows, while full workspace imports can still rebuild the active projection transactionally.
- SQLite schema version 5 adds workspace scopes and a bounded 20-entry revision history. Revisions can be inspected/restored from Backup & Restore and are protected by the active account scope.
- SQLite schema version 6 adds durable background-job records; interrupted jobs are marked safely on the next startup instead of appearing permanently active.
- Import, alignment, paragraph, book, and chapter mutations record an audit entry with a timestamp and entity scope. This creates a recovery trail without placing audit metadata in the translation text itself.
- `scripts/test-large-workspace.js` exercises normalization with 10,000 paragraphs. The data-safety, manuscript, validation, UI, and Rust migration tests remain required gates.
- Profile photos are keyed by account uid in browser compatibility storage, and secure API-key targets are keyed by the same account scope so sign-out/sign-in cannot reuse another account's secret.

## Step 1 boundary contract

- The UI owns rendering, interaction state, and optimistic local edits.
- `workspaceGateway.js` owns the frontend persistence contract and is the only workspace-facing facade used by the editor workflow.
- `storage.js` owns transport, queues, browser fallback, and Tauri invocation details.
- Rust commands own validation, transactions, migrations, and SQLite writes; the frontend does not construct SQL or choose the authoritative store.
- JSON is used for browser fallback, settings compatibility, recovery, and migration—not as a second active workspace authority.

## Backup, recovery, and update safety

- SQLite commits are transactional; the JSON mirror and rolling snapshots are written after a successful commit and remain available for crash recovery.
- Update installation waits for the frontend autosave queues to flush, with a bounded timeout so an unresolved save cannot silently start an update.
- Migration failures recover from the validated JSON mirror while preserving the old database as a `.recovery-*.bak` file.
- Native maintenance commands provide `database_integrity_check`, `rebuild_database_from_json`, and `purge_deleted_records` for support and recovery workflows.

The frontend workspace gateway never falls back to direct JSON filesystem access after a native persistence error; this prevents a stale JSON mirror from bypassing SQLite. Settings may still use the filesystem compatibility path, and browser preview continues to use its existing local fallback.

## Verification and release rules

Run `npm run lint` and `npm test` before changes are released. Rust changes must pass `cargo fmt -- --check` and `cargo clippy -- -D warnings`. Production builds must terminate `app.exe` and `feather-studio.exe` before `npx tauri build`, and signed updater artifacts are published through `.github/workflows/release.yml`.
