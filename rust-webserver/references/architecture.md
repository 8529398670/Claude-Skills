# Architecture

How the template is put together, and how to add to it. Behaviour is in
`../../webserver-spec/spec/`; this file is the Rust *how*. The reasons for the
big decisions, and the gaps found while building, are in `../DESIGN.md`.

## The rule

The template is built from the spec, one numbered rule at a time. A comment
that ends in a rule id, such as `(HTTP-5)`, names the rule that code carries
out. Keep that habit: when a change implements or bends a rule, say which. If
the template has to differ from the spec, add an entry to `deviations.md` in
the same change.

## Stack

| | |
|---|---|
| Language | Rust 1.95, edition 2024 (`Cargo.toml`) |
| HTTP | axum 0.8 with `http1` and `tokio` only, on tokio |
| Storage | redb 5: one file per database, one process holds it |
| Records | serde JSON, sealed with XChaCha20-Poly1305 (`src/encryption.rs`) |
| Passwords | bcrypt, called from `src/encryption.rs` |
| Outbound HTTP | reqwest with rustls (webhooks, mirrors) |
| YAML | `saphyr-parser`, with the template's own reader and editor in `src/config/` |
| Routes | `inventory` collects every `#[route]` at link time |
| Macros | the `macros` crate: `#[route]`, `#[schema]` |
| Tests | the standard test harness, `tempfile` for databases |

There is no `async` in a handler. The pipeline runs every handler on a
blocking thread (`spawn_blocking`), so a handler may call the store, bcrypt
and the filesystem directly.

## Structure

```
macros/src/            lib.rs, route.rs, schema.rs: the proc macros
src/
  main.rs              dispatch: server, manage, config, health, version
  server.rs            start, first-run banner, graceful stop (10 s to drain
                       requests, 5 s for jobs)
  app.rs               `App`: everything a request may need, made once
  app_info.rs          NAME and SLUG, the placeholders' home in Rust
  http/                pipeline.rs, ctx.rs, route.rs, response.rs, limits.rs,
                       headers.rs
  routes/              one file per area; mod.rs lists them
  models/              records and the rules on them
  security/            who is asking (mod.rs), and what they may do (guards.rs)
  db/                  the store, buckets, migrations
  config/              settings, validation, `config` subcommands, live reload
  instances/           the registry, scopes, instance operations (spec 14)
  jobs/                the registry (mod.rs), the template's jobs (builtin.rs)
  logs/  instance_logs.rs   the activity log, one per scope
  live/                event streams and live reload
  backup/  rotate.rs   container backups, instance exports, key rotation
  apidoc/  mcp.rs      the reference files, and POST /mcp
  assets/  pages.rs  brand/  language.rs   the frontend's files and icons
  errors.rs  features.rs  maintenance.rs  metrics.rs  healthcheck.rs
  error_page.rs  banner.rs  disk.rs  time.rs  encryption.rs
  manage/              the `manage` command (docker-and-deployment.md)
  control/             the control socket `manage` reaches a running server by
  contract_tests.rs    the reference files say what the routes say
config/                defaults.yaml and the generated reference files
docker/  scripts/  misc/
```

### One request

`src/http/pipeline.rs` is HTTP-5, in this order:

1. rate limit by client address;
2. read the body under `server.body_limit_bytes` (a route with `stream_body`
   gets a reader instead);
3. `security::identify`: a session cookie, or an API key;
4. build the `Ctx`;
5. the instance's rate limit;
6. control's allowlist (`guards::control_may_call`): in the control scope an
   API path that is not listed answers 404;
7. maintenance mode;
8. `guards::view_only`: what a viewer or a view link may not send;
9. find the route, or hand a GET to `pages::serve` (the page, its files and
   icons);
10. the route's guards, then its handler.

Every reply carries `X-Request-ID`, and `/api/*` replies carry
`X-App-Version`. A renewed session cookie is sent after the route has run,
and never on a reply a shared cache may keep (AUTH-9).

### Routes

A route is a function with an attribute. `src/routes/mod.rs` lists the files:
`mod notes;`. `inventory` finds the routes, so nothing else registers them.

```rust
#[route("POST /api/x", summary = "...", tag = "...", ...)]
fn name(c: &Ctx, input: In) -> Result<Out> { ... }
```

- The handler takes the `Ctx` and, when the route has input, one `#[schema]`
  type. A route with no input has no second argument.
- It returns a `#[schema]` type. A route that writes its own reply, such as
  a download, returns `Result<Response>` instead.
- `c.app` is the `Arc<App>`. There is no `app` argument.
- Input is read from the path, the query and the JSON body into one struct.
  `#[field(path)]` and `#[field(query)]` mark where a field comes from.

Arguments of `#[route]`:

| Argument | Meaning |
|---|---|
| `summary`, `tag` | the OpenAPI summary and group |
| `status` | the success status (default 200) |
| `errors = [404, ...]` | the statuses beyond the usual ones that the route documents. Only 400, 401, 403, 404, 409, 410, 413, 429 and 503 are allowed |
| `access` | `PUBLIC`, `SIGNED` (default), `SESSION_ONLY`, `KEY_ONLY` |
| `role` | `ADMIN`, `INSTANCE_ADMIN`, `OWNER` |
| `feature = "x"` | the route answers 404 when feature x is off |
| `mcp = "name"` | expose it as that MCP tool |
| `mcp_http = "reason"` | the route has no tool: the reason is listed as `http_only` in `mcp.json` and `mcp.md` |
| `mcp_title`, `mcp_description`, `mcp_note` | the tool's texts |
| `bulk`, `bulk_path` | add `POST /api/bulk/<path>` and the tool `<name>_bulk` (at most 100 items) |
| `body_type`, `reply_type`, `reply_description`, `raw_body` | for a route whose body is not JSON |
| `guards = [f, ...]` | extra checks `fn(&Ctx) -> Result<()>`, run after the access check |
| `call = f` | a different function for the MCP tool |
| bare words | `stream_body`, `no_csrf`, `no_switch`, `read_only`, `destructive`, `admin_only` |

A route a key may call (`access` is `SIGNED` or `KEY_ONLY`, and `role` is not
`OWNER`) must have `mcp` or `mcp_http`, or `scripts/api_docs.sh` reports a
problem (MCP-15). `mcp` and `mcp_http` together, and two tools of one name, are
problems too.

Field attributes, in `#[field(...)]`: `path`, `query` (or `query = "wire"`),
`omit`, `nullable`, `rename`, `error`, `feature`, `one_of`, `min_length`,
`max_length`, `minimum`, `maximum`, `min_items`, `max_items`, `pattern`,
`format`, `default`, `example`, `flatten`. A field is required unless it is
`omit`, has a `default`, or is a query field. An `Option<T>` is nullable unless
it is `omit`. A `///` comment on a field or a handler becomes its description,
so write them for the person reading `api.md`.

`#[schema]` derives `Debug`, `Clone`, `Serialize`, `Deserialize` and
`ApiType`. `#[schema(name = "X", doc = "...")]` sets the schema's name and
description. `#[schema(one_of)]` is for an enum whose variants are shapes.
`ApiType` is already implemented for `String`, `bool`, `i32`, `i64`, `u16`,
`u32`, `u64`, `usize`, `f64`, `Time`, `Role`, `serde_json::Value`, `()`,
`Option<T>`, `Box<T>`, `Vec<T>` and `BTreeMap<String, T>`. A `#[schema]` enum
becomes snake_case words.

Lists use `routes/paging.rs`: a `#[field(flatten)] page: Page` input
(`limit` 1 to 1000, default 200, and `offset`), and `Page::cut`, `contains`
and `sort_rows` for the reply, which carries `next`, `total` and the rows.

### Errors

A handler returns `Result<T>` (`anyhow`). To refuse, return a `Refusal`
(`src/errors.rs`):

| | |
|---|---|
| `invalid(msg)` | 400; `.field("name")` points at an input |
| `forbidden(code, msg)` | 403 with a machine code |
| `not_found(msg)` | 404 |
| `conflict(msg)` | 409 |
| `refuse(status, msg)` | any other status; `.code(..)`, `.retry_after(..)` |

Any other error is logged with its request id and answered as a 500 that says
only `internal error` and the id (HTTP-17, HTTP-18).

### The `Ctx`

What a handler gets from `c`: `c.actor()?` (who, with `.by()` for the `By` that
signs a change), `c.user_id()?`, `c.scope()?` (the instance or control),
`c.store()?`, `c.config()` (a snapshot), `c.base_url()`, `c.header(name)`,
`c.query(name)`, `c.body_bytes()`, and `c.audit(kind, message, json)` for the
activity log when the `logs` piece is in.

`c.store()?.write(|tx| ...)` is the only way to change data. It takes the
single writer (waiting 5 seconds, then failing with `Busy`) and commits when the
closure returns `Ok`. `c.store()?.read(|tx| ...)` reads a snapshot.

### The store

`src/db/mod.rs`: named buckets of JSON records in one redb file.
`Tx` has `get`, `put`, `delete`, `entries`, `entries_from`, `list`, `find`,
`update`, `delete_where`, `next_id` and `after_commit`. A key is a `u64` or
text. Each record is sealed with a key bound to its bucket and key, so a
record copied to another place does not open.

## Adding to the template

The examples below build one small area, notes, from the bottom up. Each piece
is copied from a pattern the template already has. Where a pattern is one of
the template's own files, it is named.

### A model function

`src/models/notes.rs`, after `src/models/shortcuts.rs` and
`src/models/files.rs`. A stored record, a view of it for the API, and the
rules.

```rust
//! Notes: a short title an account keeps for itself.

use macros::schema;
use serde::{Deserialize, Serialize};

use crate::db::{NOTES, Tx};
use crate::encryption;
use crate::errors::{Result, invalid, not_found};
use crate::time::Time;

pub const MAX_TITLE: usize = 120;

/// What is stored.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub user_id: u64,
    pub title: String,
    pub created_at: Option<Time>,
}

/// A note as the API shows it.
#[schema(name = "Note")]
pub struct NoteView {
    pub id: String,
    pub title: String,
    pub created_at: Time,
}

impl Note {
    pub fn view(&self) -> NoteView {
        NoteView {
            id: self.id.clone(),
            title: self.title.clone(),
            created_at: self.created_at.unwrap_or(Time::ZERO),
        }
    }
}

pub fn create(tx: &Tx, user_id: u64, title: &str) -> Result<Note> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE {
        return Err(invalid(format!("title must be 1 to {MAX_TITLE} characters"))
            .field("title")
            .into());
    }
    let note = Note {
        id: encryption::random_token::<12>(),
        user_id,
        title: title.to_string(),
        created_at: Some(Time::now()),
    };
    tx.put(NOTES, &note.id, &note)?;
    Ok(note)
}

/// The account's notes, newest first.
pub fn list(tx: &Tx, user_id: u64) -> Result<Vec<Note>> {
    let mut notes: Vec<Note> =
        tx.list::<Note>(NOTES)?.into_iter().filter(|note| note.user_id == user_id).collect();
    notes.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(notes)
}

pub fn delete(tx: &Tx, user_id: u64, id: &str) -> Result<()> {
    tx.get::<Note>(NOTES, id)?
        .filter(|note| note.user_id == user_id)
        .ok_or_else(|| not_found("no such note"))?;
    tx.delete(NOTES, id)?;
    Ok(())
}
```

Then register it:

- `src/db/mod.rs`: `pub const NOTES: Bucket = Bucket("notes");` beside the
  other buckets, and `NOTES` in `BUCKETS`. A new bucket needs no migration:
  every bucket in `BUCKETS` is created when a database is opened.
- `src/models/mod.rs`: `pub mod notes;`
- To make notes follow an account when it is copied, mirrored, exported or
  moved (AUTH-57), list them in `app_parts()` in `src/models/user_data.rs`.
  A record that carries `id`, `user_id` and `name` is the common case:
  `Part::records("notes", NOTES, 80)`. This `Note` has `title` and no `name`,
  so it would need `Part::custom` or a field called `name`.

A rule that has to hold on every path to a record belongs in the model, as
above, and not in the route.

### A route with `#[route]` and `#[schema]` types

`src/routes/notes.rs`. The shapes are those of `src/routes/admin.rs` and
`src/routes/shortcuts.rs`.

```rust
use macros::{route, schema};

use crate::errors::Result;
use crate::http::Ctx;
use crate::models::notes::{self, NoteView};

// >>> feature:logs
use crate::logs::Kind;
// <<< feature:logs

// >>> feature:logs|webhooks
use serde_json::json;
// <<< feature:logs|webhooks

// >>> feature:webhooks
use crate::models::webhooks::{self, event};
// <<< feature:webhooks

#[schema]
pub struct CreateNoteIn {
    /// The note's title, 1 to 120 characters.
    #[field(max_length = 120, error = "title must be 1 to 120 characters")]
    pub title: String,
}

#[schema]
pub struct CreateNoteOut {
    pub ok: bool,
    pub note: NoteView,
}

/// Add a note to your own list.
#[route(
    "POST /api/notes",
    summary = "Add a note",
    tag = "Notes",
    mcp = "create_note",  // feature:mcp
)]
fn create_note(c: &Ctx, input: CreateNoteIn) -> Result<CreateNoteOut> {
    let user_id = c.user_id()?;
    let by = c.actor()?.by(); // feature:webhooks
    let note = c.store()?.write(|tx| {
        let note = notes::create(tx, user_id, &input.title)?;
        // >>> feature:webhooks
        webhooks::emit(tx, &by, event::NOTE_CREATED, json!({"note_id": note.id}));
        // <<< feature:webhooks
        Ok(note)
    })?;
    // >>> feature:logs
    c.audit(Kind::Ui, "note added", json!({"note_id": note.id}));
    // <<< feature:logs
    Ok(CreateNoteOut { ok: true, note: note.view() })
}

#[schema]
pub struct ListNotesOut {
    pub notes: Vec<NoteView>,
}

/// Your notes, newest first.
#[route(
    "GET /api/notes",
    summary = "List your notes",
    tag = "Notes",
    mcp = "list_notes",  // feature:mcp
)]
fn list_notes(c: &Ctx) -> Result<ListNotesOut> {
    let user_id = c.user_id()?;
    let rows = c.store()?.read(|tx| notes::list(tx, user_id))?;
    Ok(ListNotesOut { notes: rows.iter().map(notes::Note::view).collect() })
}

#[schema]
pub struct DeleteNoteIn {
    /// The note's id, from GET /api/notes (list_notes over MCP).
    #[field(path, min_length = 1, error = "invalid note id")]
    pub id: String,
}

#[schema]
pub struct DeleteNoteOut {
    pub ok: bool,
}

/// Delete one of your notes. It cannot be undone.
#[route(
    "POST /api/notes/{id}/delete",
    summary = "Delete a note",
    tag = "Notes",
    errors = [404],
    bulk,
    mcp = "delete_note",  // feature:mcp
    destructive,  // feature:mcp
)]
fn delete_note(c: &Ctx, input: DeleteNoteIn) -> Result<DeleteNoteOut> {
    let user_id = c.user_id()?;
    c.store()?.write(|tx| notes::delete(tx, user_id, &input.id))?;
    Ok(DeleteNoteOut { ok: true })
}
```

Then:

- add `mod notes;` to `src/routes/mod.rs`;
- run `scripts/api_docs.sh`, which rewrites `config/api.json`, `api.md`,
  `mcp.json` and `mcp.md`. `the_reference_files_are_current` in
  `src/contract_tests.rs` fails until it has;
- a route's text is what a person and an agent read: a `///` comment on the
  handler is its description, and one on a field is the field's.

`mcp` and `destructive` carry `// feature:mcp` because they do not exist in a
project without `mcp`. `src/routes/admin.rs` also fences a multi-line
`mcp_note` in a `// >>> feature:mcp` block.

For a bulk twin of a route, add `bulk`. It adds `POST /api/bulk/notes/delete`
and the tool `delete_note_bulk`, with at most 100 items, each run on its own.

### A migration

The template has none yet: `INSTANCE_MIGRATIONS` and `CONTROL_MIGRATIONS` in
`src/db/mod.rs` are empty. A step works on `serde_json::Value`, never on the
model's type, because the model moves on and the step must keep working.

```rust
use crate::db::{Migration, NOTES, Tx};
use crate::errors::Result;

pub const INSTANCE_MIGRATIONS: &[Migration] =
    &[Migration { name: "notes-pinned", up: notes_pinned }];

fn notes_pinned(tx: &Tx) -> Result<()> {
    for (key, mut note) in tx.entries::<serde_json::Value>(NOTES)? {
        if note.get("pinned").is_none() {
            note["pinned"] = serde_json::json!(false);
        }
        tx.put(NOTES, key.as_slice(), &note)?;
    }
    Ok(())
}
```

- Append to the list. A step that has shipped is never edited, moved or
  removed (DATA-25).
- A database with a version this build does not know refuses to open, and
  says so.
- Before it runs the missing steps, the build copies the file to
  `<name>.before-migration-v<version>-<stamp>`. Each step commits together
  with the version it brings, so a failed step leaves the last good version.
- `INSTANCE_MIGRATIONS` runs on every instance's `app.db`.
  `CONTROL_MIGRATIONS` runs on `control.db`. Most app data is in instances.

### A job

`src/jobs/builtin.rs`, whole-file `feature:jobs`. `definitions()` lists the
jobs. A job is a function `fn(&App) -> Result<String>` whose string is the
note recorded for the run. `each` runs it once in the control scope and
in every active instance, and a failure in one does not stop the others.

```rust
use crate::db::NOTES;
use crate::models::notes::Note;

fn sweep_notes(app: &App) -> Result<String> {
    each(app, "notes", |scope| {
        scope.store.write(|tx| tx.delete_where::<Note>(NOTES, |note| note.title.is_empty()))
    })
    .into_result(|counts| format!("removed {}", counts.iter().sum::<usize>()))
}
```

and in `definitions()`:

```rust
defs.push(def("notes", HOURLY, blocking(app, sweep_notes)));
```

`blocking` runs it on a blocking thread, where a panic is a failed run.
`HOURLY` is a constant at the top of the file; others are one-off
`Duration`s, such as `MIRRORS_EVERY`. The scheduler ticks every 30 seconds.
A failed run queues a `job.failed` webhook (see `deviations.md`). A job that
awaits instead of blocking uses `awaiting`, as the `webhooks` job does.

### An activity-log entry

`c.audit(kind, message, json)` in a handler, after the change has committed:

```rust
c.audit(Kind::Admin, "user disabled set", json!({"user_id": id, "disabled": true})); // feature:logs
```

`Kind` is `Request`, `Ui`, `Auth`, `Admin`, `Error` or `System` (in
`crate::logs`). Put ids and labels in the JSON, never a secret or a whole
record. Credentials in a path (`/login/`, `/join/`, `/view/`) are redacted by
the log itself. `c.audit` exists only with the `logs` piece, so a handler that
calls it fences the call, and its `use`, with `feature:logs`: one line with a
trailing marker, or a `// >>> feature:logs` block as in the route above.

### A webhook event

In `src/models/webhooks.rs`, append the constant to `pub mod event` and to
`event::ALL`:

```rust
pub const NOTE_CREATED: &str = "note.created";
// and in ALL:
NOTE_CREATED,
```

Then emit it, in the same transaction as the change, with ids only (HOOK-3,
HOOK-6):

```rust
webhooks::emit(tx, &by, event::NOTE_CREATED, json!({"note_id": note.id}));
```

`emit` queues one delivery for each endpoint that wants the event, and wakes
the sender when the transaction commits. A failure to queue never fails the
caller. The spec lists the events in `spec/08-background.md`; an event the
spec does not list belongs in `deviations.md`.

### A new feature

A feature is code that a project can be scaffolded without. Four things make
one.

1. **Markers.** `scripts/prune.py` cuts by these comments, in the file's own
   comment syntax. `//` is Rust; `#` is toml, yaml and shell.

   | Marker | Cuts |
   |---|---|
   | `// feature:x` at the end of a line | that line: a `mod x;`, a match arm, a struct field |
   | `// >>> feature:x` ... `// <<< feature:x` | the block, markers included |
   | `// whole-file feature:x` in the first ten lines | the file |

   An expression is `x`, `!x` (code only a project without x needs) or `a|b`
   (kept if either is on). Every marker is removed from every project, so a
   scaffolded project reads as plain code. A file that cannot carry a comment
   is listed in `DATA_FILES` in `scripts/scaffold.py`, and `config/api.json`
   carries an `x-feature` key, which the generator writes from a route's
   `feature` and a field's `#[field(feature = "x")]`.

2. **The switch.** `feature = "x"` on each route. An arm in
   `src/features.rs::is_on`:

   ```rust
   "x" => config.x.enabled, // feature:x
   ```

   and a `[live]` key `x.enabled` in `config/defaults.yaml` (see
   `configuration.md`, "Adding a setting"). A route whose feature is off
   answers 404 (HTTP-4).

3. **The portal's view.** `x_enabled: on("x"), // feature:x` in
   `routes/account.rs` (`/api/me`), with the field in `routes/types.rs`:

   ```rust
   // >>> feature:x
   /// x.enabled: whether X is on.
   #[field(feature = "x")]
   pub x_enabled: bool,
   // <<< feature:x
   ```

4. **The scaffolder.** For a feature the user can choose, add it to
   `FEATURES` in `scripts/scaffold.py` (its config key, and what it needs),
   with its files in `DATA_FILES` if they cannot carry a marker. For a part
   with no switch, add it to `PIECES`. Add an entry to `../UPGRADING.md`.

A piece such as `logs` or `jobs` works the same way but has no
`is_on` arm and no setting, and is named in `--without`.

### Live screens

A screen that must update when data changes publishes a topic, and the page
watches it:

```rust
c.app.changes.publish(&scope.id, "notes");
```

A topic matches `^[a-z][a-z0-9_]{0,39}$`. A stream has 1 to 32 topics, from
`GET /api/changes`. The page side is `Changes.watch` in the frontend. The
jobs screen does this through `jobs_changed()`.

### A test

Model tests sit beside the model. An inline `mod tests` stays in a scaffolded
project; a test file of its own (`#[cfg(test)] mod x;`) is removed unless
`--tests` was given. The helpers:

- `crate::models::credentials::test_support::{store, account, by, policy}`:
  a temporary store and an account in it.
- `crate::models::test_world::World`: a store, a `Places`, and
  `.user(name, Role)` and `.by(&user)`.

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Role;
    use crate::models::credentials::test_support::{account, store};

    #[test]
    fn a_note_is_only_its_owners() {
        let (_folder, store) = store();
        let ann = account(&store, "Ann", Role::User);
        let bob = account(&store, "Bob", Role::User);
        let note = store.write(|tx| create(tx, ann.id, "Buy milk")).unwrap();
        assert!(store.write(|tx| delete(tx, bob.id, &note.id)).is_err());
        assert!(store.write(|tx| delete(tx, ann.id, &note.id)).is_ok());
    }
}
```

The template has no HTTP-level route tests. A route's behaviour is held by
its model's tests, and its declaration by `src/contract_tests.rs`. The JSON
fixtures shared with the other skills are copies in `src/**/testdata/`. Run the tests with `cargo test`.

## Configuration, brand, assets

- Settings are in `configuration.md`.
- `src/brand.rs` draws the app's icon from `src/brand_glyphs.txt` (the outlines
  of A to Z and 0 to 9) with the `png` crate, and serves `/favicon.ico`,
  `/icon.svg`, `/icon-192.png`, `/icon-512.png`, `/apple-touch-icon.png`,
  `/site.webmanifest` and `/js/brand.js`. A `static/icon.png` of the project's
  own is scaled with a box filter instead. See `ui.md`.
- `src/assets.rs` serves `server.static_dir` when that folder exists, and the
  copy compiled in with `include_dir!` when it does not. Text files are sent
  `private, no-cache` with a weak ETag and gzip. Other files get seven days.
- `src/language.rs` compiles `config/language.yaml` in.

## Known limits

- One process holds a database. `manage` therefore asks the running server
  over the control socket, and a restore or a key rotation needs the server
  stopped.
- The writer is single: a write waits up to five seconds, then fails with
  `Busy` ("the database is busy: a writer waited too long").
- A handler runs on a blocking thread. Do not hold a transaction across a
  network call.
