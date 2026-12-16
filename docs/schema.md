# Database schema

This is a human-readable reference for the SQLite schema. **The source of truth is
[`src-tauri/src/db.rs`](../src-tauri/src/db.rs)** (`init_db()`) — there is no separate
migrations system, so if this doc and that function disagree, `db.rs` wins. Update this
file by hand whenever a table changes there; nothing generates it automatically.

(`data/create.sql`, if you're looking for a schema file by that name, doesn't exist
anymore — it was unrelated scratch SQL, not the real schema. See `git log` if you need it.)

## Patients & scheduling

| Table | Purpose |
| --- | --- |
| `patients` | Core demographic/contact record — name, dob, sex/gender, address, contact info, insurance, preferred pharmacy, an `ai_summary` free-text field. |
| `appointments` | Scheduled visits. `patient_id` FK, `appointment_time`, `duration_minutes`, `status` (default `scheduled`). |

## Clinical record (all FK'd to `patients.id`, `ON DELETE CASCADE` unless noted)

| Table | Purpose |
| --- | --- |
| `encounters` | A visit/note record — `encounter_type`, `chief_complaint`, `summary`, `note_content`, `provider`, `location`. |
| `diagnoses` | Problem list entries — `icd_code`, `onset_date`, `status` (default `active`), `category`. |
| `medications` | Medication list — `dose`/`dosage`, `frequency`, `route`, `prescriber`, `start_date`/`end_date`, `status`. |
| `diagnosis_medications` | Join table linking a diagnosis to the medication(s) treating it. `UNIQUE(diagnosis_id, medication_id)`. |
| `prescriptions` | Prescription *history* (distinct from the current medication list) — quantity, `days_supply`, `refills`, `sig`, pharmacy, `prescriber_id` → `users.id` (`ON DELETE SET NULL`). |
| `vitals` | Point-in-time vital readings — `vital_type`, `value`/`value_secondary`, `unit`, `recorded_at`. |
| `labs` | Lab results — `test_name`/`name`, `value`/`result`, `unit`, reference range (`reference_range_low/high`), `is_abnormal`. |
| `clinical_scores` | Standardized instruments (PHQ-9, GAD-7, etc.) — `score_type`, `score`/`max_score`, `interpretation`. |
| `allergies` | `allergen`, `reaction`, `severity`, `status`. |
| `vaccinations` | `vaccine_name`, `date_given`, `lot_number`, `site`, `administered_by`. |
| `social_history` | Free-form category/detail rows (smoking, alcohol, occupation, etc.) with optional `start_date`/`end_date`. |
| `family_history` | `relation`, `condition`, `age_at_onset`. |
| `todos` | Patient-specific to-dos, optionally linked to a `diagnosis_id` (`ON DELETE SET NULL`). `priority`, `status`. |
| `goals` | Patient care goals — `target_date`, `status`, `progress` (0–100). |
| `timeline_events` | Denormalized feed of clinically-relevant events for a patient's timeline UI — `event_type`, `event_date`, optional `related_id`/`related_table` pointing back to the source row. |

## Messaging

| Table | Purpose |
| --- | --- |
| `messages` | Patient-linked messages (`patient_id` nullable) — `subject`, `body`, `is_read`. |

## Users / providers

| Table | Purpose |
| --- | --- |
| `users` | Provider accounts — `username` (unique), `password_hash`, name, `degree_type`, `specialty`/`subspecialty`, `npi_number`, `bio`. |
| `user_education` | Training history per user — `education_type`, `institution`, `degree`, `field_of_study`, years. |
| `user_badges` | Awards/badges per user. |
| `user_settings` | Per-user prefs — `language`, notification toggles, `two_factor_enabled`/`two_factor_secret`, `zen_mode_default`. One row per user (`user_id UNIQUE`). |

## Patient lists (per-provider custom groupings)

| Table | Purpose |
| --- | --- |
| `patient_lists` | A named, colored/iconed list owned by a `user_id`. |
| `patient_list_members` | Join table, `UNIQUE(list_id, patient_id)`, with per-membership `notes`. |
| `patient_list_columns` | Custom column definitions per list (`column_key`/`column_label`/`column_type`, visibility, order, width) — powers a configurable table view. |

## Full-text search

`patients_fts`, `encounters_fts`, `diagnoses_fts`, `medications_fts`, `labs_fts` are FTS5
virtual tables (`content=` pointing at the real table, so they're external-content
indexes, not a duplicate copy of the data). Each has `AFTER INSERT/UPDATE/DELETE` triggers
on its source table to stay in sync. **If you add a searchable column to one of the five
source tables, you must also add it to the matching `_fts` table definition and its three
triggers** — nothing does this automatically, and a column left out simply won't be
searchable via `db_global_search` / `db_search_patient_data` / `db_quick_search_patients`.

## Indexes

Non-unique indexes exist on the common lookup/sort paths: `prescriptions(patient_id)`,
`prescriptions(medication_id)`, `diagnoses(patient_id)`, `medications(patient_id)`,
`vitals(patient_id, recorded_at)`, `labs(patient_id, recorded_at)`,
`clinical_scores(patient_id, recorded_at)`, `encounters(patient_id, encounter_date)`,
`timeline_events(patient_id, event_date)`, `user_education(user_id)`,
`user_badges(user_id)`, `patient_lists(user_id)`, `patient_list_members(list_id)`,
`patient_list_columns(list_id)`.

## Known gaps

- **Encryption at rest is currently disabled** (see [`TODO.md`](../TODO.md)) — despite the
  `rusqlite` `bundled-sqlcipher` feature being enabled, `init_db()` never applies the
  `PRAGMA key`/`cipher_*` calls.
- No migrations framework — schema changes are additive `CREATE TABLE IF NOT EXISTS` edits
  to `db.rs`, so there's no story yet for altering or dropping a column on an existing
  installed database.
