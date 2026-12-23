# Deviations and adaptations

Where this Rust template departs from `../../webserver-spec/spec/`, from the
Go and Python templates, or reaches the spec's result in a way only Rust needs.
Everything else the template does is exactly what the spec says, so this file
is short and grows over time. The decisions behind the template, and the places
where the spec was too thin and had to be filled in, are in `../DESIGN.md`.

**When to add an entry:** when the spec asks for something Rust, axum or redb
cannot do cleanly, or the template deliberately does not do something the spec
describes, add an entry here in the same change. If the result differs, also
mark the spec's Implementation-notes row "by design" and name this file there.

Each entry:

- **Rule:** the spec rule IDs, or the chapter and section, it touches
- **Kind:** *Deviation* (the result differs from the spec or from a sibling) or
  *Adaptation* (same result, reached another way because of the stack)
- **What we do:** the difference or workaround, and why
- **Where:** the file, so the entry can be checked

## Legacy paths that were never built

No Rust app has ever been without instances, so the template carries nothing
that exists only to bring an older app forward. These are left out on purpose.

### Backups from before instances

- **Rule:** INST-36 (`14-instances.md`), BAK-4
- **Kind:** Deviation, by design
- **What we do:** a backup whose manifest says `format` 1 is refused with
  "this backup is from before instances (format 1); this build has no instance
  to move it into". A format newer than this build reads (`FORMAT` is 2) is
  refused with 409 `format_unsupported`. Go and Python move a format 1 backup
  into an instance.
- **Where:** `src/backup/container.rs`, `check_manifest`.

### Moving a pre-instance app

- **Rule:** INST-40 and the legacy-credentials window (`14-instances.md`)
- **Kind:** Deviation, by design
- **What we do:** there is no first-start move of a pre-instance database into
  an instance, and no `manage migrate-instances`. Nothing sets
  `legacy_credentials`, so `GET /api/owner/instances` always reports it off and
  `legacy_instance` and `legacy_used_30d` empty. The fields and
  `POST /api/owner/instances/legacy-credentials/end` exist so the owner's
  Instances screen and the portal contract are the same as in the other
  templates; the route clears a flag that is never on.
- **Where:** `src/instances/operations.rs` (`legacy`, `end_legacy_credentials`),
  `src/routes/instances.rs`.

### An old `server.secret_key`

- **Rule:** CFG-46 (`09-config.md`) and the `config migrate` row of the
  commands table in `11-ops.md`
- **Kind:** Deviation, by design
- **What we do:** `config migrate` does not move `server.secret_key` into
  `secret.key`, because no Rust `config.yaml` has ever held one. It refuses a
  file that does, and says to put the key in `secret.key` and delete the line.
  With nothing to refuse it does nothing, so scripts can still call it.
- **Where:** `src/config/command.rs`, `migrate`.

## `readOnlyHint` on two MCP tools

- **Rule:** MCP-11 (`04-api-keys-mcp.md`)
- **Kind:** Deviation from the canonical contract files, by the rule
- **What we do:** MCP-11 says a `GET` tool is read-only. `config/mcp.json` in
  `go-webserver` says `readOnlyHint: false` for `admin_list_mirrors` and
  `admin_list_view_links`, because those Go tools lack the flag. The Rust
  template follows the rule, so its `config/mcp.json` and `config/mcp.md`
  differ from the Go copies in those two places and nowhere else. The
  difference goes away when the other templates are corrected.
- **Where:** the generated `config/mcp.json` and `config/mcp.md`;
  `src/contract_tests.rs` compares them with the routes.

## `job.failed` in an instance

- **Rule:** JOB-4, INST-9
- **Kind:** Deviation from go-webserver; the spec text agrees with Rust
- **What we do:** webhooks exist only inside instances, so a job that fails in
  one instance queues `job.failed` (`{"job": name}`) in that instance's own
  database, where its endpoints will hear it. A failed run is also queued in
  control, as before. The job named `webhooks` never queues one, so a broken
  delivery cannot feed itself. go-webserver queues `job.failed` in control only,
  so no endpoint hears of a failure inside an instance.
- **Where:** `src/jobs/scopes.rs` (`fail`), `src/jobs/builtin.rs`
  (`queue_job_failed`).

## The control socket in a stack other than Go

- **Rule:** CLI-15 to CLI-21, CLI-22
- **Kind:** Adaptation (the same as Go)
- **What we do:** redb gives its file to one process, as bolt does, so the
  server owns the database and `manage` asks it over a unix socket
  (`<app_dir>/control.sock`, or `/tmp/control/control.sock` in the container).
  `server.control_socket: false` turns it off, and `manage` then needs the
  server stopped. The spec heads this section "Go only"; it applies to Rust
  too. On a platform without unix sockets (Windows) there is no socket.
- **Where:** `src/control/`, `src/config/layout.rs`.

## Initials in A-Z0-9 only

- **Rule:** UI-57, UI-58 (`10-frontend.md`)
- **Kind:** Deviation, by design (the same as Python)
- **What we do:** the icon is drawn from built-in outlines of `A-Z0-9` (Go
  Bold), so it needs no font and no imaging library. A derived initial outside
  `A-Z` loses its accent, and a word that starts with a letter with no such form
  is skipped. `app.initials` takes one to three of `A-Z`, `a-z` and `0-9`, and
  is refused otherwise. Go ships a font and takes any script.
- **Where:** `src/brand.rs`, called by `src/config/validate.rs`.

## No route-level HTTP tests

- **Rule:** `13-conformance.md`, the paragraph on the Rust suite
- **Kind:** Deviation (a gap the spec names)
- **What we do:** the Rust tests are grouped by module (`cargo test`), and the
  template has no tests that call a route over HTTP. A route's rules are held
  by its model's tests, and its declaration by `src/contract_tests.rs`.
  `scripts/contract_check.sh <base_url>` checks a running app with GET
  requests only.
- **Where:** `src/**/tests.rs`, `src/contract_tests.rs`.
