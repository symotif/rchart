---
name: new-entity
description: Scaffold a new persisted domain entity in rchart end-to-end — SQLite table, Rust struct/CRUD in db.rs, Tauri commands in main.rs, TS type, the database.ts write whitelist, a Svelte store, and components. Use this whenever the user wants to add a new kind of clinical/patient/user data to rchart — a new table, a new record type on the patient chart, a new list/tracker, or anything described as "store this", "persist this", "add a field/table for X", even if they don't say "entity" or name every layer themselves. Also use it when extending an existing entity with a new column that should be searchable, since that touches the same FTS5 trigger pattern.
---

# New entity in rchart

rchart has no ORM and no migrations framework — every persisted thing is wired by hand
through the same seven touchpoints, in the same order, every time. This skill is that
checklist, with the exact conventions already established in the codebase so you don't
have to rediscover them by reading `db.rs` cover to cover. Background on *why* the
codebase looks like this is in [`CLAUDE.md`](../../../CLAUDE.md) and
[`docs/schema.md`](../../../docs/schema.md) — read those first if you haven't.

Work through the steps in order. Each one depends on the last (the Tauri command needs
the Rust struct; the frontend type should mirror it; the store needs the TS type).

## 1. Table (and FTS, if searchable) in `src-tauri/src/db.rs`

Add a `CREATE TABLE IF NOT EXISTS` block inside `init_db()`, next to the other tables.
Match the existing conventions:
- `id INTEGER PRIMARY KEY AUTOINCREMENT`
- `patient_id INTEGER NOT NULL REFERENCES patients(id) ON DELETE CASCADE` for anything
  patient-scoped (look at `allergies` or `vitals` for the shape), `user_id` for
  provider-scoped data (look at `patient_lists`).
- `created_at TEXT DEFAULT (datetime('now', 'localtime'))`, and `updated_at` too if the
  row gets edited after creation.
- Add any lookup index (`CREATE INDEX IF NOT EXISTS idx_<table>_<col> ON ...`) next to the
  existing index block if the table will be queried by `patient_id` or similar.

If this entity should show up in global/patient search, add a matching `_fts` virtual
table (FTS5, `content=` pointing at the real table) **and its three sync triggers**
(`_ai`/`_ad`/`_au` — insert/delete/update) right after the other `_fts` tables. Copy an
existing one (e.g. `labs_fts` + its triggers) rather than writing from scratch — the
trigger bodies are easy to get subtly wrong (`rowid` handling, delete-then-reinsert on
update) and `docs/schema.md` explains why this step is easy to forget.

This function only ever grows `CREATE TABLE IF NOT EXISTS` statements — there's no ALTER/
migration path for existing installed databases, so don't plan on renaming or dropping a
column from a shipped table without a separate migration strategy.

## 2. Rust struct + CRUD functions in `db.rs`

Add a `#[derive(Serialize, Deserialize)]` struct matching the table's columns, and plain
functions (`create_<entity>`, `get_<entity>s_for_patient`, `update_<entity>`,
`delete_<entity>`, etc.) using `rusqlite` directly — follow the shape of an existing
simple entity like `allergies` or `vaccinations` rather than inventing a new pattern.

**Do not** reach for `src-tauri/src/model/` or `src-tauri/src/store/`. They look like a
reusable generic layer (`bmc_create`/`bmc_get`) but are dead code — not declared as a
module anywhere in `main.rs`, and don't even compile standalone. `db.rs` with plain
functions is the real, shipping pattern. (Tracked in [`TODO.md`](../../../TODO.md).)

## 3. Tauri commands in `src-tauri/src/main.rs`

One `#[tauri::command]` wrapper per CRUD function, named `db_<verb>_<entity>` (e.g.
`db_create_allergy`, `db_delete_vaccination`) — each just locks `DbState` and delegates to
the `db::` function from step 2. Register every new command in the `invoke_handler!`
macro list — a command that isn't listed there will fail silently from the frontend with
"command not found" at call time, not at compile time.

## 4. TS type in `src/lib/types/`

Add a type mirroring the Rust struct, field-for-field (watch `snake_case` Rust vs. the
convention already used in that folder — some existing types keep snake_case to match
the wire format 1:1; check a neighboring file like `src/lib/types/patient.ts` before
deciding).

## 5. Register writes in `src/lib/services/database.ts`

If any of the new commands are writes (create/update/delete), add their exact command
names to the `WRITE_COMMANDS` set in `database.ts`. This is how the app knows to mark data
dirty and update the sync/"last edited" indicator (`SyncStatusStore`) — a write command
left out of this set will succeed silently but never show up as unsynced. This is the
single easiest step to forget because nothing fails loudly when you skip it.

## 6. Svelte store in `src/stores/` (only if state needs to be shared)

If the new entity needs reactive state shared across components (not just fetched inline
by one component), add a store following the existing one-store-per-domain convention —
`writable` for the raw data, `derived` stores for filtered/sorted views. `TaskStore.ts` is
a good template: it shows the writable-plus-several-derived-views shape used throughout
`src/stores/`. Skip this step for data that's only ever read by a single component.

## 7. Components

Place new UI under `src/lib/components/<domain>/` alongside the existing domain grouping
(`patient/`, `note/`, `calendar/`, etc.) rather than inventing a new top-level folder.
Reach for `src/lib/components/ui/` (shadcn-svelte) primitives for anything generic
(buttons, dialogs, inputs) instead of hand-rolling — that migration is recent and the
goal is to converge on it rather than add more one-off styling.

## Quick checklist

- [ ] Table (+ FTS + triggers if searchable) in `db.rs`
- [ ] Rust struct + CRUD fns in `db.rs` (not `model/`/`store/`)
- [ ] `#[tauri::command]` wrappers, registered in `main.rs`'s `invoke_handler!`
- [ ] TS type in `src/lib/types/`
- [ ] Write commands added to `WRITE_COMMANDS` in `database.ts`
- [ ] Svelte store in `src/stores/` (if state is shared)
- [ ] Components under `src/lib/components/<domain>/`
- [ ] If PHI-bearing, flag for `/security-review` before merging
