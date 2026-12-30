# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

**rchart** is an offline-first Electronic Health Record (EHR) desktop app. SvelteKit (Svelte 5, runes) frontend, Tauri 2 shell, Rust backend, SQLite (SQLCipher-capable) for local storage. Target: doctors/clinics running without a reliable connection.

## Commands

```bash
yarn dev              # run SvelteKit dev server + Tauri shell concurrently (the normal dev loop)
yarn dev:svelte        # Vite/SvelteKit only, no Tauri window
yarn dev:tauri          # Tauri shell only (expects vite dev already running on the port in vite-tauri-setup.json)
yarn build              # vite build (frontend only; use `tauri build` from src-tauri for a packaged binary)
yarn check              # svelte-kit sync + svelte-check (TypeScript/Svelte type checking)
yarn check:watch
yarn lint               # prettier --check + eslint
yarn format             # prettier --write
```

Rust backend (`src-tauri/`): `cargo build` / `cargo check` from that directory. There is no JS test runner configured (no vitest/jest/playwright) and no Rust test suite wired up despite `src-tauri/src/test.rs` existing — don't assume `yarn test` or `cargo test` does anything meaningful.

`yarn dev:tauri` reads its dev server port from `vite-tauri-setup.json`, not from `vite.config.ts` directly — `vite.config.ts` itself parses that same JSON's `build.devUrl` to pick its port, so the two must stay in sync if changed.

## Architecture

### Frontend ↔ Backend boundary

All persistence goes through Tauri `invoke()` calls into Rust `#[tauri::command]` functions registered in `src-tauri/src/main.rs`'s `invoke_handler!`. Command names follow `db_<verb>_<entity>` (e.g. `db_create_patient`, `db_update_encounter`, `db_global_search`). Every command locks the single `DbState(Mutex<Connection>)` and delegates to a plain function in `src-tauri/src/db.rs`.

**`src-tauri/src/db.rs` (~3,300 lines) is the entire backend data layer** — direct `rusqlite` calls, no ORM, no query builder. Schema (all tables, indexes, FTS5 virtual tables, and the triggers that keep FTS in sync) is created inline in `init_db()` via `CREATE TABLE IF NOT EXISTS`. There is no separate migrations system — `db.rs` *is* the migration/schema source of truth. See [`docs/schema.md`](docs/schema.md) for a human-readable table-by-table reference (kept manually in sync — it is not generated).

**`src-tauri/src/model/` and `src-tauri/src/store/` are dead code**, not compiled — `main.rs` only declares `mod db;`, never `mod model` or `mod store`. These are an abandoned generic BMC ("base model controller")-style abstraction (`bmc_get`/`bmc_create`/`Ctx`/`Store`) that doesn't even type-check (undefined types, typos like `strc`, empty function bodies). Don't extend this pattern or assume it's wired in anywhere — new backend work should follow the plain `db.rs` + `#[tauri::command]` pattern that's actually in use.

**SQLCipher encryption is currently disabled** in `init_db()` (`src-tauri/src/db.rs`) — the `pragma_update` calls for `key`/`cipher_*` are commented out "for development." The key is read from `RCHART_DB_KEY` env var with a hardcoded fallback. This is a known, flagged gap given the app stores PHI — treat any change here as security-sensitive, and don't assume the DB is actually encrypted-at-rest right now just because the dependency (`bundled-sqlcipher`) is present.

Full-text search (`db_global_search`, `db_search_patient_data`, `db_quick_search_patients`) is backed by FTS5 virtual tables (`patients_fts`, `encounters_fts`, `diagnoses_fts`, `medications_fts`, `labs_fts`) kept in sync via `AFTER INSERT/UPDATE/DELETE` triggers on the source tables — if you add a column that should be searchable, it needs to be added to both the FTS table definition and its triggers, not just the base table.

### Adding a new domain entity (repeating pattern)

To add a new persisted entity end-to-end:
1. `CREATE TABLE IF NOT EXISTS` in `init_db()` (`src-tauri/src/db.rs`), plus any FTS table/triggers if it should be searchable.
2. A Rust struct (`#[derive(Serialize, Deserialize)]`) and plain CRUD functions in `db.rs`.
3. `#[tauri::command] fn db_<verb>_<entity>(...)` wrappers in `main.rs`, registered in `invoke_handler!`.
4. A TS type in `src/lib/types/`.
5. If it's a write operation, add the command name to `WRITE_COMMANDS` in `src/lib/services/database.ts` — this whitelist is what drives the sync/"last edited" indicator (`SyncStatusStore`), so a write that isn't listed there silently won't mark data as dirty.
6. A Svelte store in `src/stores/` (writable + derived, following the existing one-store-per-domain convention) if the entity needs cross-component reactive state.
7. Component(s) under `src/lib/components/<domain>/`.

### Frontend structure

- `src/routes/` — SvelteKit pages, one directory per top-level area (`patient/[id]`, `stats`, `resources`, `extensions`, `team`, `profile`). Patient detail has nested `encounter`/`note` sub-routes.
- `src/lib/components/` — organized by domain (`patient/`, `note/`, `calendar/`, `dashboard/`, `resources/`), plus `ui/` which is shadcn-svelte (see `components.json` for aliases: `$lib/components/ui`, baseColor `zinc`). shadcn was migrated in recently alongside a Tailwind upgrade — most non-`ui/` components still predate it and may use older ad hoc styling.
- `src/stores/` — one Svelte store module per cross-cutting concern (Task, Sync, Connection, Extension, Resource, Search, Tab, Theme, User, AppData). This is the app's client-side state layer; components should read/write through these rather than duplicating state locally when it needs to be shared.
- `src/lib/services/database.ts` — the only place that should call `invoke()` directly; it wraps every call to track write operations against `SyncStatusStore`.

### Build targets

Frontend builds static via `@sveltejs/adapter-static` (`fallback: 'index.html'`) since it's served inside the Tauri webview, not a Node server. `tauri.conf.json` (Tauri 2 format) targets Windows/macOS/Linux bundles. Frontend permissions live in `src-tauri/capabilities/default.json` (currently just `core:default`); app-defined `db_*` commands need no entry there, but any Tauri plugin API (fs, dialog, etc.) used from the frontend must be granted in that file. `src-tauri/.cargo/config.toml` makes Cargo fall back to dependency versions compatible with the installed rustc, since Cargo.lock is gitignored.
