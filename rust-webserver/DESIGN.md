# rust-webserver: design notes

Why the template is built the way it is, and what the spec left open while it
was written. How it works today is in `references/architecture.md`.

## The rule

The Rust template is built from `webserver-spec`, the same source the Go and
Python templates implement. It is not a port of either.

- Source of truth: `webserver-spec/SPEC.md`, `spec/01` to `spec/14`, `guides/`.
- Normative contract files: `go-webserver/assets/template/config/{api.json,mcp.json,defaults.yaml}`
  and `webserver-frontend/template/config/language.yaml`. The frontend in
  `webserver-frontend/template/static/` is shared unchanged.
- A template's source is opened only where the spec leaves a gap (start with
  `webserver-spec/OPEN-QUESTIONS.md`). Log each case under "Gaps" below, tell
  the user, and write the answer into the spec section that owns it (CONF-6).
- Briefs for subagents cite spec rule numbers and contract files, never Go or
  Python files.

## Stack

- axum 0.8 and tokio; edition 2024; a workspace of one binary crate and one
  `macros` proc-macro crate.
- Storage: redb. Single file, exclusive lock, so `manage` talks to a running
  server through a control socket. One table per bucket and a `sequences`
  table. A snapshot copies one read transaction into a new database file.
- serde and serde_json without `preserve_order`, so maps sort; jiff for
  RFC 3339 times; inventory for route registration; include_dir for the
  embedded frontend; saphyr-parser for YAML.
- Crypto: chacha20poly1305 (XChaCha), blake2, sha1, sha2, hmac, bcrypt (cost
  12), getrandom, subtle.

## Structure

The file map is "Rust file map" in `webserver-spec/spec/12-structure.md`.

- Sync handlers run in `spawn_blocking`, because the database and bcrypt block.
  The async outer layer reads the body under its limit. One pipeline function
  applies HTTP-5's order. SSE, downloads and live reload answer with streams.
- `Ctx` holds the request: method, path, query, headers, client address, host,
  request id, body or body stream, params, outgoing headers, and typed locals
  (actor, store). `App` is the shared state. Handlers are free functions.
- Errors: `anyhow::Error`, with a typed `Refusal {status, message, code, field,
  extra, cause}` and per-module error enums tested by downcast. Refusals below
  500 are answered as they are; anything else is 500 `internal error` plus the
  request id.
- `Store`: get, put, delete, for_each, update, delete_where, next_sequence,
  `write(|tx|)`, `read(|tx|)`, on-commit callbacks. Sealing binds
  `bucket\0key`.
- In Rust code, the placeholders `{{PROJECT_NAME}}` and `{{PROJECT_SLUG}}`
  appear only in `src/app_info.rs` and `src/config/`. Feature markers follow STRUCT-8
  (`// >>> feature:x`, `// <<< feature:x`, trailing `// feature:x`,
  `// whole-file feature:x`; `#` in toml, yaml and sh).

## Routes

A route is a plain function under an attribute:

```rust
#[route("POST /api/account/rename", summary = "Rename your account",
        access = SIGNED, mcp = "rename_account", errors = [409])]
fn rename(c: &Ctx, input: RenameIn) -> Result<RenameOut>
```

- Other arguments: `tag`, `role` (ADMIN, INSTANCE_ADMIN, OWNER), `feature`,
  `status`, `guards`, `bulk`, `bulk_path`, `no_csrf`, `raw_body`,
  `body_type`, `stream_body`, `reply_type`, `reply_description`, `no_switch`, `mcp_http`,
  `mcp_note`, `mcp_title`, `mcp_description`, `read_only`, `destructive`,
  `admin_only`, `call`.
- It expands to `inventory::submit!`. The stored runner is shared by HTTP, bulk
  and MCP, so MCP-8 holds without replaying HTTP. No input argument means no
  input. A `Response` return type marks a raw or streamed route.
- `#[schema(name = "...")]` on a struct or enum derives serde and `ApiType`.
  `///` comments become descriptions. `#[field(...)]` carries limits, enum,
  pattern, format, default, example, nullable, omit, path, query, error, feature
  and name; `#[flatten]` is supported. Fields are required unless `omit` or a
  default is set; `Option<T>` is nullable.
- Named types are `$ref`s in `components/schemas`; `required` is sorted. A
  nullable scalar is `[type, "null"]`, otherwise `oneOf`.
- Check order (HTTP-2): feature, who, CSRF, body decode, handler, error mapping.
- Documented statuses are derived: feature switch 404; login 401; admin 401 and
  403; owner and instance admin 404; session-only and key-only 401 and 403;
  same-origin 403; a CSRF-checked write 400 and 403; any input 400; always 429
  and 503; plus declared errors.
- Bulk: at most 100 items, `items` and `shared`, reply `{done, failed,
  results}`; summary `<summary>, for many at once`; tool `<name>_bulk`.

`api.json`, `api.md`, `mcp.json` and `mcp.md` are generated and must equal the
contract copies. `api.json` has 37 component schemas and uses the extensions
`x-feature`, `x-required-role`, `x-bulk-of` and `x-mcp-http`.

## Gaps

Places where the spec was not enough and a template was consulted. Each answer
goes into the spec section that owns it (CONF-6).

- Exact words of refusals (OPEN-QUESTIONS 1 and 2): spec 03, 04 and 05 give
  statuses and codes but not every sentence.
- Layout of `api.md` and `mcp.md`: HTTP-26 does not describe it. The generated
  `api.md` equals the canonical one byte for byte.
- The MCP `instructions` text (MCP-18), the JSON-RPC error messages, and which
  tools add a full address to the route's reply (MCP-12).
- A tool call's malformed arguments are a JSON-RPC error
  (`invalid arguments: ...`); a value out of bounds is a tool error.
- `sessions`, `shortcuts` and `appearance` have no switch, so their routes
  document no 404 for being off.
- Activity-log message texts, for every route that writes one.
- Portal connect refuses without the owner's two-factor (403
  `two_factor_needed`); its sentence is not in the spec.
- "no such key" is what the key routes say; go-webserver says "no such api
  key". The spec gives neither.
- `config` replies: the `url_source` strings (CFG-52) and the shape of a
  settings change (`key`, `old`, `new`, `apply`).
- Limits on themes (40, names of 60 characters, 1000 built-ins) and shortcuts
  (40) are only in the contract file.
- Acting on oneself is a 400, and acting on a service account a 403
  `service_account`.
- Wording and small limits behind FILE-19, 22, 26, HOOK-13, AUTH-26, 27,
  31 to 44, 55, 56, DATA-16 and KEY-9 to 18.
- JOB-4 does not say which database queues `job.failed`. Webhooks exist only
  inside instances (INST-9), so go-webserver, which queues it in control,
  tells nobody. Here a job that fails in an instance also queues it there.
- JOB-2: a job whose interval is one tick needs a second of slack, or it runs
  on every other tick.
- INST-8 leaves `/api/changes` and `/metrics` out of what control reaches, so
  the Jobs screen there cannot hear changes, and a control key cannot read
  metrics. Followed as written; worth deciding in the spec.
- INST-42 gives no order of refusals for a move. Here: unknown instance 404,
  same instance 400, status 503/410/409, unknown account 404, seat or service
  account 409, full target 409, storage 413. An `instance_admin` arrives as
  `admin`.
- Live-change topics for instances: none are published, the spec names none.
- INST-38 does not say what a start does after a crash during a restore. Here
  `app.db` moves out first and in last, so a start that finds an instance
  `offline` without one puts the old files back; the row returns to `active`,
  or to `archived` when it was that.
- CRYPTO-30 says a second run finishes the rotation. That needs
  `manage rotate-key` with a key file to resume a pending rotation instead of
  finishing or refusing it first, also when `secret.key` is already the new key.
- INST-34: the purge looks at the status again in its own transaction, so an
  instance brought back meanwhile keeps its files.
- The replies of `/api/ready` when not ready.
- AUTH-43 and AUTH-49 did not say that clearing a password, and turning
  two-factor on, end the account's other sessions. Go and Python both do it.
- `manage`: the output format of each command, that it writes no activity-log
  entry and sends no webhook, how the instance travels over the control socket
  (`X-Instance`), `POST /v1/instances/restore`, which instance is meant when
  none or several exist, and that `-flag` and `--flag=value` are accepted.
- The import's audit entry has no `from_display_name`; the export's is written
  before the file is streamed.

Left out on purpose: a backup of `format` 1 (from before instances) is refused,
because no Rust app was ever without instances.

Contract bug:

- MCP-11 says a GET tool is read-only. The canonical `mcp.json` says
  `readOnlyHint: false` for `admin_list_mirrors` and `admin_list_view_links`,
  because the Go tools lack `ReadOnly`. This template follows the rule, so
  `mcp.json` and `mcp.md` differ from the canonical files in those two places
  only, until go-webserver and python-webserver are corrected.
