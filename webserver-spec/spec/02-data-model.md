# 02. Data model

## Purpose

Say what is stored, under which key, in which shape, and how it changes over
time: the buckets, ids, soft delete, purging, migrations, sealing at rest and the
single-writer rule. Every other section names records by the bucket names here.
How the sealing is computed (bytes, keys, rotation) is `07-crypto.md`.

## Rules

### The store

- **DATA-1** All persistent records of an instance MUST live in one database
  file, `instances/<iid>/app.db`; the owner's records live in `control.db`
  (INST-1). Everything below describes one such file. Uploaded file bytes and the activity log are files beside it,
  not records (`06-files.md`, `08-background.md`).
- **DATA-2** The store is a set of named **buckets**, each a map from a key to
  one JSON object (the **record**). The twelve buckets in Wire formats MUST all
  be created at startup, including those of a cut-out feature, which then stay
  empty. A bucket that only appears on first write is a missing-table fault
  waiting for the first reader.
- **DATA-3** Only the store module touches the storage engine. Models call a
  small record API (get, put, delete, ordered scan, update-in-place,
  delete-where, next sequence, one write transaction) with plain objects; they
  never see SQL, a bolt transaction, or ciphertext. Sealing is therefore one
  switch in one place (DATA-27), not something each model remembers.
- **DATA-4** There are no secondary indexes. A lookup is by key, and anything
  else (accounts by username, keys by account, sessions by account, "any enabled
  admin") is a scan of one bucket in key order. This is accepted at the size
  this template is for. A credential is looked up by key because its id is the
  record's key (AUTH-1).
- **DATA-5** Values are sealed (DATA-26), so a store cannot filter them in the
  engine: a scan opens every row of the bucket. A scan that deletes
  (delete-where) MUST do its read and its deletes in one write transaction, or a
  row that starts matching in between is missed (a session created during a
  revoke would outlive the account).

### Keys, ids, time

- **DATA-6** Keys are bytes. An account id is an unsigned 64-bit integer and
  keys `users`; where a key is hashed into sealing (DATA-26) it is the 8-byte
  big-endian form, in both templates. Every other key is UTF-8 text: a
  credential id, a job name, an address, a fixed meta name.
- **DATA-7** Account ids come from a per-bucket sequence that starts at 1, only
  grows, and advances inside the transaction that creates the record. A deleted
  account's id is never reused. `users` is the only bucket that uses a sequence.
- **DATA-8** Every other id is random, base64url without padding (`07-crypto.md`):

  | Id | Random bytes |
  |---|---|
  | session | 16 |
  | login link, invite link, 2FA challenge, API key, file, webhook, webhook delivery | 12 |

  A webhook delivery's id is also the `id` in the event body it carries.
- **DATA-9** Times are stored as RFC 3339 text in UTC. A reader MUST accept both
  the `Z` and the `+00:00` spelling and fractional seconds of any length.
- **DATA-10** "No time" (an expiry that never comes, a field not yet set) MUST be
  read from all of: absent, `null`, and, for `login_tokens.expires_at` only, the
  zero time `0001-01-01T00:00:00Z`. A login link whose `expires_at` is any of
  these never expires. Every other expiry (`invite_links`, `sign_in_challenges`,
  `sessions`) is always set.
- **DATA-11** A field a writer has nothing for MAY be omitted, written `null`,
  or written as its zero value. A reader MUST treat these three alike. A field
  added later MUST be optional in this sense, so records written before it read
  as the zero value.
- **DATA-12** Records written before a field existed keep these readings:
  `users.kind` empty is `person`; `invite_links.role` empty is `user`;
  `login_tokens.max_uses` absent or 0 is 1 and `uses` absent is 1 when
  `used_at` is set, else 0; `sessions` and `login_tokens` `issued_by` absent is 0.
- **DATA-13** Code that rewrites a record without knowing its shape (key
  rotation, a migration) MUST keep fields it does not touch exactly as they were.

### Soft delete (features `api_keys`, `invite_links`, `files`, `webhooks`)

- **DATA-14** Records of `api_keys`, `invite_links`, `files` and `webhooks`
  carry `deleted_at` (time, absent when live) and `deleted_by` (account id of
  whoever deleted it). Delete sets both and does nothing else. Deleting a row
  already marked keeps the first mark.
- **DATA-15** A marked row is dead at once: loaders refuse it, listings and live
  counts omit it, and it cannot authenticate or be used.
- **DATA-16** Restore clears both fields, for `RestoreWindow` = 10 minutes after
  `deleted_at`. The window is a constant, not a config key. Refusals, in the
  order checked: not deleted ("it is not there to restore"); the actor is
  neither the deleter nor an admin ("only whoever deleted it, or an admin, can
  put it back"); the deleter is the owner and the actor is not ("the owner
  deleted it, so only the owner can put it back"); the window has passed ("it
  was deleted too long ago to put back"). A restored row is exactly what it was:
  same secret, expiry, uses.
- **DATA-17** The window decides only how long purge leaves a row lying there.
  Restore MUST check the window itself, so a row the purge has not reached is
  still refused.
- **DATA-18** Revoking has no restore. Deleting is the undoable one. The CLI
  (`manage delete-key`) removes an API key outright instead of marking it, since
  a shell has no Undo.
- **DATA-19** An invite link's "switched off" (`revoked_at`) and "deleted"
  (`deleted_at`) are different marks; so are an API key's `revoked_at` and
  `deleted_at`. Rules of what each ends: `03-auth.md`, `04-api-keys-mcp.md`.

### Purge

- **DATA-20** A job named `purge` runs every hour (see `08-background.md`). It
  MUST first disable accounts past `expires_at` and revoke their access, then run
  every step below even when one fails, reporting the errors together. None of
  the steps is a correctness matter, because each dead row is already refused on
  read; purge keeps the file from growing and makes an expiry final.

  | Bucket | Removed when |
  |---|---|
  | `sessions` | `expires_at` has passed |
  | `login_tokens` | expired; or never expires, is used up, and was last used more than 30 days ago |
  | `sign_in_challenges` | expired (feature `two_factor`) |
  | `api_keys` | revoked, or expired, more than 30 days ago; or deleted more than `RestoreWindow` ago |
  | `invite_links` | revoked, or expired, more than 30 days ago; or deleted more than `RestoreWindow` ago |
  | `webhooks` | deleted more than `RestoreWindow` ago |
  | `view_links` | revoked, or expired, more than 30 days ago |
  | `webhook_deliveries` | finished more than 7 days ago |

  Each step runs as one write transaction (DATA-32).
- **DATA-21** Feature `files`: a separate job, `files`, runs hourly. It removes
  a `files` record, then its bytes, when it was deleted past `RestoreWindow`,
  when its account no longer exists, or when it is still `uploading` and
  `updated_at` is older than `files.abandoned_upload_hours`. It then removes
  stray files in the uploads and files directories that have no record and are
  older than 24 hours. Record first, bytes second, so a crash leaves a stray, never
  a record pointing at nothing. The account list MUST be read successfully
  first; without it every file would look orphaned.

### Meta

- **DATA-22** `meta` holds singletons by fixed key. Three exist:

  | Key | Logical content | Owner |
  |---|---|---|
  | `owner_user_id` | the owner's account id; absent means no owner | core (`03-auth.md`) |
  | `password_salt` | the install salt, 16 random bytes base64url, created on first need and never changed | `passwords` |
  | `theme_defaults` | the admin's theme list (schema `Theme` in `api.json`) and how many built-in themes it has seen; both absent means the built-in themes apply | `appearance` |

  The record encodings differ per template (Implementation notes). A port picks
  one and MUST NOT mix them in one database.
- **DATA-23** `meta` values are not guaranteed to be objects (Go stores bare
  numbers, strings and arrays), so a migration step that walks records as
  objects MUST NOT be run over `meta` in Go.

### Migrations

- **DATA-24** Because records are JSON, most changes need no migration: a new
  optional field reads as its zero value (DATA-11) and a new bucket is created at
  startup. A migration is for a renamed or split field, a value given a new
  meaning, or records moved between buckets.
- **DATA-25** A migration is an ordered, append-only list of steps, each a name
  and a function over one write transaction. The database's **schema version** is
  the number of steps that have run on it. A step that has shipped MUST NOT be
  edited, reordered or removed. A step MUST work on generic records (maps), never
  on a model type, because the model moves on and the step must keep working. The
  templates ship with an empty list.
  Opening the database MUST run the missing steps, in order, before anything
  else reads data:
  1. A database that did not exist before this start is stamped with the latest
     version and runs none.
  2. A version newer than this build knows is refused (the build would write a
     shape it does not understand). So is a backup from one.
  3. Otherwise, before the first step, the file is copied to
     `app.db.before-migration-v<N>-<UTC YYYYMMDD-HHMMSS>` where N is the version
     before. The copy is kept; the operator deletes it.
  4. Each step and the bump of the version to its position commit as one
     transaction. A failing step leaves the database as the last one left it,
     startup stops naming the step, and the next start retries it.
  5. Migrating and re-sealing MUST NOT happen under a running server (Go: the
     file lock makes it impossible; Python: refused while the server lock is held).

### Sealing at rest

- **DATA-26** With `server.encrypt_at_rest` on (default; `[restart]`), every
  record value MUST be stored as a sealed value (`07-crypto.md`): the record's
  JSON, UTF-8, sealed with the `db` subkey and bound to its bucket and key, as
  `bucket || 0x00 || key`. A record moved to another key or bucket fails to open. Deleting a record or putting back an
  older copy of the same one is not prevented.
- **DATA-27** With it off, values are the plain JSON. Keys are never sealed, in
  either mode: account ids, credential ids, job names, addresses and meta names
  are visible to anyone who can read the file.
- **DATA-28** The switch MUST NOT be changed on a database that has records:
  a record in the other form fails to read, and no converter exists. A record that fails to decrypt
  SHOULD be reported as probably the wrong `secret.key` (both templates do). A
  record that fails to parse SHOULD name `server.encrypt_at_rest` (both
  templates do).
- **DATA-29** These fields are sealed again on their own, always, whatever the
  switch says, because a secret that must come back cannot be hashed and records
  may be stored unsealed: `users.totp_secret`, `users.totp_pending` (subkey
  `totp`), `webhooks.secret` (subkey `webhooks`), `files.key` (subkey `files`).
  A new field that holds a recoverable secret MUST be added to the list rotation
  rewrites (`07-crypto.md`), or it is lost at the next rotation.
- **DATA-30** A database written before sealing was bound to place has no
  sealing marker (Go: no `sealing` value in the `schema` bucket; Python: no row
  in the `sealing` table). Its values are sealed with `secret.key` itself and no
  bound, and its single-sealed fields likewise. Opening it MUST re-seal it once,
  in one transaction, before anything reads it, after copying the file to
  `app.db.before-reseal-<UTC YYYYMMDD-HHMMSS>`; the marker is written with the
  version `2`. A new database gets the marker at creation. Checking a file in this
  state without upgrading it MUST be refused.
- **DATA-31** The schema version, the sealing marker and (Python) the sequence
  table are never sealed; they hold no secret and a backup or rotation must read
  them without the key. Tables an app adds beside the buckets are not sealed by
  the store, and a feature that adds one decides that deliberately.

### Transactions and the single writer

- **DATA-32** There is one writer at a time. Anything that reads and then
  writes MUST do so in one write transaction, never as a separate read then a
  put: two callers would both read the old record and the second write would
  discard the first's change. Updating one record goes through update-in-place
  (read, mutate, write in one transaction); sweeping goes through delete-where.
- **DATA-33** A write transaction MUST NOT wait on slow work. bcrypt, network
  calls and file I/O happen before or after it, because every other writer waits.
  The login-link redeem is the model: the bcrypt comparison first, then the
  transaction re-checks and counts the use (AUTH-17).
- **DATA-34** Operations that must be atomic across records (sign-in, disable,
  revoke, delete, joining by invite link, key issue against its cap, restore
  against its cap) MUST each be one transaction; the spec section that owns the
  operation says so (`03-auth.md` AUTH-12, AUTH-21, AUTH-33).
- **DATA-35** A writer waits for another writer at most 5 seconds, then fails.
  Whether a second process may share the file with a running server differs
  (Implementation notes); a port MUST pick one and make `manage` consistent with it.
- **DATA-36** A consistent copy for a backup or a migration MUST be
  taken from one fixed moment while the server goes on working, and keeps its
  sealing (it needs the same key to read), at mode `0600`.

## Wire formats

Fields marked *(opt)* follow DATA-11. Account ids are `uint`; times are DATA-9.
All records are JSON objects. Hash fields are lowercase hex unless marked.

**`users`** (core), key: account id.

| Field | Meaning | Feature |
|---|---|---|
| `id` | account id | core |
| `display_name` | the name shown; trimmed | core |
| `role` | `viewer`, `user` or `admin`; an unknown role ranks below viewer | core |
| `created_at` | | core |
| `disabled_at` *(opt)* | set when disabled | core |
| `expires_at` *(opt)* | account stops working then; counts as disabled | core |
| `kind` *(opt)* | `person` (default) or `service` | core |
| `signs_in_owner` *(opt)* | service account may mint login links for the owner | `api_keys` |
| `pin_hash` *(opt)* | bcrypt of the invite-link PIN | `invite_links` |
| `username`, `password_hash`, `password_blocked` *(opt)* | password sign-in: unique name; bcrypt of the browser-derived digest; owner's block | `passwords` |
| `totp_secret`, `totp_pending` *(opt)* | sealed TOTP secret in use / awaiting confirmation (DATA-29); 2FA is on iff `totp_secret` is non-empty | `two_factor` |
| `totp_last_step` *(opt)* | last TOTP step accepted | `two_factor` |
| `recovery_hashes` *(opt)* | sha256 of each unused recovery code, normalized | `two_factor` |
| `shortcuts` *(opt)* | action name to binding, only those the person changed | `shortcuts` |
| `themes`, `themes_builtins`, `theme_id` *(opt)* | the person's theme list (schema `Theme`), how many built-ins it has seen, the one in use | `appearance` |

**`sessions`** (core), key: session id.

| Field | Meaning |
|---|---|
| `user_id`, `created_at`, `expires_at` | |
| `secret_hash` | sha256 of the secret |
| `csrf_token` | plain |
| `last_seen_at` *(opt)* | |
| `ip`, `user_agent` *(opt)* | client address; User-Agent truncated to 256 characters (`sessions`) |
| `label` *(opt)* | the person's name for the device, at most 80 characters (`sessions`) |
| `minted_by_key` *(opt)* | id of the API key that made the link this came from |
| `issued_by` *(opt)* | admin who reissued that link |

**`login_tokens`** (core), key: link id. `user_id`, `secret_hash` (bcrypt),
`created_at`, `expires_at` (DATA-10), `used_at` *(opt)* (latest sign-in),
`max_uses` *(opt)*, `unlimited` *(opt)*, `uses` *(opt)*, `minted_by_key` *(opt)*,
`issued_by` *(opt)*. Rules: AUTH-14 to AUTH-19.

**`sign_in_challenges`** (`two_factor`), key: challenge id. `user_id`,
`secret_hash` (sha256), `expires_at` (5 minutes after creation), `minted_by_key`
*(opt)*, `issued_by` *(opt)*. Rules: AUTH-50.

**`api_keys`** (`api_keys`, always part of a project), key: key id. `id`,
`user_id`, `name`, `role`, `secret_hash` (sha256 of a 32-byte secret),
`created_at`, `expires_at` *(opt)*, `last_used_at` *(opt)*, `revoked_at` *(opt)*,
`created_by` *(opt)* (admin who made it for another account), `may_sign_in`
*(opt)*, `may_mint_keys` *(opt)*, `minted_by_key` *(opt)*, soft delete (DATA-14).
Rules: `04-api-keys-mcp.md`.

**`invite_links`** (`invite_links`), key: link id. `id`, `secret_hash` (sha256),
`label`, `max_uses` (places), `accounts` (ids that joined, append-only; a deleted
account's place is not handed back), `created_by`, `created_at`, `expires_at`,
`revoked_at` *(opt)*, `minted_by_key` *(opt)*, `role` *(opt)* (`user` or
`viewer`, never admin), soft delete. Rules: AUTH-31 to AUTH-39.

**`files`** (`files`), key: file id. `id`, `user_id`, `name` (at most 255
bytes), `type` (what the uploader said; shown, never served; at most 127),
`size`, `chunks`, `received`, `state` (`uploading` or `ready`), `key` (sealed,
DATA-29), `created_at`, `updated_at` (when the last piece arrived), soft delete.
Rules: `06-files.md`.

**`webhooks`** (`webhooks`), key: webhook id. `id`, `name`, `url`, `events`
(list), `secret` (sealed, DATA-29), `enabled`, `created_by`, `created_at`, soft
delete. **`webhook_deliveries`** (`webhooks`), the outbox, key: delivery id:
`id`, `webhook_id`, `event`, `body` (exactly the bytes sent, so a retry signs
the same bytes), `status` (`pending`, `delivered`, `failed`), `attempts`,
`next_attempt_at`, `last_status` *(opt)* (HTTP status), `last_error` *(opt)*,
`created_at`, `finished_at` *(opt)*. Rules: `08-background.md`.

**`jobs`** (core), key: job name. `name`, `runs`, `last_started` (written
before the job runs, so a job that kills the process still spent its turn),
`last_finished`, `last_ok`, `last_note`, `last_error`, `last_success`,
`last_failure`, all *(opt)*.

**`ip_names`** (`logs`), key: the address or range in canonical form (a range
starts at its first address; a range of one address is that address). `target`,
`name` (1-80 characters), `created_at`. Applied when the log is read, so
renaming an address renames its past.

**`view_links`** (core), key: link id. `id`, `user_id`, `label`,
`secret_hash` (sha256), `max_uses` (0 unlimited), `uses`, `show_banner`
and `auto_open` (absent: false, AUTH-77, AUTH-78), `created_by`,
`created_at`, `expires_at` (zero or absent: never), `last_used_at` *(opt)*,
`revoked_at` *(opt)*. A session a view link made carries `view_link_id`
(AUTH-62..68, AUTH-77, AUTH-78).

**`mirrors`** (core), key: mirror id (sequence). `id`, `from_user_id`,
`to_user_id`, `two_way`, `on_name_clash`, `created_by`, `created_at`,
`last_sync_at`, `last_report`, `not_mirrored`, `last_error` (AUTH-69..76).

**`mirror_links`** (core), key: `<mirror id, 20 digits>|<part>|<source id>`.
`mirror_id`, `part`, `a` (the record on `from_user_id`'s side), `b` (on
`to_user_id`'s), `a_hash` and `b_hash` (sha256 of each record's JSON without
its id, owner and name, at the last sync), `a_name`, `b_name`, `origin` (`a`
or `b`: the side that made the record), `dropped` *(opt)*.

**`meta`** (core): DATA-22.

Go also holds a `schema` bucket; Python holds `sequences`, `sealing` and the
SQLite `user_version` (Implementation notes). The API's own schemas in
`api.json` are views over these records, not copies of them.

## State and flows

Opening the database, in order (a failure at any step stops startup):

```
file exists and sealed the old way?  --> copy, re-seal (DATA-30)
open (lock wait <= 5 s)
create every bucket; new file: write sealing marker
schema version:  new file --> stamp latest
                 > latest --> refuse
                 < latest --> copy, run steps in order (DATA-25)
```

Key rotation, restore and backup work on the file with the server stopped, or
on a snapshot (DATA-36): the file is opened for each with the same sealing
rules. `07-crypto.md` has the rotation order.

## Implementation notes

| | Go | Python |
|---|---|---|
| Engine and file | bbolt, `server/db/db.go`; one `app.db` | SQLite in WAL mode, `app/core/db.py`; one `app.db` (+ `-wal`, `-shm`) |
| Bucket | a bolt bucket; all created by `Open`; `schema` bucket is extra | a table `(key PRIMARY KEY, value BLOB)` per bucket; untyped key column; a connection per operation |
| Integer keys | 8 bytes big-endian (`encryption.Uint64ToBytes`) | SQL integer; 8-byte big-endian only as sealing bound |
| Sequence | bolt's per-bucket sequence | `sequences` table, upserted in a `BEGIN IMMEDIATE` transaction |
| Record encoding | `json.Marshal` of a struct; `omitempty` omits | `json.dumps` compact, sorted keys; writes `null` and zero values |
| Times | RFC 3339 with nanoseconds, `Z` | `datetime.isoformat()`, microseconds, `+00:00` |
| Zero expiry | `0001-01-01T00:00:00Z` (non-pointer `ExpiresAt`) | `null` |
| `deleted_by` cleared | `0` | `null` |
| `meta` encodings | `owner_user_id`: bare number; `password_salt`: bare string; `theme_defaults`: array of themes; `theme_defaults_builtins`: bare number | `owner_user_id`: `{"user_id": n}`; `password_salt`: `{"salt": s}`; `theme_defaults`: `{"themes": [...], "builtins": n}` |
| Soft delete code | `server/models/soft_delete.go` (`SoftDelete` embedded; `markDeleted`, `unmarkDeleted`, `deletedLongAgo`) | `app/models/__init__.py` (`mark_deleted`, `unmark_deleted`, `deleted_long_ago`); `deleted_by` is `null` for none |
| Schema version | `schema` bucket, key `version`, 8-byte big-endian, unsealed | `PRAGMA user_version` |
| Sealing marker | `schema` bucket, key `sealing`, ASCII `2` | table `sealing(version)`, one row `2` |
| Migration step | `Migration{Name, Up(*Tx)}` in `server/db/migrate.go`; `Tx.EachRecord` hands generic JSON with `json.Number`; copy via `Snapshot` | `Migration(name, up(Transaction))` in `app/core/db.py`; records are dicts; copy via `VACUUM INTO` |
| Migration under a live server | bolt's file lock makes it impossible (`manage` opens the file only when the server is stopped, else goes through the control socket) | refused when `server_lock` is held, so `manage` cannot migrate or re-seal under a server |
| Single writer | `bbolt` `Update`; `Store.Write` gives a `Tx` | `BEGIN IMMEDIATE`; `Store.transaction()` gives a `Transaction`; busy timeout 5 s |
| Lost-update guard | `UpdateValue`, `DeleteWhere` | `update_value`, `delete_where` |
| Second process | excluded by bolt's file lock (open times out after 5 s with "is another instance running"); `manage` goes through the control socket; `Exclusive` and `ErrInUse` test the lock | allowed (WAL: readers never block, a writer waits up to the busy timeout); `manage` opens the file directly; `server_lock` (`app/core/server_lock.py`) only tells migration and rotation a server is up |
| Consistent copy | `tx.CopyFile` in a read transaction (`Snapshot`) | `VACUUM INTO` (takes in the `-wal`), made `0600` first |
| Readability check | `CheckFile` decodes every record; refuses an old-way file | `check_file` runs `PRAGMA integrity_check`, refuses an old-way file, decodes every record |
| Extra tables beside buckets | raw `Update` on a bolt transaction | `Store.connect()`; not sealed |
| `encrypt_at_rest` default | on | on (the Python skill describes every record as sealed because that is the default; the switch exists in both) |
| Field list for single-sealed fields | `rekeyFields` in `server/models/rekey.go` | `SEALED_FIELDS` in `app/models/sealed.py` |

## Why

- **Revoke has no restore (DATA-18).** Revoking is the switch for a key that may
  have leaked; an undo would quietly trust it again. Delete is tidying up, and
  tidying up the wrong row is the mistake an undo is for.
- **The CLI hard-deletes (DATA-18).** An operator at a shell has no Undo button,
  so a soft delete there would only leave the row lying around.
- **What a refused restore answers (DATA-16).** Past the window it is 409; a row
  that is not deleted is 404; a key an admin deleted is the admin's to bring back,
  not its owner's (403). Restoring a key keeps the live-key cap, checked in the
  same transaction as the restore (409 when full). Deleting a row already deleted
  is "not found".
- **A new deletable record (DATA-14 to DATA-17).** It follows the same pattern: the
  two fields on the record, mark and unmark in update-in-place, deleted rows
  filtered out of its listing and loader, a restore route that refuses as
  DATA-16 does, and the window checked in its purge.
- **Undoing an edit uses compare-and-set.** The request carries the value it
  expects to replace (`expect`), checked in the same transaction, and a mismatch
  is 409 with the current value, so undoing a rename never overwrites one made in
  another tab since.
- **Records, not columns (DATA-3, DATA-26).** Encrypting individual columns would
  make encryption something every model has to remember, and a forgotten one is a
  plaintext leak nobody notices. Encrypting whole records in one place makes it
  automatic: a new model is encrypted by construction, and no future model can
  forget to.
- **Losing the key loses the data (DATA-26).** The cost is real and worth stating
  plainly to the user: lose the secret key and the database is unreadable. There
  is no recovery. Turn sealing off (`server.encrypt_at_rest: false`) when
  operational simplicity beats at-rest confidentiality -- the data is not
  sensitive, or disk encryption already covers it.
- **A moved record must not open (DATA-26).** A record is sealed to where it sits.
  Someone who can write the database file but has no secret key (a backup, a
  restore pipeline, shared storage) used to be able to copy the owner's `users`
  record over another account's, and that account's cookie then passed the owner
  check. Now a moved record fails to open. They can still delete records, or put
  back an older copy of the same one.
- **Old databases (DATA-30).** Re-sealing reads either way and writes the new
  way, so rotating the key and restoring an old backup do the same. Log lines
  written before subkeys still read, with the secret key itself; the next
  rotation re-seals them.
- **Keep migration steps quick (DATA-25).** There is one writer, and nothing else
  runs until the steps finish, so a long migration is a long startup. A database
  newer than the build is refused, rather than read by code that would not know
  what the new shape means; so is a backup from one. To go back to an older
  build, restore the `before-migration` copy.
- **Where state lives (DATA-1, CFG-48).** Everything the app persists lives in one
  directory, and everything it can be told in one `config.yaml`; the reasons are in
  `09-config.md` Why.
