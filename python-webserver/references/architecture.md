# Architecture reference

Read this when you need to explain *why* the template is built this way, or
when you are changing the template itself rather than building features on it.

What the server does, and why, is specified once in `../../webserver-spec/`
(`SPEC.md` is the index). This file keeps what is specific to the Python
template: file and function names, commands, library choices and idioms, and
how to build on or change it. Rule IDs (AUTH-12, HTTP-8 ...) are in the chapter
each section names, under `../../webserver-spec/spec/`.

## Contents

- [Auth model: links first](#auth-model-links-first)
- [Passwords: an option the owner switches on](#passwords-an-option-the-owner-switches-on)
- [Two-factor sign-in](#two-factor-sign-in)
- [The owner, and deleting accounts](#the-owner-and-deleting-accounts)
- [Instances: closed worlds in one server](#instances-closed-worlds-in-one-server)
- [Invite links: one link for a group](#invite-links-one-link-for-a-group)
- [API keys: the same roles, for callers that are not browsers](#api-keys-the-same-roles-for-callers-that-are-not-browsers)
- [Soft delete and restore](#soft-delete-and-restore)
- [MCP: the API keys, for agents](#mcp-the-api-keys-for-agents)
- [The activity log](#the-activity-log)
- [Background jobs](#background-jobs)
- [Sessions: seeing and ending your own](#sessions-seeing-and-ending-your-own)
- [Monitoring: request IDs, readiness, metrics](#monitoring-request-ids-readiness-metrics)
- [Live updates](#live-updates)
- [Paging lists](#paging-lists)
- [Error pages](#error-pages)
- [Maintenance mode](#maintenance-mode)
- [The API reference](#the-api-reference)
- [Webhooks](#webhooks)
- [Stopping cleanly](#stopping-cleanly)
- [File uploads](#file-uploads)
- [Why credentials are shaped `<id>.<secret>`](#why-credentials-are-shaped-idsecret)
- [Which crypto is used where, and why](#which-crypto-is-used-where-and-why)
- [Encrypted records in SQLite](#encrypted-records-in-sqlite)
- [At-rest encryption and the secret key tradeoff](#at-rest-encryption-and-the-secret-key-tradeoff)
- [Why there is no control socket](#why-there-is-no-control-socket)
- [The threadpool rule](#the-threadpool-rule)
- [Default permission level for new features](#default-permission-level-for-new-features)
- [Why auth is attached where routes are registered](#why-auth-is-attached-where-routes-are-registered)
- [CSRF](#csrf)
- [Why the server holds so little app logic](#why-the-server-holds-so-little-app-logic)
- [Static asset caching policy](#static-asset-caching-policy)
- [Where state lives](#where-state-lives)
- [Changing a stored record: migrations](#changing-a-stored-record-migrations)
- [Live configuration](#live-configuration)
- [Where assets come from: configured or bundled](#where-assets-come-from-configured-or-bundled)
- [One entry point](#one-entry-point)
- [Known limits](#known-limits)

## Auth model: links first

Links are the way in. A password is optional, off by default, and only ever set
by someone who already signed in with a link (see
[Passwords](#passwords-an-option-the-owner-switches-on)). The rules are in
`../../webserver-spec/spec/03-auth.md`: credentials AUTH-1 to AUTH-5, sessions
AUTH-6 to AUTH-13, login links AUTH-14 to AUTH-20, the account lifecycle
(reissue, cancel, disable, revoke access, delete: the table in AUTH-21) AUTH-21
to AUTH-24, the owner AUTH-25 to AUTH-30. Invite links are AUTH-31 to AUTH-39
([below](#invite-links-one-link-for-a-group)); API keys are
`04-api-keys-mcp.md` ([below](#api-keys-the-same-roles-for-callers-that-are-not-browsers)).

Where the code is:

- Login links: `app/models/login_tokens.py`. Sessions: `app/models/sessions.py`.
- Reissue from a shell: `python -m app manage reissue-login` (CLI-9).
- Disable, revoke access and delete each run as one transaction with the
  account change, in `app/models/credentials.py` (AUTH-21).
- A signed-in person's own link: `POST /api/account/login-link` (AUTH-19).
  Only a browser session may call it and there is no MCP tool for it; see
  [keys and the ways in they hand out](#keys-and-the-ways-in-they-hand-out).
- First-run bootstrap: AUTH-20.

## Reusable login links

Rules: AUTH-14 to AUTH-19 and the wire formats in `03-auth.md`; how old records
read (`used_at` set counts as one use, a null `expires_at` means never) is
DATA-10 and DATA-12 in `02-data-model.md`, and the purge is DATA-20.

Every door takes the same two choices, and `login_tokens.resolve_link` fills the
defaults and checks the limits for all of them, the CLI included.

## Passwords: an option the owner switches on

Rules: AUTH-37, AUTH-40 to AUTH-45 in `03-auth.md`. The code is
`app/models/passwords.py`, `app/routes/passwords.py` and, in the browser,
`static/js/password.js`. `revoke-access` removes the password with everything
else (AUTH-21).

## Two-factor sign-in

Rules: AUTH-12, AUTH-47 to AUTH-53 in `03-auth.md`; the TOTP and recovery-code
details are CRYPTO-31 to CRYPTO-33 in `07-crypto.md`. TOTP is written with the
standard library's HMAC, so it adds no dependency. The QR code is drawn by the
vendored `qrcode.js` (UI-27). All the ways in end in one function,
`start_sign_in_tx` (`app/models/sign_in.py`), inside the transaction that spent
the first factor. A shell reset is `python -m app manage reset-2fa --user-id N`
(AUTH-30).

## The owner, and deleting accounts

Rules: AUTH-25 to AUTH-30 in `03-auth.md`. With instances, "the owner" inside one
is its owner seat (INST-21 in `14-instances.md`).

- **One rule for acting on someone else's account** is `users.may_act_on_tx`,
  checked inside each change's own transaction. An app route that changes
  another account should call the same helper.
- **A marker, not a role.** The owner is one id in the `meta` bucket
  (`owner_user_id`). `narrow_role` compares roles, and `/api/me` reports
  `is_owner`.
- **Older databases** get an owner on the next boot or the next `manage`
  command; see `users.ensure_owner`.
- **Records your app adds are not touched.** `credentials.delete_user` removes
  sessions, login links, API keys and the user record. When a feature stores a
  `user_id` (an assignee, an author), decide in `delete_user` whether those
  records go with the account (delete them in the same transaction) or outlive
  it (render a missing user as `#<id>`; AUTH-24).

The rules live in `app/models/credentials.py` (`delete_user`,
`set_user_disabled`, `revoke_all_credentials`), checked inside each one's own
transaction, so ownership cannot move between a check and the change it guards.

## Instances: closed worlds in one server

The rules are numbered INST-1 to INST-41 in
`../../webserver-spec/spec/14-instances.md`, which also has the layout on disk,
the credential shapes, the control scope, the owner seat, the ladder, the
registry, backups, exports, restore and the move of a pre-instance app. This
section is a map of the Python code and the idioms that are particular to it.

### Layout on disk

INST-1 to INST-5. `instances.new_iid` and `instances.valid_iid` make and check
an `iid`.

### One scope per request

INST-6 to INST-16 (credentials `<scope>.<id>.<secret>`, resolution, legacy
two-part credentials).

- **Handlers get the store from the request, never from a global.**
  `get_store(request)` (`app/routes/helpers.py`). There is no server-wide store a
  handler can reach (`app.state.store` is gone: `app.state.instances` is the
  manager). `LoadActor` binds the store from the credential; a public route that
  takes a credential in its body (sign-in, join) binds it first with
  `security.bind`, before it reads anything. `security.bound_store(request)` is
  the same without the failure, for code that works either way. Work that is not
  a request (jobs, webhook delivery) borrows with `Manager.acquire(iid)` (or the
  `borrow` context manager).

### The control scope

INST-8. The allowlist is `security.control_allowed(method, path)`: a route an
app adds is unreachable from control until someone lists it there.

### Keys

INST-11. The root key is `instances.root(secret_key, iid)`.

### The owner seat and the control owner

INST-20 to INST-24. The seat is made by `users.ensure_seat` and an old owner
moves to control by `users.move_owner_to_control`. `RequireOwner` means the seat
inside an instance, and `RequireControl` guards the owner routes
(`/api/owner/instances...`, `/api/owner/storage`).

### Control keys

INST-33. `RequireOwnerOrControlKey` guards the four routes a control key may
call, and `security.is_control_key(request)` tells a handler which it is. A
control portal account signs in as the owner through
`login_tokens.control_portal_signs_in_tx`.

### Roles inside an instance

INST-25 to INST-30. The role cap on a key is `lower_role`, the ladder is
`users.may_act_on` (checked in the change's own transaction), and the guard that
admits an `instance_admin` is `RequireInstanceAdmin`. Letting an own key mint keys
for others is `may_mint_keys`.

### Limits and sign-in overrides

INST-31, INST-32. The code is `app/routes/instance_limits.py`.

### Signing in to an instance

INST-17 to INST-19.

### The registry and the pool

INST-31, INST-34, INST-35. `instances.Manager` (`app/core/instances.py`) is
control.db, the registry and a pool of instance databases. It is synchronous:
call it from a thread, never directly from an async handler. Instance databases
are opened lazily on first use and borrowed with `acquire` for the length of a
request or a job step. `instances.max_open` (default 64, `[restart]`) caps how
many are held open. See [Backups, exports and restore](#backups-exports-and-restore)
for how the pool and `manage` share an instance. The `instances` job
deletes the files of instances archived past `instances.purge_after_days`.

### Background work, webhooks and logs

INST-9, INST-10, INST-28, INST-29.
`housekeeping.per_scope(manager, job)` runs a job for control.db and then each
active instance; `manager.each` runs one for the instances alone;
`manager.each_scope` gives the scope with it. `purge` and `files` use it; the
`webhooks` job does the same for deliveries. The code for per-scope logs is
`app/core/logs.py` (`ScopeFinder`, `instance_scopes`).

### Backups, exports and restore

INST-36 to INST-39. There is no control socket here (see [Why there is no
control socket](#why-there-is-no-control-socket)), so `manage` works on the
files itself; the Python adaptation of INST-38 is in `14-instances.md`
(Implementation notes). The code is `app/core/instance_export.py` and
`app/core/restore_instance.py`.

### Moving a pre-instance app

INST-40. The code is `app/core/instances_migrate.py`.

### Where the code is

| Concern | File |
|---|---|
| Registry, pool, keys, create/archive/restore | `app/core/instances.py` |
| The bound store, scope resolution, the control allowlist, the guards | `app/core/security.py`, `app/routes/helpers.py` |
| The seat, the ladder, `instance_admin` | `app/models/users.py` |
| The owner's routes | `app/routes/owner_instances.py` |
| Limits and overrides | `app/routes/instance_limits.py` |
| Per-scope jobs | `app/core/housekeeping.py` |
| Per-scope logs | `app/core/logs.py` |
| Backups, export, restore of one instance | `app/core/backup.py`, `instance_export.py`, `restore_instance.py` |
| Moving a pre-instance app | `app/core/instances_migrate.py` |
| The screen | `static/js/instances.js` (see `frontend.md`) |

The `/api/me` additions are in `14-instances.md` (Wire formats). The owner's
settings are in [`configuration.md`](configuration.md#instances-settings).

## Invite links: one link for a group

Rules: AUTH-31 to AUTH-39 in `03-auth.md` (the join page, `info`/`match`/
`create`/`claim`, name closeness, PINs, who may be claimed, editing a link).
The code is `app/models/invite_links.py` (the record and the transactions),
`app/models/pins.py` (PINs and name matching), `app/routes/join.py` (the public
join page's calls), `app/routes/invite_links.py` (the admin panel's), and
`static/js/join.js`, `pin.js`, `invites.js`. An admin makes a link with
`POST /api/admin/invite-links` or `python -m app manage create-invite`.

## API keys: the same roles, for callers that are not browsers

Rules: `../../webserver-spec/spec/04-api-keys-mcp.md` (KEY-1 to KEY-37). A key is
sent as `Authorization: Bearer <id>.<secret>` (KEY-2).

`app/core/security.py` resolves both doors into one `Actor`, so a route handler
never knows which was used. It reads `actor.role` and gets an answer that is
already correct.

### A key can never outrank its owner

KEY-6 and KEY-7. The role on a key is bounded twice: `api_keys.issue_api_key`
loads the owner and refuses to create an admin-scoped key for a non-admin account
(every path goes through it -- the HTTP API and the CLI -- so neither can forget
the rule), and `api_keys.narrow_role` recomputes the effective role as the lower
of the account's and the key's on every request. `/api/me` reports `role` and
`account_role` (HTTP-27).

### Why a key request skips the CSRF check

KEY-25 and HTTP-8.

The cookie is resolved before the header. Either order is safe, but this one
keeps the rule unambiguous: a request that arrives with ambient browser
credentials is always held to the token check, and cannot opt out of it by also
carrying a key.

### Keys and the ways in they hand out

KEY-18, KEY-22 to KEY-24. `RequireSession` guards what a key must not reach even
with a correctly scoped admin key. The sign-in right is `APIKey.may_sign_in`.
Every login link and invite link records the key that made it (`minted_by_key`,
from `actor.key_id`), and revoking or deleting the key runs
`login_tokens.void_links_minted_by_key` in the same transaction.

### The rest of the model

- The caps are `API_KEY_MAX_PER_USER` (25) and `API_KEY_MAX_ROWS_PER_USER`
  (100), KEY-10; the count and the insert share one transaction.
- Manage keys from a shell with `manage list-keys`, `create-key`, `revoke-key` and
  `delete-key` (CLI-9).

### A key made for someone else

KEY-13 and KEY-20 (the mint route), KEY-15 (`created_by`). Over a shell,
`manage create-key` can make a key for the owner, which no HTTP route can.

### The portal's own account, and what a key may know about itself

KEY-14, KEY-16, KEY-17, KEY-27 to KEY-29, KEY-37. **Connect** on the owner's Account
screen, in control or an instance (or `manage portal-connect`), makes the service
account (`app/models/portal.py`, `app/routes/portal.py`). Create-user refuses
`kind: "service"`, so one cannot be made by hand. The wire format is SKILL.md's
"Portal contract", and `app/tests/test_portal_conformance.py` holds the app to it.

### Where the code is

| Concern | File |
|---|---|
| The record, the ceiling, expiry, the per-user cap | `app/models/api_keys.py` |
| Header parsing, the `Actor`, `RequireSession`, CSRF exemption | `app/core/security.py` |
| Endpoints for minting, listing, revoking, deleting | `app/routes/api_keys.py` |
| Admin CLI (`list-keys`, `create-key`, `revoke-key`, `delete-key`) | `app/manage.py` |
| The screen | `static/js/keys.js` |

## Soft delete and restore

Rules: DATA-14 to DATA-19 in `02-data-model.md` (what the mark does, the
10-minute window, who may restore, revoke has no restore, the CLI deletes outright).
The frontend's undo toast and Ctrl+Z are UI-42 (`references/frontend.md`, "Undo
and redo").

- **Delete only marks the row** (`mark_deleted` in `app/models/__init__.py`).
  `load_api_key` and `load_invite_link` refuse it, `live` is false, and it is gone
  from every listing and from the live-key count. Deleting it again is "no such
  key". The window is `RESTORE_WINDOW`.
- **Restore** is `POST /api/keys/{id}/restore`, `/api/admin/keys/{id}/restore` and
  `/api/admin/invite-links/{id}/restore`.
- **The CLI hard-deletes** (`manage delete-key` calls `purge_api_key`).

A new deletable record follows the same pattern: `deleted_at`/`deleted_by`
on the record, `mark_deleted` / `unmark_deleted` in update_value, a filter
in its listing and loader, a `/restore` route answering through
`restore_refusal`, and `deleted_long_ago` in its purge: a function added to
the list in `purge()` in `app/core/housekeeping.py`, like
`webhooks.purge_webhooks`. Tests:
`app/tests/test_soft_delete.py`.

Server-backed undo of an *edit* uses compare-and-set instead: the request
carries the value it expects to replace (`expect`), checked in the same
transaction, and a mismatch is 409 with the current value (`users.rename_user`;
FILE-20, HOOK-15).

## MCP: the API keys, for agents

Rules: MCP-1 to MCP-18 and the tool list in `04-api-keys-mcp.md`. `POST /mcp`
speaks the Model Context Protocol, so an agent -- Claude Code, or any MCP client
that can send a header -- can use the app with an API key:

```bash
claude mcp add --scope user --transport http myapp https://myapp.example/mcp \
  --header "Authorization: Bearer <key>"
```

The MCP card on Account (`static/js/mcp.js`) writes that command, or the
JSON Claude Desktop and other clients want, with a new key filled in.

- **Keys only.** `RequireAPIKey` is `RequireSession` turned around (MCP-13).
- **Every key route, and nothing more** (MCP-15). Whatever a person can do on a
  screen, a key can do over HTTP and an agent through `/mcp` -- except the
  session-only routes (KEY-24). Everything else a key may call has a tool
  (`mcp="name"` in its route's `@route(...)`), or an `mcp_http` reason in its
  `@route(...)` for staying HTTP only. `app/tests/test_mcp_parity.py` holds the
  two lists together, and calls every route with an admin key to check the docs'
  `security` against the guards.
- **File bytes travel over HTTP** (MCP-12, FILE-30).
- **One set of rules** (MCP-8). A tool that adds to the answer names a `call=`
  (in `app/routes/mcp_tools.py` and `mcp_tools_accounts.py`) that is given the
  route's handler to run.

The transport is written by hand (`app/mcp/`, about 300 lines) rather than with
the `mcp` SDK, which would bring pydantic, httpx and an SSE library -- more
native code to trust, and against the pinned Alpine-wheels rule in
app/requirements.txt -- for four methods.

What it is not: an OAuth authorization server. claude.ai's remote connectors
and other clients that can only sign in through OAuth cannot use it; anything
that can set a header can. That follows from the template's position on
OAuth -- see "When this template does not fit" in SKILL.md.

`server.mcp: false`, or `auth.api_keys: false`, makes `/mcp` answer 404
(`RequireMCP`, the feature's switch; MCP-14).

### Agent keys: when one tool call at a time is not enough

KEY-31 to KEY-35 and MCP-18 in `04-api-keys-mcp.md`. The code is `mint_agent_key`
and `agent_key_allowed_tx` in `app/models/api_keys.py`, `mint_self_agent_key` and
`revoke_self` in the routes, and `instructions` in `app/routes/mcp_tools.py`.

### config/mcp.json, the MCP reference

MCP-17. It is rebuilt by `scripts/api_docs.sh` (see [The API
reference](#the-api-reference)); a test fails while the committed copy is stale.

### Where the MCP code is

| Concern | File |
|---|---|
| JSON-RPC, version negotiation, the transport rules | `app/mcp/protocol.py` |
| `Tool`, `mcp_tool`, `Refusal`, role filtering | `app/mcp/registry.py` |
| The built-in tools | `mcp="name"` in each route's `@route(...)`, made by `build_registry` in `app/routes/mcp_tools.py`, with the calls that add to an answer |
| config/mcp.json | `app/mcp/manifest.py`, `app/apidocs/generate.py`, `scripts/api_docs.sh` |
| The parity tests | `app/tests/test_mcp_parity.py` |
| The guard | `RequireAPIKey` in `app/core/security.py` |

## The activity log

Rules: LOG-1 to LOG-23 in `../../webserver-spec/spec/08-background.md`. The code
is `app/core/logs.py`, `app/core/request_log.py`, `app/routes/logs.py`,
`static/js/track.js` and `static/js/logs.js`.

Who writes each kind of entry (LOG-6):

| kind | written by |
|---|---|
| `request` | `RequestLog` middleware, every request |
| `error` | the same, for a 5xx or an exception: the exception's repr, or the cause a handler gave `server_error` |
| `auth`, `admin` | `audit`/`audit_as` in `app/routes/logs.py` |
| `ui` | `POST /api/logs/events` from `track.js` |
| `system` | the server |

The client IP is `middleware.client_ip`, the same proxy-trust rules as the rate
limiter (HTTP-15). `logs.redact` does the redaction of LOG-8.

**Files, not SQLite.** A log is append-only, grows all day and is read a day at a
time; as encrypted records it would make retention a decrypt of every row
(`delete_where` cannot filter in SQL) and double `app.db` for something never
joined against app data. With `server.encrypt_at_rest` each line is sealed with
`encryption.xchacha_encrypt_bytes`.

**How it is written.** `Logger.log` puts the entry on the queue and returns --
safe on the event loop, no `await run` needed. One daemon thread writes. The
writer, the readers and the pruner share one lock, so a file is never compressed
or deleted mid-write. The lifespan starts the thread and, on shutdown, drains and
closes it. After a flush the writer calls `on_flushed`, at most once a second,
which is what the live tail listens to (see [Live updates](#live-updates)).

**Search** is `logs.Query` (LOG-18), a linear pass over the day's lines,
decrypting each, in a worker thread. `manage logs` reads the same files from a
shell (CLI-11).

## Background jobs

Rules: JOB-1 to JOB-8 in `08-background.md`. `app/core/jobs.py` is the registry,
`app/core/housekeeping.py` the template's own jobs, `app/models/jobs.py` what is
remembered about them, and the owner's Jobs screen (`GET /api/owner/jobs`,
`POST /api/owner/jobs/<name>/run`) shows them and starts one by hand.

```python
def send_digest() -> tuple[ str , str ]:                   # fn() -> (note, error)
    sent = 0

    def visit( instance , store ):
        nonlocal sent
        sent += digest.send( store )

    failures = manager.each( visit )
    return f"sent {sent}" , "; ".join( f"{iid}: {failures[iid]}" for iid in sorted( failures ) )

registry.register( "send-digest" , 86400 , send_digest )
```

There is no server-wide store, so a job that touches app data visits each
instance: `manager.each` runs the function once per active instance with that
instance's store, catches an exception in one and carries on with the rest, and
returns the failures by `iid`. `housekeeping.per_scope(manager, job)` does the same
for a job that every database needs, `control.db` included, which is how `purge`
and `files` run (INST-9).

A tick every 30 seconds calls `run_due(now)` (JOB-2). A job runs in a worker
thread, so it uses the store it is handed directly. A purge step that fails does
not stop the next one; the errors are joined (DATA-20). `running` is memory, not a
stored flag; "interrupted" is JOB-6.

**Stopping** waits up to five seconds for a run under way, then leaves it (JOB-8).
Jobs run through `graceful.run_abandonable` rather than `run`. A backup cut off by
that exit leaves only its temporary file, which `backup.prune` clears later.

The `jobs` bucket goes into backups, so a restored database brings back when each
job last ran. A backup from before the bucket existed has no table for it, and
`db.check_file` and `db.rekey` skip what the file does not have; the next start
creates it.

## Sessions: seeing and ending your own

Rules: AUTH-9, AUTH-13 in `03-auth.md`; the session fields are in `02-data-model.md`.
Use is recorded and the session renewed by `LoadActor._renewing`
(`app/core/security.py`) as the reply starts, not before the route runs, so a
route sees `last_seen_at` as it was. A reply a shared cache may keep renews
nothing and carries no cookie (HTTP-32): a route that sets its own
`Cache-Control` needs nothing extra.
The code is `app/routes/sessions.py` and `static/js/sessions.js`; a key may use
the same routes (`list_my_sessions`, `revoke_my_session`,
`revoke_my_other_sessions`).

Every way of signing in ends in `auth.sign_in_response`, so that is the one place
the IP and User-Agent are captured, 2FA included. `last_seen_at` is touched from
`security._resolve_session`, deliberately not from `load_session`, which is what
re-checks an open stream. `Session.id` exists only in memory: `load_session` sets
it, `to_record` leaves it out.

- **The cookie is sent again when the session extends.** `LoadActor` adds the
  header on the way out, and leaves it off when the route set the cookie itself
  (logging out, switching account), since two headers for one cookie would leave
  the answer to their order.
- `GET /api/account/sessions` builds each row field by field, so `secret_hash`
  and `csrf_token` cannot leak through a record gaining a field.
- `POST /api/account/sessions/<id>/revoke` looks and deletes in one transaction.
- `GET /api/admin/users/<id>/sessions` and `POST .../<session_id>/revoke` follow
  the ladder every account route follows (`users.may_act_on`).

## Monitoring: request IDs, readiness, metrics

Rules: HTTP-7, HTTP-31, MON-1 to MON-5, LOG-9.

**Request IDs** (`app/core/request_id.py`). A reference is only worth having if
the line it finds says something, so every 500 has a cause. An unhandled
exception's is its repr. `helpers.server_error` takes one: `server_error(request,
cause)`. Both go through `middleware.internal_error`, which prints `[error] <id>
METHOD path: cause` to stderr and leaves the cause on the request for
`RequestLog`.

`RequestID` is its own middleware, outermost, because `RequestLog` does nothing
with the log off.

**`GET /api/ready`** is `meta.get_ready`. It reads the owner marker, which proves
the file opens and the key decrypts it. The check is bounded at 2 seconds (MON-2).

**`GET /metrics`** (`app/core/metrics.py`, `app/routes/metrics.py`) is Prometheus
text, written by hand. It answers 404 while `metrics.enabled` or `auth.api_keys`
is off, then 401 anonymous, 403 for a browser session or a user-scoped key, and
200 for an admin key.

`MeasureRequests` is its own middleware, outside the rate limiter, so a refused
flood shows up in the counters though it never reaches the log.

## Live updates

Rules: LIVE-1 to LIVE-9 in `08-background.md`.

### Live screens: the way to add one

A screen that should show what other people (or background jobs) change, without
anyone pressing refresh, needs two lines: one where the change happens, one on the
screen. The Jobs screen is the worked example.

```python
# Wherever the thing changes, after it is saved (a route, from any thread):
request.app.state.changes.tell( scope_from( request ) or "" , "orders" )

# A job, for one instance it visited, or for every scope:
notifier.tell( instance.iid , "orders" )
notifier.tell_everyone( "jobs" )               # main.py, registry.on_change
```

```js
// In the screen's init(): refresh is the function that already loads the list.
Changes.watch( "orders" , { screen: "orders" , refresh: () => this.refresh() } );
```

A topic is a fixed word chosen in code, matching the pattern of LIVE-8, like
`orders` or `team`. `tell` prints and drops anything else.

**On the server**, `app/core/changes.py` keeps one `sse.Hub` per scope
(`app.state.changes`). `CHANGES_LIMIT` (256 in main.py) bounds open pages per scope.
`security.still_signed_in` re-checks the session every 15 seconds without counting
as activity. Only the topics a page asked for reach it (`Client.accept`).

The page side is `static/js/changes.js` (`Changes.watch`, `hold()`); "Live screens (changes.js)" in
`../webserver-spec/guides/frontend.md` says what it does at length.

### Underneath: app/core/sse.py

`app/core/sse.py` is server-sent events by hand: the format is a few lines of
text. `sse.event` turns a line break in the data into the next `data:` line, so
data can never start a field of its own.

**A hub is per scope** (INST-10): `sse.Hubs` makes one `Hub` per key on first use
(`app.state.log_hubs` is one per scope), and a page joins the hub of its own scope.

`EventStream` is the response for one client. Three things about it are not
obvious:

- **The slot is freed in a `finally` around `__call__`,** not in the generator.
  When a client goes away Starlette cancels the send, and a generator suspended
  there can be left unfinished.
- **Every `send` has a 30 second timeout** (LIVE-4).
- **Every 15 seconds it sends `: ping` and asks again** whether the request is
  still allowed. For the log tail that is `security.still_owner`, which calls
  `load_session` directly, so it does not count as activity and cannot be
  answered by an API key.

Besides `GET /api/changes`, the template has one stream: `GET
/api/owner/logs/stream`, the Logs screen's live tail (LIVE-6). The nudge comes from
the log writer's `on_flushed`, gated to one a second because a quiet server flushes
after every entry.

## Stopping cleanly

JOB-9. A stop has to finish in order, and each step has a bound:

| step | where | bound |
|---|---|---|
| end the live streams | `graceful.Server.shutdown` calling `on_stop` | at once |
| requests finish | uvicorn, `timeout_graceful_shutdown` | 10 seconds |
| a job in progress | `Registry.stop`, from the lifespan | 5 seconds |
| the log is flushed and closed | the lifespan | normally milliseconds |

The first row is `app/core/graceful.py` (`graceful.run`, `graceful.Server`). The
bounds add up to more than `docker stop`'s default 10 seconds, hence
`--stop-timeout 20` in `docker/run.sh`, and 20 seconds before `scripts/lib.sh`
sends SIGKILL.

## Paging lists

HTTP-20 in `05-http.md` is the contract (`limit`, `offset`, `{rows, next, total}`,
sortable lists). The MCP list tools are the routes themselves, so they take the
same arguments and answer the same shape. For a new list, base its request on
`Page` (with `dir: Dir = ""` last, after its own `sort` Literal), its reply on
`Paged`, and fill it with `cut_page` or `sorted_page` from
`app/routes/helpers.py`, so it pages the same way. `manage`, the internal callers
and the model functions still see every row.

## Error pages

HTTP-19 in `05-http.md` and UI-33. `app/core/error_page.py` decides by asking
whether the request is a page load, so `api.js` always gets JSON and a missing
stylesheet is a plain-text 404 that reads clearly in the console. The CSP allows
no inline styles or scripts, so the page links the stylesheets and `theme.js` the
app already serves, which the rate limiter exempts: it is light unless this
browser saved a dark choice.

**There is no blanket `index.html` fallback** (HTTP-24, UI-49). The static server
reads each screen's path from `index.html`'s `data-path`. A new screen needs only
its `data-path`; a page with a path of its own outside `index.html` gets a route
before the catch-all, as `serve_login_page` does.

## Maintenance mode

MAINT-1 to MAINT-6 and HTTP-10 in the spec. `server.maintenance` is `[live]`, so
Settings, `config set` and a hand edit all apply on the next request. The rules
and the check are in `app/core/maintenance.py`.

## The API reference

HTTP-1, HTTP-26, STRUCT-13. The API reference is four files, all written from the
code and committed: `config/api.json` (OpenAPI 3.1), `config/mcp.json` (the MCP
tools, see [above](#configmcpjson-the-mcp-reference)), and `config/api.md` and
`config/mcp.md`, the same two again as tables a person reads. The API keys and MCP
cards on Account link each JSON file and, with `app.repo` set, its readable `.md`
on the repository's site. Nobody edits them by hand.

**Where the docs live.** Nowhere of their own: every route is declared once, as a
typed handler beside its code (`app/apidocs/route.py`), with its method and path first:

```python
class CreateUser( Request ):
    display_name: Annotated[ str , Meta( min_length=1 , max_length=80 , extra={ "error": "display name must be 1-80 characters" } ) ]
    role: Annotated[ Literal[ "admin" , "user" ] , Meta( extra={ "error": "role must be admin or user" } ) ]
    max_uses: MaxUses | None = None
    expires_in_minutes: ExpiresInMinutes | None = None

@route(
    "POST /api/admin/users" , summary="Create an account" ,
    tag="Admin" , role=ADMIN , status=201 ,
    description="Make a new account and its first login link, to hand to the person. role is admin or user. "
    "Answers with user_id and the link." ,
    mcp_note="Answers with login_url (open it to sign in; ...), expires_at and max_uses. ..." ,  # feature:mcp
    mcp="admin_create_user" , call=with_login_url ,  # feature:mcp
)
def create_user( request: Request , body: CreateUser ) -> CreateUserReply:
    ...
```

`app/routes/__init__.py` builds the route list from every declaration in its `MODULES`: the
most specific path first (a clash is an error, not a matter of order), each route behind the
guards its declaration implies -- its feature's switch from `FEATURE_GUARDS`, then
`RequireLogin`, `RequireAdmin`, `RequireOwner` or `RequireAPIKey`, then `RequireSession` for
`SESSION_ONLY`, then its own `use=[...]`. A route with a tool shares one text with it:
the tool's title is the summary (with ` (admin)` for an admin-only tool) and its description is
the description, then `mcp_note`, words only the tool shows; `mcp_title`/`mcp_description`
replace them where a browser and an agent get different things. Every tool line ends
`# feature:mcp`, so pruning mcp cuts exactly those. The handler's docstring is
for the code's readers and never reaches the docs. The second parameter's type is the whole of what the route
takes: a field marked `Annotated[T, PATH]` or `Annotated[T, QUERY]` comes from the URL, the
rest from the JSON body. The return type is what it answers. They are msgspec Structs:
`msgspec.json.schema_components` turns them into JSON Schema and `app/apidocs/reflect.py` puts
that in the docs' shape, the same shape Go writes. A field is required unless it has a default,
`T | None` may be null, `Literal[...]` is an enum, and `Meta` carries `min_length`/`max_length`,
`ge`/`le`, `pattern`, `description`, `examples` and `extra_json_schema` (a `format`). A Reply
with `api_name` (a ClassVar) is a named schema, `api_doc` its description; `one_of(name, A, B)`
a union. msgspec is pinned in `requirements.txt`: it ships wheels for Alpine, glibc Linux, macOS
and Windows.

**The same types check every request,** before the handler runs and in this order (Go's,
word for word): the body is a JSON object ("malformed request body"), a browser session's POST
carries its csrf_token (403), a URL value reads as its type, no field is unknown (400 "unknown
field: x"), then each field in declaration order: present if required, the right JSON type
("malformed request body"), within its limits (HTTP-2). A missing field or a broken limit answers the
field's `Meta(extra={"error": ...})` ("x is required" / "x is invalid" / "x must be one of: ..."
without one). The handler gets the checked Struct and returns the reply, or raises `Refused`.
The MCP tool for the route (its `mcp=`) takes the same type as its arguments, URL
fields included, so its input schema and its checks are the route's.

**How it is built.** `apidocs.build` (`app/apidocs`) walks the route table the app really
registers and pairs each route with its declaration, so paths and methods
come from the code that serves them. The pages at `/login/*` and `/join/*` and
the catch-alls are the only routes left out. `operationId`, path parameters and
the shared error replies are worked out, and so is each route's list of error statuses: 400
for a request with fields or a csrf token, each guard's `statuses`, and the handler's own
`errors=`. Everything else comes from the declaration.

**Who may call.** `access` (the default is anyone signed in; `PUBLIC`, `SESSION_ONLY` or `KEY_ONLY` otherwise) and `role` (`ADMIN`, or `OWNER`, which is session-only too) become `security` and `x-required-role` (HTTP-3, HTTP-4). A test
(`test_mcp_parity.py`) calls every route with an admin key to check that the guards agree.
A route a key may call either has an MCP tool or a `mcp_http` reason, one line
on why it stays HTTP only (see [MCP](#mcp-the-api-keys-for-agents)). `feature`
becomes `x-feature` on the path, which scaffolding reads to cut a part out.

**What keeps it honest.** `app/tests/test_api_docs.py`: `test_every_route_is_documented` fails while a route's endpoint was not declared with `@route`; `test_the_api_docs_are_current` fails while a committed file differs from what the code says (`scripts/api_docs.sh`, which is `python -m app.apidocs`, rewrites them, needing nothing but the app's requirements). And `RoutesTestCase.check_reply` holds each 2xx JSON reply a route test gets against the documented schema. Since a handler returns its declared reply type, the docs cannot drift from it; this is the safety net for what the types cannot say.

**Scaffolding.** The template ships the three files for a project with every
part. A project scaffolded without some parts runs `scripts/api_docs.sh` once,
and its tests say so until it has. A maintainer who changes the template's docs
runs `scripts/refresh_api_docs.py` in the skill, which scaffolds a full project
and copies its files back; `check_features.py` fails while they are stale.

### Bulk routes

HTTP-21 and MCP-10 are the contract. `bulk=True` in a route's `@route(...)` gives
it a bulk version. `@route` mounts it at `POST` the route's path with `/api/` made
`/api/bulk/` and its `{params}` left out (`bulk_path=` names another), behind the
route's own guards, and with `mcp=` `build_registry` makes the tool `<tool>_bulk`.
`x-bulk-of` in api.json names the route it repeats.

```json
{ "items":  [ { "user_id": 3 } , { "user_id": 7 , "disabled": false } ],
  "shared": { "disabled": true } }
```

An item is the route's request as its MCP tool takes it, URL fields and all;
`shared` holds body fields every item gets unless it sets its own. The 100-item
bound is `BULK_MAX_ITEMS`. `@route` refuses `bulk=True` on a GET, a route with no
`{id}`, one that writes its own reply or reads its own body, a tool with `call=`,
and a coroutine handler (items run in a worker thread). The code is
`app/apidocs/bulk.py` and `Tool.for_bulk` (`app/mcp/registry.py`); the tests are
`app/tests/test_bulk.py`.

## Webhooks

Rules: HOOK-1 to HOOK-17 in `08-background.md`. The code is `app/core/webhooks.py`,
`app/models/webhooks.py` and the Webhooks routes.

**It is an outbox.** `request.app.state.webhooks.emit(event, data)` (a route's
handler runs in a worker thread) writes one delivery row per endpoint that wants
the event and returns (HOOK-6). The event names are a fixed list in
`app/models/webhooks.py`; to add one, append it to the list and emit it where the
thing happens. `webhook_cases.json` has worked examples of the signature (HOOK-8).

**The secret** is sealed with the secret key on its own, the way a TOTP secret is,
and `sealed.rekey_record` carries it across a rotation and a restore (DATA-29).

The check on the dialled address (HOOK-12, HOOK-13) is in `app/core/webhooks.py`,
and `test_webhooks.py` covers it; see `deviations.md`.

## File uploads

Rules: FILE-1 to FILE-32 in `../../webserver-spec/spec/06-files.md` (the
three-step protocol, pieces and resume, the per-file key and the layout on disk,
who may do what, quota, cleanup, the rate budget, downloads). The code is
`app/models/files.py` (storage) and `app/routes/files.py` (who may do what).

### A file arrives in pieces

FILE-1 to FILE-11. The server keeps the count of received pieces; `files.js` never
trusts its own. See `deviations.md` for the body-read limit.

### Encryption: one key per file

FILE-12, FILE-13. The sealed key field is in `SEALED_FIELDS` in
`app/models/sealed.py`, and neither `rotate-key` nor restore has any code for
files. Each piece is sealed with `xchacha_encrypt_bound`.

### Who can reach what

FILE-16 to FILE-19.

### On disk and cleaning up

FILE-14, FILE-22 to FILE-24. Deleting an account needs no code for files.

### Sending a file from a script

FILE-30.

## Why credentials are shaped `<id>.<secret>`

Rules: AUTH-1 to AUTH-4, CRYPTO-5 to CRYPTO-7, DATA-33. Comparisons go through
`encryption.constant_time_equal`.

## Which crypto is used where, and why

Rules: `07-crypto.md` (CRYPTO-1 to CRYPTO-35). Everything lives in
`app/core/encryption.py`. Nothing else in the project imports `secrets`,
`hashlib`, `hmac`, `bcrypt`, or `nacl` -- that is what makes "how does this app
handle secrets" a one-file question.

| Primitive | Library | Used for |
|---|---|---|
| OS CSPRNG | `secrets` | Every credential, key, and nonce |
| bcrypt | `bcrypt` | Hashing one-time login secrets, PINs, and password digests |
| HMAC-SHA1 | stdlib | TOTP codes (RFC 6238) |
| XChaCha20-Poly1305 | PyNaCl (libsodium) | Session cookie payloads, records at rest, uploaded files |
| sha256 + `hmac.compare_digest` | stdlib | Session, API key, and invite link secret lookup, constant-time compare |
| secretbox (XSalsa20-Poly1305) | PyNaCl | Available for authenticated blobs; unused by the base template |
| X25519 | PyNaCl | Available for key exchange; unused by the base template |

Every way a cookie can be wrong -- too short, not base64, wrong key, tampered --
ends in `CipherTextError`, which the caller treats as "not signed in" (CRYPTO-4).

All three libraries ship prebuilt musllinux wheels, so the Alpine image still
needs no compiler; the Dockerfile enforces that with `--only-binary=:all:`.

## Encrypted records in SQLite

SQLite is the file. What goes in it is records: `app/core/db.py` gives every
"bucket" a table of `(key, value)` rows, and each value is a JSON document,
XChaCha-encrypted with the key in `secret.key` when `server.encrypt_at_rest` is on
(the default; DATA-26). Models never see SQL or ciphertext; they call
`put`/`get`/`all`/`update_value`/`delete_where` with plain dicts (DATA-3).

**Why SQLite rather than a key/value library.** It is in the standard
library, it is one file, and it gives real transactions and multi-process
access (WAL) for free -- which is what lets `manage` run against a live server
with no control socket (below).

**What it costs.** Encrypted values cannot be queried. Models look records up
by key and scan a bucket for anything else (`any_admin_exists`, listing a
user's keys; DATA-4, DATA-5). At internal-tool scale -- hundreds or thousands of records -- a
scan is microseconds and the simplicity is worth it. It is the wrong shape for
reporting, search, or anything with joins.

**When a feature genuinely needs SQL**, it can create its own table through
`store.connect()` -- but those columns are then *not* encrypted at rest (DATA-31).
That is a decision to make deliberately and write down, not a default to drift
into. For an app that needs that broadly, turn `server.encrypt_at_rest` off
and use tables throughout, or move to Postgres.

**Atomicity.** Anything that reads and then writes takes the write lock first
(`BEGIN IMMEDIATE`): `update_value`, `delete_where`, `next_sequence`, and the
login-token transaction (DATA-32). Anything that edits an existing record goes
through `update_value`.

## At-rest encryption and the secret key tradeoff

CFG-43 to CFG-47 in `09-config.md`, DATA-26 to DATA-31 and CRYPTO-9 to CRYPTO-12.
`config.load` refuses to start with a malformed key, or a missing one once a
database exists, rather than continuing or generating a new one.

### What a sealed value is bound to

CRYPTO-18 to CRYPTO-23 and DATA-26, DATA-30. The subkey function is
`encryption.subkey`. A database sealed the old way (no row in its `sealing` table)
is brought up to date the first time this version opens it, in one transaction,
with the file before kept as `app.db.before-reseal-<time>`. `db.rekey` reads either
way and writes the new way, so rotating the key and restoring an old backup do the
same.

## Why there is no control socket

The Go template runs a unix control socket so `manage` can reach the database
while the server holds it, because bolt locks its file to a single process.
SQLite does not (CLI-22 in `11-ops.md`). In WAL mode any number of local processes
can open the file: readers never block, and a writer waits (up to the 5-second
busy timeout) for another writer rather than failing.

So `manage` -- and anything else that needs the data -- opens the database
directly, whether or not the server is running. The properties the socket
existed to protect still hold without it:

- **One implementation of the rules.** `manage` calls the same model
  functions the routes do, in the same codebase, so disabling an account
  revokes its sessions and pending links and the key ceiling applies
  whichever door a change comes through.
- **The key is guarded by the filesystem either way.** Anything that can run
  `manage` can read `secret.key`; a socket would have guarded nothing extra.

With instances (INST-38) there is one SQLite file per instance plus `control.db`,
and `manage restore-instance` keeps the other instances serving without a socket:
see the Python row of Implementation notes in `14-instances.md` (the registry row
re-read on every acquire, and `instances/<iid>/instance.lock`).

What this means for code you add: a cron job, importer, or sidecar on the same
host should import the models and go through them -- never raw SQL against the
buckets, which would bypass both the rules and the encryption.

## The threadpool rule

SQLite and bcrypt are synchronous. A plain-`def` route handler is run in a
worker thread by the router, so it calls them directly. An `async def` handler
(a stream, a raw body) that calls them directly blocks the event loop, and every other
in-flight request waits -- for a bcrypt redemption, a noticeable fraction of a
second.

So every database or bcrypt call from async code goes through
`await run(fn, ...)` (`app/routes/helpers.py`, Starlette's
`run_in_threadpool`). The actor middleware does the same for the per-request
lookup, and the static server reads and gzips files the same way. A new
handler that forgets this still works -- it just quietly serialises the whole
server behind itself, which is why it is a rule rather than a suggestion.

## Default permission level for new features

STRUCT-16 in `12-structure.md`: a new route defaults to "any signed-in user", and
`GET /api/team` (HTTP-29) is how a feature references other users.

## Why auth is attached where routes are registered

HTTP-1, HTTP-2, HTTP-4. `RequireLogin`, `RequireAdmin`, and `RequireSession` are
ASGI middleware classes. `app/routes/__init__.py` puts them in front of each route,
from its declaration (`guards_of`), rather than each handler calling a helper at its
top. Protection comes from the route's declaration: no `role=` and no
`access=PUBLIC` is anyone signed in, and `declared_routes()` lists every route
with its guards. `LoadActor` runs on every request and resolves the caller at most
once, so a handler and a guard both asking "who is this" do not cost two lookups.

The guards attach to each route (Starlette's `Route(middleware=...)`), not to
a path prefix, so one route's rules never leak onto another, and the routes
are mounted most specific first, with the static catch-all last. Any
`/api/...` path nothing claims answers a JSON 404 rather than falling through
to `index.html`.

## CSRF

HTTP-8 in `05-http.md`. `Api.post` in `static/js/api.js` attaches the token
automatically, so a new endpoint cannot forget it from the client side.

## Why the server holds so little app logic

OVR-2 and STRUCT-3. `app/core/static_files.py` serves whatever is in `static/`,
unmodified except for gzip. `app/routes` exposes the minimum JSON API to make the
auth model usable from a browser; how the admin panel looks lives in `static/js/`.
When adding features, put new server logic in new modules under `app/routes/`
(one concern per file) and keep rendering in `static/`.

## Static asset caching policy

HTTP-22, HTTP-23, UI-46 to UI-49, OVR-9 and UI-51 in the spec.
`app/core/static_files.py` implements it. Path traversal is stopped two ways:
any request containing a `..` segment is rejected outright, and the resolved path
(after symlinks) is then confirmed to still be under the root. The second check is
the real guarantee -- it verifies where the path landed rather than trying to
blocklist how it got there.

The icon in every size, the web manifest and `/js/brand.js` are made by
`app/core/brand.py` (served by `app/routes/brand.py`) from `app.name`,
`app.accent` and `app.initials`, not served from `static/`; see
[ui.md](ui.md#the-brand-one-color-and-a-monogram).

## Where state lives

OVR-6 and CFG-48, CFG-49 in the spec. That convention has its own reference: see
`configuration.md`. Read it before adding a setting or writing a file anywhere,
because the two rules it exists to protect (one backup unit, one file that holds
every setting) are easy to break by accident.

## Changing a stored record: migrations

Rules: DATA-24, DATA-25 in `02-data-model.md`. The database holds a schema version
(`PRAGMA user_version`): how many of the steps in `MIGRATIONS` (`app/core/db.py`)
have run on it. `open_store` runs whatever is missing, in order, before anything
else sees the data.

```python
def split_name( tx: Transaction ) -> None:
    for key , record in tx.all( BUCKET_USERS ):
        first , _ , last = record.pop( "name" ).partition( " " )
        record.update( first=first , last=last )
        tx.put( BUCKET_USERS , key , record )


MIGRATIONS: list[ Migration ] = [
    Migration( "users: split name into first and last" , split_name ) ,
]
```

A step works on plain dictionaries, because it has to keep working after a
model has moved on: never use a model's dataclass in one. `tx` is the same
record API as `Store.transaction`. The copy before the first step is
`app.db.before-migration-v<N>-<time>`. Each database migrates on its own (INST-39).

Migrating under a running server is refused (DATA-25, step 5); see `deviations.md`.

## Live configuration

CFG-13 to CFG-24 in `09-config.md`. `config.yaml` changes under a running server --
the owner's Settings screen, a hand edit, `config set` -- and every one of those
goes through one place, the `Holder` in `app/core/config_live.py`: parse the whole
file over the defaults, validate it, then swap in a new `Config` or change nothing.
The watcher that notices hand edits (`Holder.poll`, every two seconds from an
asyncio task, run in the threadpool) applies a change only once two polls agree on
the content.

Anything that reads a setting per request reads `request.app.state.settings.get()`
(`helpers.get_config` does it for routes) once per request and uses that copy
throughout, never a `Config` captured at startup (CFG-17). What is built once --
the listener, the database, Starlette's body-size limit -- reads `Holder.boot()`,
and its keys are tagged `[restart]` in `defaults.yaml`. `live_config` copies the
boot `Config` and overwrites only the `[live]` fields; a test fails if a tag and
`live_config` disagree (CFG-16). `/mcp` is always routed, answering 404 while
switched off.

## Where assets come from: configured or bundled

CFG-51 in `09-config.md` and UI-46 to UI-49. `app/core/assets.resolve` decides, at
startup, which `static/` directory and which `language.yaml` to serve, and logs the
answer:

```
[assets] static=/srv/app/static (server.static_dir) language=/home/you/.config/myapp/language.yaml
```

That one line answers "why isn't my edit showing up" faster than any amount of
debugging, which is why it is printed on every start.

The rule: `server.static_dir` (default `./static` in the project directory -- the folder holding `config/`) wins
when it exists; otherwise the `static/` that ships beside the `app/` package
is used. In a source checkout those are the same directory, so editing a file
and refreshing just works (and `app/core/live_reload.py` shows the save without
the refresh). The language file is decided independently: `server.language_file`
if set, else a `language.yaml` in the app directory, else one beside `config.yaml`
(`config/language.yaml`), else the bundled copy.

## One entry point

CLI-1 in `11-ops.md`. `python -m app` is the server; `python -m app manage ...`,
`config ...`, `health`, and `version` are the tools around it (`app/__main__.py`).

## Known limits

The language-neutral limits (HTTPS and bearer credentials, rate-limit budgets,
backups, webhooks, logs and so on) are listed under "Known limits" in
`../../webserver-spec/spec/01-overview.md`; state them to the user rather than
letting them be discovered in production. Limits of this stack: [deviations.md](deviations.md).
