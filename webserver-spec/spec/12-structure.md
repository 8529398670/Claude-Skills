# 12. Structure: modules, files, markers, where a new feature goes

## Purpose

Where each responsibility lives in the templates, what may depend on what,
how a project is cut down to the features it keeps, and where a new feature goes.
Rule prefix: `STRUCT-`. The behavior of each module is specified in its own
section; this one is the map.

## Rules

### Modules and dependencies

- **STRUCT-1** The server MUST be organized as the logical modules below, each
  with one responsibility. A port may fold two into one file or package, but
  MUST keep the dependency direction: a module depends only on modules in rows
  above it in the table, never on one below or beside it that is not listed.
- **STRUCT-2** Dependencies MUST NOT form a cycle between modules. (Python's
  `core.db` and `models.sealed` import each other for the sealing helpers; that
  one cycle is a template wart a port SHOULD NOT copy.)

  | Layer | Module | Responsibility | May depend on |
  |---|---|---|---|
  | 0 | encryption | Primitives: sealing, key derivation, token hashing, TOTP. No I/O | nothing |
  | 0 | language, assets, static, stream, livereload, metrics, disk | Leaves: UI strings; embedded or on-disk files; the static file server; server-sent events; the live-reload signal; counters; free disk space | nothing (disk, metrics, stream, livereload, language, assets, static) |
  | 1 | config | Load, validate, write `config.yaml`; secret key; paths; `config` command; live reload; layout (host or container) | encryption |
  | 1 | apidoc | Route declarations from comments or decorators, the OpenAPI and MCP documents, the generated route table | (leaf; reads only the declared routes) |
  | 2 | db | The store, buckets or tables, migrations, the server lock | config, encryption |
  | 3 | models | Every stored record and the rules on it (users, links, sessions, keys, files, webhooks, themes, portal) | config, db, encryption |
  | 3 | logs | The activity log: entries, redaction, daily files, query | config, encryption |
  | 4 | security | Authentication of a request: session, API key, CSRF, role guard, rate limits, the ladder | apidoc, config, db, encryption, logs, models |
  | 4 | webhooks | Outbound event delivery | config, db, encryption, models |
  | 4 | backup, rotate | Backup archive and restore; key rotation | config, db, encryption, models (rotate also logs) |
  | 4 | bootstrap | First-run owner and the credential printers | config, db, models |
  | 5 | middleware | Request id, request log, maintenance, no-store, error pages, metrics, the security headers | apidoc, config, encryption, errorpage, logs, metrics, security |
  | 5 | mcp | The `POST /mcp` JSON-RPC server and tool registry | apidoc, models, security |
  | 5 | jobs | The job registry and the stock jobs (housekeeping, backups, file cleanup) | backup, config, db, logs, models |
  | 6 | routes | Every HTTP route, one file per area; the glue between a request and the models | everything above |
  | 6 | brand | The app's name, icon and theme served to the browser | config, static |
  | 7 | manage, control | The admin CLI; the Go control socket | backup, bootstrap, config, db, logs, models, rotate (manage also control) |
  | 7 | healthcheck | The `health` command | config |
  | 8 | bootstrap of the process (`main`) | Wires config, db, jobs, routes and the server; starts and stops them in order | all |

- **STRUCT-3** Routes MUST stay thin (OVR-2): validate input, call a model
  function, shape the reply. A rule that must hold on every door (the web, MCP,
  the CLI) MUST live in a model function, never in a route handler.
- **STRUCT-4** The web routes, the MCP tools and the CLI MUST reach the same model
  functions. An MCP tool is declared on the route it stands for (04), so the two
  cannot drift.
- **STRUCT-5** Process wiring MUST be explicit, in one place (`main`): open the
  store, build the registries, register the jobs, mount the routes, start; and on
  signal, stop in the order of OPS-9 and CLI-21. Modules MUST NOT start
  goroutines or tasks on import.

### Shared layout: `config/`, `static/`, top level

- **STRUCT-6** The templates share these directories byte for byte except where
  a section says otherwise:

  | Path | Holds |
  |---|---|
  | `config/api.json`, `config/api.md` | the OpenAPI 3.1 document and its markdown form (feature `openapi`) |
  | `config/mcp.json`, `config/mcp.md` | the MCP tool manifest and its markdown form (feature `mcp`) |
  | `config/defaults.yaml` | every key, default, help text and apply tag |
  | `config/config.example.yaml` | every default as a ready-to-copy file, no secret |
  | `config/example_header.yaml` | the comment block placed at the top of a new `config.yaml` |
  | `config/language.yaml` | every user-facing string, keyed by screen |
  | `config/config.yaml`, `config/secret.key` | the deployment's own; **gitignored**; never in an image |
  | `static/index.html` | the one page |
  | `static/docs.html` | the API and MCP reference page |
  | `static/robots.txt` | disallow all |
  | `static/css/style.css`, `docs.css` | all styling |
  | `static/vendor/` | third-party libraries, self-hosted, refreshed by `misc/vendor.sh` |
  | `static/js/*.js` | one file per screen or concern: `about api app docs dom files fresh i18n invites jobs join keys live login_links logs mcp nav pager password pin portal qr sessions settings shortcuts theme themes_editor track two_factor undo webhooks` |
  | `scripts/`, `docker/` | OPS-5 and following |
  | `misc/vendor.sh` | refetches `static/vendor/` |
  | `.dockerignore`, `.gitignore`, `.gitattributes` | what stays out of the image; what stays out of git; line endings |

- **STRUCT-7** The frontend MUST have no build step (OVR-3): every file in
  `static/` is served as written. The rules for `static/` are in `10-frontend.md`.

### Features, markers and cutting

- **STRUCT-8** Code that exists only with a feature MUST be fenced with markers
  so a script can remove it exactly. Marker comment syntax: `//` in Go, `#` in
  Python, YAML and shell, `<!-- -->` in HTML. Forms, with `x` the feature name:
  1. a block, `>>> feature:x` on its own line to `<<< feature:x`;
  2. a trailing `feature:x` on one line, cutting that line;
  3. `whole-file feature:x` within the first 10 lines, cutting the file;
  4. in JSON, which cannot carry a comment, an `x-feature` key on the object
     (`config/api.json`), and, for files that cannot carry a marker at all, an
     entry in the cutter's `DATA_FILES` table.
  An expression may be `!x` (kept only when `x` is cut) or `a|b` (kept when
  either is present). Blocks MAY nest.
- **STRUCT-9** The feature names are `files`, `api_keys`, `mcp`, `webhooks`,
  `invite_links`, `passwords`, `two_factor`, `metrics`, `backups`, and the
  pieces `logs`, `sessions`, `jobs`, `maintenance`, `settings`, `appearance`,
  `shortcuts`, `openapi`, `about` (`01-overview.md`). `api_keys` is always on;
  a request to cut it is ignored.
- **STRUCT-10** `scripts/scaffold.py` (in each skill) makes a project from the
  template. It MUST: copy the template, replace the placeholders
  (STRUCT-12), cut the features not kept, regenerate `config/api.json`,
  `mcp.json`, `api.md` and `mcp.md` for what is left, fill `docker.host_port`
  and `server.port` with one free random port in 20000-39999, remove the demo
  block (OPS-42), write `.skill-origin.yaml`, and, unless asked otherwise, keep
  the tests that cover the kept features. Options: `--features`, `--without`,
  `--prune` (what to cut: `none` keeps everything), `--tests`/`--no-tests`,
  `--port`, `--repo` (an existing git repo to fill). Without tests, the files in
  the `KEEP_WITHOUT_TESTS` set still stay (fixtures that non-test code needs).
- **STRUCT-11** `scripts/prune.py` (in each skill) is the cutter `scaffold.py`
  calls and `webserver-upgrade` reuses: it applies STRUCT-8 and drops what only a
  cut feature needs (routes, models, screens, `language.yaml` groups, config keys,
  `static/js` files, tests). It MUST leave a project that builds, starts and
  passes its remaining tests.
- **STRUCT-12** Placeholders replaced at scaffold time: `{{PROJECT_NAME}}` (the
  display name), `{{PROJECT_SLUG}}` (the lowercase name for the app dir, the
  binary, the image and the container), and, Go only, `{{MODULE_PATH}}` (the Go
  module path in `go.mod` and imports). A name containing `"`, a backslash or a
  newline MUST be refused (it is written into quoted strings).
- **STRUCT-13** Generated files MUST be regenerated, never edited by hand, and a
  test MUST fail while one is stale:

  | File | Made by | Stale-check |
  |---|---|---|
  | `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md` | `scripts/api_docs.sh` (OPS-18) from the route declarations | Go `TestAPIDocsAreCurrent`; Python `test_api_docs.py`; Rust `src/contract_tests.rs` |
  | Go `server/routes/routes_generated.go` | `go generate ./server/routes` (`server/apidoc/gen`, using `server/apidoc/routegen` to read the `@route` comments) | `TestTheRouteTableIsCurrent` |
  | `config/config.example.yaml` | `config example` from `defaults.yaml` | config tests |

  In the skill (not in a project), `scripts/refresh_api_docs.py` regenerates the
  template's own copies: it scaffolds with everything on, runs `api_docs.sh`,
  copies the four files back and restores `{{PROJECT_NAME}}`. `prune.py` renders
  `api.md` and `mcp.md` for a cut project with the Python renderer for every
  template, which produces the same bytes as Go's and Rust's.

### Tests

- **STRUCT-14** Tests MUST cover every rule marked MUST in this spec that code
  can check, and they ship in the project unless it is scaffolded with
  `--no-tests`. Both suites MUST be fast (seconds, no network, no Docker) so they
  run before every change. Fixtures shared between implementations are the JSON
  files named in `13-conformance.md` (`webhook_cases.json`, `yaml_edit_cases.json`).
- **STRUCT-15** `webserver-spec/tests/test_spec_coverage.py` fails when a route, a
  config key, a language group or an MCP tool exists in a template and is not
  named in the spec. It checks coverage, not correctness.

### Where a new feature goes

- **STRUCT-16** A new feature MUST be marked (STRUCT-8) when it is meant to be
  optional, switched by a config key (OVR-10), answering 404 while off, and
  listed in the tables here and in `01-overview.md`. A new route defaults to
  "any signed-in user"; narrowing it to `admin` or `owner` is an explicit
  `access` on the route.
- **STRUCT-17** After any change to a route or MCP tool, `scripts/api_docs.sh`
  MUST be run and its output committed (STRUCT-13).

  | Add | Go | Python |
  |---|---|---|
  | A record | a bucket name in `bucketNames` (`server/db/db.go`) and `server/models/<x>.go`; a migration if existing data changes (`server/db/migrate.go`) | a name in `BUCKETS` (`app/core/db.py`) and `app/models/<x>.py`; an entry in `MIGRATIONS` if existing data changes |
  | A route | an annotated method in `server/routes/<area>.go` with a `// @route(...)` comment, then `scripts/api_docs.sh` | an `@route(...)` function in `app/routes/<area>.py`, the module named in `MODULES` (`app/routes/__init__.py`); a plain `def` handler runs in a worker thread and calls the models directly (an `async def` one goes through `await run(fn)`); then `scripts/api_docs.sh` |
  | An MCP tool | `mcp="name"` in the route's annotation, fenced `// feature:mcp` | `mcp="name"` on the route, fenced `# feature:mcp` |
  | A screen | a `<section class="view" data-view data-path>` in `static/index.html`, a `static/js/<x>.js` with `init()`, a nav link | same |
  | Language strings | keys in `config/language.yaml`, used with `data-i18n` | same |
  | A config key | `config/defaults.yaml` (with its help text and apply tag), a field in `server/config/config.go`, a line in `build` (and `liveConfig` for a `[live]` key), the validation, and `server/config/command.go` if a script needs it in `config shell` | `config/defaults.yaml`, a dataclass field in `app/core/config.py`, `validate()`, `build_config()` (and `live_config` for a `[live]` key), and `app/core/config_command.py` if a script needs it |
  | A background job | `registry.Register(name, interval, fn)` in `main.go` beside `jobs.Housekeeping` | `registry.register("name", seconds, fn)` in `housekeeping.register` (`app/core/housekeeping.py`); `fn` returns `(note, error)` |
  | An admin CLI command | add to the `backend` interface and both `controlBackend` and `directBackend` in `server/manage/manage.go` | a `command_*` function and its parser entry in `app/manage.py` |
  | A control operation (Go only) | a handler in `server/control/control.go` and a client method in `client.go` | none |
  | A kind of record a person keeps (so "copy-from" copies it, AUTH-57) | in the record's model file, `func init() { models.RegisterUserDataRecords( models.UserDataRecords{ Name: "playlists" , Bucket: BucketPlaylists } ) }` for records with `user_id` and `name`; `models.RegisterUserData( models.UserData{ Name , Copy } )` for records that point at others (read the earlier part's copies with `ids.GetID`); `models.RegisterUserDataNotCopied( name , reason )` for records shared between people | in the record's module, `register_user_data_records(...)`, `register_user_data(name, copy)` or `register_user_data_not_copied(name, reason)` from `app.models.user_data`; the module must be imported at startup |
  | Carrying that kind of record to another instance (AUTH-87) | nothing more for `RegisterUserDataRecords` parts; a custom part sets `Export` (`func( tx , user *User , out *PartWriter ) error`: one `out.Write( record )` per record, as JSON) and `Import` (`func( tx , user *User , in *PartReader , ids *IDMap , opts CopyOptions ) ( PartReport , error )`: `in.Next( &record )` until it is done; map ids with `ids.GetID`, record its own with `ids.SetID`, names with the same clash helper `Copy` uses) on its `UserData`; without them the part is listed as `not transferable yet` | `register_user_data(name, copy, export=..., import_=...)` with the same two shapes (`export(conn, user, out)`, `import_(conn, user, reader, ids, opts) -> PartReport`); `register_user_data_records` parts transfer already |
  | Removing it at the source once it has moved (AUTH-89) | nothing more for `RegisterUserDataRecords` parts; a custom part sets `Left` (`func( tx , user *User ) error`) on its `UserData`, removing what its Export carried; parts registered not copied may set it too | `left=` on `register_user_data(...)` / `register_user_data_not_copied(...)`, `left(conn, user)` |
  | Keeping that kind of record in step through mirrors (AUTH-71) | nothing more for `RegisterUserDataRecords` parts; a custom part sets `Mirror` on its `UserData` to a `models.MirrorPart` (`MirrorFields`, `MirrorList`, `MirrorWrite`, `MirrorDelete`), or `NotMirrored` to say why not | `register_user_data(name, copy, mirror=...)` with a `MirrorPart` from `app.models.mirrors`, or `not_mirrored="reason"`; `register_user_data_records` parts are mirrored already |
  | A webhook event | `server/models/webhook.go` | `app/models/webhooks.py`, emitted through `request.app.state.webhooks.emit` |
  | A vendored library | `misc/vendor.sh` | same |

## Wire formats

- Marker lines: STRUCT-8. The `x-feature` key: `config/api.json`.
- `.skill-origin.yaml`: written by `scaffold.py` at the project root, read by the
  server for `skill` and `skill_commit` in `/api/me` and `version`, and read and
  rewritten by `webserver-upgrade`. Keys: `skill`, `commit` (the skills repo
  commit, or `unknown`), `project_name`, `slug`, `module_path` (Go only),
  `port`, `features` (switched on), `pruned` (cut out, STRUCT-11), `tests`;
  `webserver-upgrade` adds `skipped` (upgrades the user turned down, not offered
  again). A stamp with no `pruned` key predates pruning: `webserver-upgrade`
  counts a part as cut when it is switched off and the app has none of its own
  files, along with anything that needs it, and writes the list on its next
  `apply`.

## State and flows

Scaffolding: template copy, placeholders, `prune.py` for the features not kept,
regeneration of the four contract files (`api_docs.sh` in the project), a port,
`.skill-origin.yaml`. The demo (OPS-41) runs the same path with `--prune none`
into a cache directory and keeps what a running demo owns.

Runtime wiring, common to both implementations:

```
main: config load -> store open -> models/registries -> jobs registered
      -> routes mounted (security, then middleware) -> [Go: control socket]
      -> serve
signal: [Go: control socket closed] -> streams and live reload end
      -> requests drain (10 s) -> jobs stop (5 s) -> store closed
```

### Go file map

Top level of the template:

| Path | Role |
|---|---|
| `main.go` | entry point: dispatches `manage`, `config`, `health`, `version`, `help`, else starts the server; wires config, store, jobs, routes, control socket; shutdown order |
| `go.mod`, `go.sum` | module `{{MODULE_PATH}}`, dependencies |
| `.dockerignore`, `.gitignore`, `.gitattributes` | STRUCT-6 |
| `config/`, `static/`, `scripts/`, `docker/`, `misc/` | STRUCT-6 |

`server/` (one package per directory; test files `*_test.go` sit beside the code):

| Path | Role |
|---|---|
| `server/apidoc/` | `apidoc.go` the OpenAPI/MCP document builder, `route.go` the route declaration type, `reflect.go` schemas from Go types, `bulk.go` the bulk-route wrapper, `codes.go` the error code table, `encode.go`, `check.go` consistency checks, `markdown.go` the `api.md`/`mcp.md` renderer |
| `server/apidoc/routegen/` | reads `@route` comments from the route files |
| `server/apidoc/gen/` | `go generate` entry that writes `routes_generated.go` |
| `server/assets/` | the embedded `config/` copies (`go:embed`) and the lookup of on-disk overrides |
| `server/backup/` | `backup.go`: the backup archive and restore |
| `server/bootstrap/` | `bootstrap.go`: first-run owner; login, invite and key printers |
| `server/brand/` | `brand.go` the app's brand settings, `handler.go` the brand endpoints, `icon.go` the generated icon |
| `server/config/` | `config.go` the config tree, loader, validation, paths; `schema.go` the key table from `defaults.yaml`; `yamledit.go` comment-preserving edits; `live.go` live reload; `secret.go` the key file; `command.go` the `config` command and `config shell`; `layout_host.go` and `layout_container.go` the pinned container layout (build tag `container`); `file_unix.go`, `file_windows.go` per-OS file helpers; `testdata/yaml_edit_cases.json` |
| `server/control/` | `control.go` the unix-socket server, `client.go` the client (CLI-15..21) |
| `server/db/` | `db.go` the store (bolt), bucket names, sealed reads and writes; `migrate.go` |
| `server/disk/` | free-space check, `space_unix.go` and `space_windows.go` |
| `server/encryption/` | `encryption.go` primitives; `testdata/crypto_cases.json` |
| `server/errorpage/` | the HTML error pages |
| `server/healthcheck/` | the `health` command |
| `server/jobs/` | `jobs.go` the registry, `housekeeping.go` the daily jobs, `files.go` upload cleanup |
| `server/language/` | `language.go` loads `language.yaml` |
| `server/livereload/` | live-reload signal for edited static files |
| `server/logs/` | `store.go` daily files, `entry.go` the entry shape, `writer.go`, `query.go`, `redact.go`, `off.go` (the cut-out stub) |
| `server/manage/` | `manage.go` the `manage` command set over a `backend` interface |
| `server/mcp/` | `mcp.go` the JSON-RPC server, `registry.go` tools, `route.go` the route-to-tool bridge |
| `server/metrics/` | counters and the `/metrics` text |
| `server/middleware/` | `middleware.go` the chain, `request_id.go`, `request_log.go`, `maintenance.go`, `no_store.go`, `errors.go`, `metrics.go` |
| `server/models/` | one file per record: `user.go`, `login_token.go`, `session.go`, `api_key.go`, `invite_link.go`, `pin.go`, `password.go`, `two_factor.go`, `sign_in.go`, `credentials.go`, `attempts.go`, `ip_name.go`, `owner.go`, `expiry.go`, `soft_delete.go`, `file.go`, `job.go`, `webhook.go`, `themes.go`, `shortcuts.go`, `portal.go`, `rekey.go`, `user_data.go` and `user_data_files.go` (the user-data registry, AUTH-57), `transfer.go` and `transfer_files.go` (moving an account, AUTH-79), `view_link.go` (AUTH-62), `mirror.go` and `mirror_files.go` (mirrors, AUTH-69) |
| `server/rotate/` | `rotate.go`: key rotation (`manage rotate-key`) |
| `server/routes/` | one file per area: `routes.go` mounting and the `go:generate` line, `routes_generated.go` (generated), `auth.go`, `account.go`, `admin.go`, `sessions.go`, `team.go`, `join.go`, `invite_links.go`, `passwords.go`, `two_factor.go`, `api_keys.go`, `portal.go`, `files.go`, `webhooks.go`, `jobs.go`, `logs.go`, `audit.go`, `metrics.go`, `maintenance.go`, `settings.go`, `shortcuts.go`, `themes.go`, `language.go`, `openapi.go`, `api_docs_md.go`, `mcp_manifest.go`, `mcp_tools.go`, `mcp_tools_accounts.go`, `pagination.go`, `ready.go` |
| `server/security/` | `security.go` authentication, CSRF, role guard, rate limits |
| `server/static/` | `static.go` the static file server (embedded or on disk) |
| `server/stream/` | server-sent events |
| `server/webhooks/` | `webhooks.go` delivery; `webhook_cases.json` shared fixture |

### Python file map

`app/` (stdlib `unittest` in `app/tests/`):

| Path | Role |
|---|---|
| `app/__main__.py` | entry point (`python -m app`): serve, `manage`, `config`, `health`, `version`, `help` |
| `app/main.py` | builds the Starlette app and the uvicorn server; wiring and shutdown |
| `app/manage.py` | the `manage` command set (argparse) |
| `app/requirements.txt` | pinned dependencies |
| `app/apidocs/` | `route.py` the `@route` decorator and the declared routes, `reflect.py` schemas from annotations, `bulk.py`, `check.py`, `generate.py` the OpenAPI and MCP documents, `markdown.py` the `api.md`/`mcp.md` renderer, `__main__.py` for `python -m app.apidocs` |
| `app/core/assets.py` | where `config/` files come from |
| `app/core/backup.py`, `rotate.py`, `server_lock.py` | backup and restore; key rotation; the server's file lock |
| `app/core/bootstrap.py` | first-run owner; credential printers |
| `app/core/brand.py`, `brand_glyphs.py` | the app's brand and generated icon |
| `app/core/config.py`, `config_schema.py`, `config_secret.py`, `config_live.py`, `config_command.py`, `yaml_edit.py` | config tree and loader, key table, key file, live reload, the `config` command, comment-preserving edits |
| `app/core/layout.py`, `layout_container.py` | paths on a host; the pinned container layout (copied to `layout_pinned.py` by the Dockerfile) |
| `app/core/db.py` | the store (SQLite, WAL), `BUCKETS`, `MIGRATIONS` |
| `app/core/encryption.py` | primitives |
| `app/core/error_codes.py`, `error_page.py` | the error code table; HTML error pages |
| `app/core/graceful.py` | shutdown hooks around uvicorn |
| `app/core/healthcheck.py` | the `health` command |
| `app/core/housekeeping.py`, `jobs.py`, `maintenance.py` | stock jobs and their registration; the job registry; maintenance mode |
| `app/core/language.py` | loads `language.yaml` |
| `app/core/live_reload.py`, `sse.py` | live-reload signal; server-sent events |
| `app/core/logs.py` | the activity log |
| `app/core/metrics.py` | counters |
| `app/core/middleware.py`, `request_id.py`, `request_log.py` | the chain and its parts |
| `app/core/security.py` | authentication, CSRF, role guard, rate limits |
| `app/core/skill_origin.py` | reads `.skill-origin.yaml` |
| `app/core/static_files.py` | the static file server |
| `app/core/webhooks.py` | delivery |
| `app/mcp/` | `protocol.py` the JSON-RPC server, `registry.py` tools, `manifest.py` |
| `app/models/` | one file per record: `users`, `login_tokens`, `sessions`, `api_keys`, `invite_links`, `pins`, `passwords`, `two_factor`, `sign_in`, `credentials`, `attempts`, `ip_names`, `files`, `jobs`, `webhooks`, `themes`, `shortcuts`, `portal`, `sealed`, `user_data` (the user-data registry, AUTH-57), `transfer` and `transfer_files` (AUTH-79), `view_links` (AUTH-62), `mirrors` and `mirror_files` (AUTH-69) |
| `app/routes/` | one module per area, listed in `MODULES` in `__init__.py`: `auth`, `account`, `admin`, `sessions`, `team`, `join`, `invite_links`, `passwords`, `two_factor`, `api_keys`, `portal`, `files`, `webhooks`, `jobs`, `logs`, `metrics`, `settings`, `shortcuts`, `themes`, `brand`, `meta`, `openapi`, `api_docs_md`, `mcp_manifest`, `mcp_tools`, `mcp_tools_accounts`; `helpers.py` shared request helpers |
| `app/tests/` | STRUCT-14; `support.py` and `route_support.py` helpers; `webhook_cases.json`, `yaml_edit_cases.json`; one `test_<area>.py` per area |

### Rust file map

Unit tests sit in the file they test, or beside it in `<module>/tests.rs`.

| Path | Role |
|---|---|
| `src/main.rs` | entry point: dispatches the commands, else starts the server |
| `src/app.rs`, `src/server.rs` | what a request may need, made once at the start; starting, and stopping in order |
| `src/app_info.rs` | the project's name and slug, the only source file with placeholders |
| `src/features.rs` | the feature switches (OVR-10) |
| `macros/` | the proc-macro crate: `#[route(...)]` declares a route on its handler, `#[schema]` describes a type |
| `src/apidoc/` | JSON Schema of the types, request checking, the `api.json`, `mcp.json` and markdown writers |
| `src/assets.rs`, `brand.rs`, `pages.rs`, `error_page.rs`, `language.rs` | the static file server (embedded or on disk); the generated icon; the page shell; the HTML error pages; `language.yaml` |
| `src/backup/`, `src/rotate.rs` | container backups, instance exports and restores; key rotation |
| `src/config/` | `mod.rs` the loader, `schema.rs` the key table from `defaults.yaml`, `edit.rs` comment-preserving edits, `live.rs` live reload, `secret.rs`, `layout.rs` host and container paths (Cargo feature `container`), `command.rs` the `config` command |
| `src/control/`, `src/manage/` | the control socket and its client; the `manage` command set |
| `src/db/` | the store (redb), the bucket names, sealing, migrations, work on whole files |
| `src/encryption.rs`, `disk.rs`, `time.rs`, `healthcheck.rs`, `metrics.rs`, `maintenance.rs`, `banner.rs` | primitives; free space; stored times; the `health` command; counters; maintenance mode; credential printers |
| `src/http/` | `pipeline.rs` the one order every request goes through (HTTP-5), `route.rs` the declared routes, `ctx.rs` the request a handler sees, `limits.rs`, `headers.rs`, `response.rs` |
| `src/instances/`, `src/instance_logs.rs` | the instance registry and what the owner does to instances; one activity log per scope |
| `src/jobs/` | the registry, the stock jobs, running one per scope |
| `src/live/` | event streams, the change topics, frontend live reload |
| `src/logs/` | the activity log |
| `src/mcp.rs` | the JSON-RPC server over the declared routes |
| `src/models/` | one file per record |
| `src/routes/` | one file per area; a route registers itself where it is declared |
| `src/security/` | who is asking, and the guards |
| `src/contract_tests.rs` | the reference files match the routes (`TestAPIDocsAreCurrent`) |

Where a new feature goes in Rust is in `rust-webserver/references/architecture.md`.
Four things differ from the table in STRUCT-17: a route is a plain function with
`#[route(...)]` and needs no list or generated table, a handler may block, a
failed run of `cargo test` names a stale reference file, and there is one
binary, so the CLI and the server share it.

## Implementation notes

| | Go | Python |
|---|---|---|
| Packaging unit | package per directory under `server/` | module under `app/core`, `app/models`, `app/routes`, `app/mcp`, `app/apidocs` |
| Cut-out stubs | a feature cut from a package leaves a small stub where callers need one (`server/logs/off.go`) | feature-marked blocks removed in place |
| Route table | generated: `server/routes/routes_generated.go` | built at start from the declared routes (`build_routes`); no generated Python file |
| Contract files | `scripts/api_docs.sh` runs `go generate` then the update test | `scripts/api_docs.sh` runs `python -m app.apidocs` |
| Frontend delivery | embedded in the binary; disk copy overrides | served from `static/` |
| Placeholders | `{{PROJECT_NAME}}`, `{{PROJECT_SLUG}}`, `{{MODULE_PATH}}` | `{{PROJECT_NAME}}`, `{{PROJECT_SLUG}}` |
| `scaffold.py` | takes a `module_path` argument | refuses names with `"`, a backslash or a newline |
| Demo constants | name "Go Webserver Demo", port 18471 | name "Python Webserver Demo", port 18492 |
| Test runner | `go test ./...`, tests beside the code | `python -m unittest discover app/tests` |
| Fixture locations | `server/webhooks/webhook_cases.json`, `server/config/testdata/yaml_edit_cases.json`, `server/encryption/testdata/crypto_cases.json` | `app/tests/webhook_cases.json`, `app/tests/yaml_edit_cases.json`, `app/tests/crypto_cases.json` |
| Blocking work | handlers may block | blocking model calls go through `await run(fn)` |
| Control socket package | `server/control/` | none |
| Container layout | build tag `container`, `server/config/layout_container.go` | `layout_container.py` copied to `layout_pinned.py` in the image |
| Image extras | none | `app/build_info.py` written, `compileall` run |
| `.dockerignore` | config, key, data, git | the same, plus `*.db-wal`, `*.db-shm`, `layout_pinned.py`, `build_info.py`, `__pycache__`, `.venv` |

## Why

- **Why the server holds so little app logic (STRUCT-1).** The goal is that the
  server does auth, storage and file serving, not rendering pages or owning UI
  state. The static server serves whatever is in `static/`, unmodified except for
  gzip, and the routes expose the minimum JSON API to make the auth model usable
  from a browser. How the admin panel looks lives in `static/js/`. When adding
  features, put new server logic in new files under the routes folder (one
  concern per file) and keep rendering in `static/`. The layout exists to prevent
  a monolith; adding to the wrong file is how you get one anyway.
- Where assets come from (disk or embedded), and the one door for every rule
  (web, MCP, CLI): `11-ops.md`, Why.
- **New routes default to any signed-in user (STRUCT-16).** Only two things are
  admin-gated: managing accounts and minting login links. One thing is
  owner-only: reading the activity log, which an instance's admins also read for
  their own instance. When adding features (projects, documents, comments,
  whatever the app is for), default to "any signed-in user" and add an admin check
  only if the request specifically calls for it. Most small internal tools built
  on this are for one team where everyone is a peer once they are let in at all.
  Admin here means "can decide who gets in", not "can use more of the app".
- **Referring to other users (HTTP-29).** If a feature needs to reference other
  users, use `GET /api/team`. It is available to any signed-in user and returns
  only id and display name, deliberately omitting the role and disabled status
  that the admin endpoint exposes.
- **API keys inherit this for free.** That is the point of giving them the same
  roles rather than their own scopes: a feature added under "any signed-in user"
  is reachable by any key, and one gated on admin is reachable only by an
  admin-scoped key held by an admin. There is nothing extra to declare per
  feature.
- **The API reference is the same bytes in both templates (STRUCT-6, STRUCT-17).**
  The Go and Python templates write `api.json`, `api.md` and `mcp.json` byte for
  byte the same, which is why the files are generated from the code and
  committed, never edited by hand.
- Markers instead of templates for optional features, so the template stays
  runnable and testable on its own: SKILL.md "Step 1b" and "Step 3".
- Where a new feature goes: SKILL.md "Step 3" (every skill).
