# Architecture reference

Read this when you need to explain *why* the template is built this way, or
when you are changing the template itself rather than building features on it.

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
- [Sessions and devices](#sessions-and-devices)
- [Monitoring](#monitoring)
- [Live updates](#live-updates)
- [Paging lists](#paging-lists)
- [Error pages](#error-pages)
- [Maintenance mode](#maintenance-mode)
- [The API reference](#the-api-reference)
- [Webhooks](#webhooks)
- [File uploads](#file-uploads)
- [Why credentials are shaped `<id>.<secret>`](#why-credentials-are-shaped-idsecret)
- [Which crypto is used where, and why](#which-crypto-is-used-where-and-why)
- [At-rest encryption and the secret key tradeoff](#at-rest-encryption-and-the-secret-key-tradeoff)
- [Default permission level for new features](#default-permission-level-for-new-features)
- [Why auth is middleware, not a helper call](#why-auth-is-middleware-not-a-helper-call)
- [CSRF](#csrf)
- [Why the server holds so little app logic](#why-the-server-holds-so-little-app-logic)
- [Static asset caching policy](#static-asset-caching-policy)
- [Where state lives](#where-state-lives)
- [Changing a stored record: migrations](#changing-a-stored-record-migrations)
- [Live configuration](#live-configuration)
- [Where assets come from: disk or embedded](#where-assets-come-from-disk-or-embedded)
- [Known limits](#known-limits)

## Auth model: links first

The rules are AUTH-1 to AUTH-30 in `../../webserver-spec/spec/03-auth.md`: sign-in is by login link, invite link or an optional password, never a signup form, and every way in ends in one function that makes a session (AUTH-12). The "why" of each choice is in the spec; this section keeps the Go specifics.

- **Login tokens** are `server/models/login_token.go`; sessions are
  `server/models/session.go`. Redeeming runs the bcrypt comparison outside any
  transaction, then one bolt write transaction re-checks the use count, checks
  the account and stores the session (AUTH-17). Bolt's single writer is what
  makes two requests racing for a link's last use safe.
- **Your own login link** ("Sign in on another device", on the account screen)
  is `POST /api/account/login-link` (AUTH-19).
- **The first-run admin link** is printed by `server/bootstrap/bootstrap.go`
  (AUTH-20).
- **The look-alike operations** (AUTH-21) and where each is reached:

| Operation | Entry points |
|---|---|
| Reissue login | `New link`, `manage reissue-login`, or your own `Make a login link` |
| Cancel link | `POST /api/admin/users/:id/cancel-login-link`, or your own |
| Disable | `manage set-disabled` |
| Revoke access | `manage revoke-access`, `POST /api/admin/users/:id/revoke-access` |
| Delete | `manage delete-user`, `POST /api/admin/users/:id/delete` |

## Reusable login links

The options (once, N times or unlimited; an expiry preset or never) and their
defaults are AUTH-15 in `../../webserver-spec/spec/03-auth.md`, with the wire
fields under "Wire formats" there and the stored fields under `login_tokens` in
`02-data-model.md`. Every door takes the same two choices: the create-user form,
the per-row **New link** dialog, **Sign in on another device**, `manage
create-login` / `reissue-login` (`-uses 5|unlimited -expires 30m|12h|7d|never`)
and `scripts/login.sh` (`--uses`, `--expires`).

`models.ResolveLoginLink` fills the defaults and checks the limits for every
door, the control socket and CLI included.

## Passwords: an option the owner switches on

The rules are AUTH-40 to AUTH-45 in `../../webserver-spec/spec/03-auth.md`
(AUTH-37 for invite links, AUTH-54 for the guess limiter): the browser derives
the digest, the server bcrypts it and checks only its shape, and links keep
working through a lockout.

- The browser side is `static/js/password.js`; `ITERATIONS` and the salt
  format are part of every stored password, so changing either makes every
  password stop working (AUTH-40).
- The server side is `server/models/password.go` and
  `server/routes/passwords.go`.

## Two-factor sign-in

The rules are AUTH-47 to AUTH-53 in `../../webserver-spec/spec/03-auth.md`.
Go specifics:

- TOTP is written with the standard library's HMAC, so it adds no dependency.
  The QR code is drawn by the vendored `qrcode.js` (UI-27).
- Every browser sign-in ends in `startSignInTx` (`server/models/sign_in.go`),
  inside the transaction that spent the first factor (AUTH-12). For an account
  with 2FA it stores the challenge instead of a session, so a way of signing in
  cannot forget to.
- The code is `server/models/two_factor.go`, `server/routes/two_factor.go`.

## The owner, and deleting accounts

The rules are AUTH-25 to AUTH-30 in `../../webserver-spec/spec/03-auth.md`; with
instances, INST-21 and INST-24 to INST-27 in `14-instances.md` apply them to
the owner seat and the `instance_admin` ladder. Go specifics:

- **One rule for acting on someone else's account** is `models.mayActOnTx`,
  checked inside each change's own transaction (AUTH-26). An app route that
  changes another account should call the same helper.
- **A marker, not a role.** The owner is one id in the `meta` bucket
  (`owner_user_id`). `/api/me` reports `is_owner`; the admin user list marks the
  owner's row.
- **Older databases** get an owner on the next boot (or the next `manage`
  command) from `models.EnsureOwner` (AUTH-25).
- **With instances** the seat is made by `models.EnsureSeat`, and an old owner
  moves to control by `models.MoveOwnerToControl`.
- **Deleting by key:** `POST /api/admin/users/:id/delete` takes admin keys under
  the same owner rules; its MCP tool, `admin_delete_user`, is marked
  destructive.
- **Records your app adds are not touched.** `models.DeleteUser` removes
  sessions, login links, API keys, and the user row (AUTH-24). When a feature
  stores a `user_id` -- an assignee, an author -- decide in `DeleteUser` whether
  those rows go with the account (delete them in the same transaction) or
  outlive it (render a missing user as `#<id>`).

The rules live in `models.DeleteUser`, `models.SetUserDisabled`, and
`models.RevokeAllCredentials`, checked inside each one's own transaction, so
ownership cannot move between a check and the change it guards.

## Instances: closed worlds in one server

The rules are INST-1 to INST-41 in `../../webserver-spec/spec/14-instances.md`,
with the reasons under "Why" there: an instance is its own database file, the
scope comes from the credential and never the URL, and each instance seals under
its own root key, so app routes and the frontend need no change to live inside
one. This section is a map of the Go code. The layout on disk is INST-1 to
INST-5; `instances.NewIID` and `instances.ValidIID` make and check an `iid`.

### One scope per request

Resolving a credential is INST-6 and INST-12 to INST-16. In Go:

- **Handlers get the store from the request, never from a global** (INST-7):
  `security.StoreFrom( c )` (in handlers, `handlers.store( c )`).
  `Guard.LoadUser` binds the store from the credential; a public route that
  takes a credential in its body (sign-in, join) binds it first with
  `Guard.Bind`, before it reads anything. Asking for the store on a request
  with nothing bound panics, which the recover middleware answers with a 500,
  logged. `security.BoundStore( c )` is the same without the failure, for code
  that works either way. Work that is not a request (jobs, webhook delivery)
  borrows with `Manager.Acquire( iid )` and gives it back with the release
  function it returns.
- **Per-scope in-memory state** (INST-10) is keyed by scope: caches, live hubs
  and rate budgets per instance.

### The control scope

The allowlist of INST-8 is `security.ControlAllowed( method , path )`. A route
an app adds is unreachable from control until someone lists it there. `/mcp` is
not on the list.

### Keys

`instances.Root( secret_key , iid )` is the root key of INST-11,
`SubKey( secret.key , "instance:" + iid )`. `control.db`, the control log and the
session cookie use `secret.key` itself. The root is also what an instance export
may carry (INST-37).

### Roles inside an instance

The ladder of INST-26 is `models.MayActOn`, checked in the change's own
transaction; `LowerRole` caps a key's role (INST-25). The guards:

- `RequireOwner` means the seat inside an instance (INST-21).
- `RequireControl` guards `/api/owner/instances...` and `/api/owner/storage`.
  They are not reachable from inside an instance, the seat included, so nothing
  in an instance learns another exists. `POST /api/owner/control` is the one
  exception, and only the seat can use it.
- `RequireInstanceAdmin` guards the powers `instance_admin` shares with the
  seat (INST-29).
- `Guard.RequireOwnerOrControlKey` guards the four routes a control key may call
  (INST-33); `security.IsControlKey( c )` tells a handler which it is. The
  portal's service account inside an instance is marked `MadeByControl`, and
  `models.controlPortalSignsInTx` is its one extra power (INST-26).
- The seat is made by `models.EnsureSeat`, and an old owner moves to control by
  `models.MoveOwnerToControl`.
- Limits and sign-in overrides (INST-32) are `routes/instance_limits.go`
  (`accountRoom`, `storageRoom`, `passwordsOff`).

### Signing in to an instance

INST-17 to INST-19: `GET /i/{scope}`, the `instance_hint` cookie and the
stand-in salt. Link sign-in needs no hint, because the scope is in the
credential.

### The registry and the pool

`instances.Manager` (`server/instances/instances.go`) is `control.db`, the
registry and a pool of open instance databases. The registry is the `instances`
bucket of `control.db`, loaded into memory at start and changed only by a
`control.db` transaction followed by an in-memory swap (INST-31). Instance
databases are opened lazily on first use and borrowed with `Acquire` for the
length of a request or a job step. `instances.max_open` (default 64, `[restart]`)
caps how many are held open: when it is full the longest-idle one nothing is
using is let go, and if every one is in use it opens past the cap rather than
refuse a request. An archived instance is let go as soon as nothing holds it.
Creating, archiving and restoring are INST-34 and INST-35.

### Background work, webhooks and logs

- **Per-scope jobs** (INST-9): `jobs.PerScope( manager , job )` runs a job for
  control.db and then each active instance; `manager.Each` runs one for the
  instances alone; `manager.EachScope` gives the scope with it. `purge` and
  `files` use it; the `webhooks` job does the same for deliveries.
- **One activity log per scope** (INST-1, INST-3, INST-29): an entry's `scope`
  says which log it goes to, and the Logs screen's live stream is a hub per
  scope. The code is `server/logs/scopes.go`.

### Backups, exports and restore

INST-36 to INST-39 hold the rules.

- **An instance export** is `server/backup/export.go`.
- **`manage restore-instance`** runs in `server/backup/restore_instance.go`.
  With the server running, `manage` asks it over the
  [control socket](#the-control-socket), which runs the restore in-process; with
  the server stopped, `manage` works on the files. A refusal over the socket is
  a 409.

### Moving a pre-instance app

INST-40. The code is `server/instances/migrate.go`; `manage migrate-instances
[--dry-run]` runs it on demand (server stopped).

### Where the code is

| Concern | File |
|---|---|
| Registry, pool, keys, create/archive/restore | `server/instances/instances.go` |
| The bound store, scope resolution, the control allowlist, the guards | `server/security/security.go` |
| The seat, the ladder, `instance_admin` | `server/models/owner.go`, `server/models/user.go` |
| The owner's routes | `server/routes/owner_instances.go` |
| Limits and overrides | `server/routes/instance_limits.go` |
| Per-scope jobs | `server/jobs/housekeeping.go` |
| Per-scope logs | `server/logs/scopes.go` |
| Backups, export, restore of one instance | `server/backup/` |
| Moving a pre-instance app | `server/instances/migrate.go` |
| The screen | `static/js/instances.js` (see `frontend.md`) |

`/api/me` is contract 4 and gains the instance fields of `14-instances.md`
("Wire formats"). The owner's settings are in
[`configuration.md`](configuration.md#instances-settings).

## Invite links: one link for a group

The rules are AUTH-31 to AUTH-39 in `../../webserver-spec/spec/03-auth.md`. An
admin makes a link (`POST /api/admin/invite-links`, or `manage create-invite`),
posts it in a group chat, and each person who opens it joins on their own. The
code is `server/models/invite_link.go` (the record and the transactions),
`server/models/pin.go` (PINs and name matching), `server/routes/join.go` (the
public join page's calls), `server/routes/invite_links.go` (the admin panel's),
and `static/js/join.js`, `pin.js`, `invites.js`.

Checking the link, taking a place, creating the account, and storing its session
are one write transaction (AUTH-33), so two people cannot both take the last
place. A link edited after it is made (`rename`, `limits` and `switch-on` under
`/api/admin/invite-links/:id`) is AUTH-38; an admin key may make all three
edits, and the link then counts as that key's (KEY-22). Setting a PIN needs a
browser session (AUTH-36); managing links does not, so an admin key may create,
rename, grow, switch on, delete and restore links (see
[keys and the ways in they hand out](#keys-and-the-ways-in-they-hand-out)).

## API keys: the same roles, for callers that are not browsers

The rules are KEY-1 to KEY-37 in `../../webserver-spec/spec/04-api-keys-mcp.md`.
A key is sent as `Authorization: Bearer <id>.<secret>` and carries a role from
the same set users have, so there is one permission model, not two (KEY-6).
`server/security` resolves both doors into one `Actor`, so a route handler never
knows which was used. It reads `actor.Role` and gets an answer that is already
correct.

### A key can never outrank its owner

The ceiling (KEY-6, KEY-7) is enforced twice:

- **When it is minted.** `models.IssueAPIKey` loads the owner and refuses to
  create an admin-scoped key for a non-admin account. Every path goes through
  it -- the HTTP API, the control socket, the CLI -- so none of them can
  forget the rule.
- **On every request.** `models.NarrowRole` recomputes the effective role as
  the lower of the account's and the key's.

### Why a key request skips the CSRF check

KEY-25 and HTTP-8. The exemption is in `server/security/security.go`, beside the
header parsing: an `Authorization` header, when present, decides the request
(KEY-3).

### Keys and the ways in they hand out

`Guard.RequireSession` gates what a key must not reach even with a correctly
scoped admin key (KEY-24). `APIKey.MaySignIn` is the `may_sign_in` right of
KEY-18, set only from a browser session by the key's own account.

Every login link and invite link records the key that made it (`minted_by_key`,
from `actor.KeyID()`; KEY-22). Revoking or deleting the key runs
`models.VoidLinksMintedByKeyTx` in the same transaction; disabling the key's
account, or taking its admin role away, does the same for every key it holds
(`voidWhatKeysMadeTx`).

### The rest of the model

The lifecycle is KEY-9 to KEY-17 and KEY-26. One Go point: `last_used_at` is
written at most once every 15 minutes (KEY-5) because bolt has a single writer,
and a write per authenticated request would put every other handler behind it.

### A key made for someone else

The mint route and its ladder are KEY-13 and KEY-20. A shell can still make a
key for the owner, with `manage create-key`.

### The portal's own account, and what a key may know about itself

The service account, Connect and the portal's key are KEY-27 to KEY-29 and
KEY-37; what a key may learn about itself is KEY-14. Connect, on the owner's
Account screen in control or an instance (or `manage portal-connect`), is
`server/models/portal.go` and `server/routes/portal.go`. The wire format is
SKILL.md's "Portal contract", and `server/routes/portal_conformance_test.go`
holds the app to it.

### Where the code is

| Concern | File |
|---|---|
| The record, the ceiling, expiry, the per-user cap | `server/models/api_key.go` |
| Header parsing, the `Actor`, `RequireSession`, CSRF exemption | `server/security/security.go` |
| Endpoints for minting, listing, revoking, deleting | `server/routes/api_keys.go` |
| Admin CLI (`list-keys`, `create-key`, `revoke-key`, `delete-key`) | `server/manage/manage.go` |
| The same operations for other processes | `server/control/control.go` |
| The screen | `static/js/keys.js` |

## Soft delete and restore

The rules are DATA-14 to DATA-19 in `../../webserver-spec/spec/02-data-model.md`
(and KEY-11 for keys). The frontend's toast says "API key deleted · Undo", and
Ctrl+Z does the same (`references/frontend.md`, "Undo and redo"); the server
makes that true rather than the screen faking it. In Go:

- `APIKey` and `InviteLink` embed `models.SoftDelete`
  (`server/models/soft_delete.go`): `DeletedAt` and `DeletedBy`. `LoadAPIKey`
  and `LoadInviteLink` refuse a marked row, `Live()` is false, and deleting it
  again is `db.ErrNotFound`.
- Restore is `POST /api/keys/:key_id/restore`,
  `/api/admin/keys/:key_id/restore` and `/api/admin/invite-links/:link_id/restore`;
  `RestoreWindow` is the 10 minutes of DATA-16.
- The CLI hard-deletes with `PurgeAPIKey`, directly or through the control
  socket (DATA-18).

A new deletable record follows the same pattern: embed `SoftDelete`, delete
with `markDeleted` and restore with `unmarkDeleted` inside `UpdateValue`,
filter `Deleted()` out of its listing and loader, add a `/restore` route
answering through `restoreRefusal`, and check `deletedLongAgo()` in its
purge: a `models.PurgeX( store )` called from `purge()` in
`server/jobs/housekeeping.go`, like `PurgeWebhooks`. Tests: `server/models/soft_delete_test.go`.

Server-backed undo of an *edit* uses compare-and-set instead: the request
carries the value it expects to replace (`expect`), checked in the same
transaction, and a mismatch is 409 with the current value (`models.RenameUser`
is the worked example; UI-42).

## MCP: the API keys, for agents

The rules are MCP-1 to MCP-18 in `../../webserver-spec/spec/04-api-keys-mcp.md`:
`POST /mcp` speaks the Model Context Protocol, so an agent can use the app with
an API key. It is the API keys in another shape, not a new way in. In Go:

- **Keys only:** `Guard.RequireAPIKey` is `RequireSession` turned around
  (MCP-13).
- **Every key route, and nothing more** (MCP-15, KEY-24). A tool is declared in
  its route's `@route(...)` as `mcp="name"`; a key-callable route that stays
  HTTP only gives an `mcp_http` reason there instead.
  `server/routes/mcp_parity_test.go` holds the two lists together, and calls
  every route with an admin key to check the docs' `security` against the
  guards.
- **One set of rules** (MCP-8): a tool runs its route's own handler. A tool
  that adds to the answer names a `call=` (in `server/routes/mcp_tools.go` and
  `mcp_tools_accounts.go`) that is given the route's handler to run.
- **File bytes travel over HTTP** (MCP-12). The same pattern fits any other
  binary an app adds.
- **The transport is written by hand** (`server/mcp/`, about 300 lines) rather
  than with an SDK, because four methods do not justify a dependency and its
  net/http adaptor.
- **`server.mcp: false`, or `auth.api_keys: false`,** makes `/mcp` answer 404
  (`RequireMCP`, the feature's switch; MCP-14).

### Agent keys: when one tool call at a time is not enough

KEY-31 to KEY-35 and MCP-18 hold the rules. The code is `MintAgentKey` and
`agentKeyAllowedTx` in `server/models`, `mintAgentKey` and `revokeSelf` in
`server/routes`, and `mcpInstructions` in `server/routes/mcp_tools.go`.

### config/mcp.json, the MCP reference

MCP-17: generated by `scripts/api_docs.sh`, never edited by hand; a test fails
while the committed copy is stale. It names no features: scaffolding cuts a
pruned feature's tools out by their route's `x-feature` in `api.json`. See
[The API reference](#the-api-reference).

### Where the MCP code is

| Concern | File |
|---|---|
| JSON-RPC, version negotiation, the transport rules | `server/mcp/mcp.go` |
| `Tool`, argument binding, `Refuse`, role filtering | `server/mcp/registry.go`, `server/mcp/route.go` |
| The built-in tools | `mcp="name"` in each route's `@route(...)`, registered by `server/routes/routes_generated.go`; the calls that add to an answer in `server/routes/mcp_tools.go` |
| config/mcp.json, and the parity tests | `server/routes/mcp_parity_test.go`, `server/routes/api_docs_test.go`, `scripts/api_docs.sh` |
| The guard | `Guard.RequireAPIKey` in `server/security/security.go` |
| End-to-end tests | `server/routes/mcp_test.go` |

## The activity log

The rules are LOG-1 to LOG-23 in `../../webserver-spec/spec/08-background.md`.
The code is `server/logs`, `middleware/request_log.go`, `routes/logs.go`,
`static/js/track.js` and `static/js/logs.js`. In Go:

- **Writers** (LOG-6): `request` and `error` entries come from
  `middleware.RequestLog`; `auth` and `admin` from `handlers.audit` and
  `auditAs`; `ui` from `POST /api/logs/events`, sent by `track.js`. The client
  address goes through the same `TrustProxy` rules as the rate limiter.
- **Redaction** is `logs.Redact` (LOG-8).
- **Sealed lines** use `encryption.ChaCha*` (XChaCha20-Poly1305; LOG-3).
- **How it is written** (LOG-4): `Logger.Log` puts the entry on the channel and
  returns; one goroutine writes. The writer, the readers and the pruner share
  one mutex, so a file is never compressed or deleted mid-write.
- **Who reads it** (LOG-13) is `Guard.RequireOwner`: the owner, from a browser
  session (an instance's admins read their own instance's log, INST-29).
  `manage logs` reads the same files from a shell; they are append-only, so
  that is safe with the server running (CLI-11).
- **Search** is `logs.ParseQuery` (LOG-18). It is a linear pass over the day's
  lines, decrypting each -- see Known limits.

## Background jobs

The rules are JOB-1 to JOB-9 in `../../webserver-spec/spec/08-background.md`.
Anything that has to happen on a schedule is a job in `server/jobs`, not a
goroutine of its own. A job is a name, an interval and a function:

```go
registry.Register( "send-digest" , 24 * time.Hour , func() ( note string , err error ) {
	sent := 0
	failures := manager.Each( func( instance instances.Instance , store *db.Store ) ( visit_err error ) {
		count , visit_err := digest.Send( store )
		sent += count
		return
	} )
	note = fmt.Sprintf( "sent %d" , sent )
	for iid , failure := range failures { err = errors.Join( err , fmt.Errorf( "%s: %w" , iid , failure ) ) }
	return
} )
```

There is no server-wide store, so a job that touches app data visits each
instance (INST-9): `manager.Each` runs the function once per active instance
with that instance's store, catches an error or panic in one and carries on with
the rest, and returns the failures by `iid`. `jobs.PerScope( manager , job )`
does the same for a job that every database needs, control.db included, which is
how `purge` and `files` run.

Register it in `main.go`, beside `jobs.Housekeeping`, before `registry.Start()`.
The registry then gives it everything the spec asks of a job, and a row on the
owner's Jobs screen (`GET /api/owner/jobs`), with no other change.

- **`note` says what a run did.** "not due" and "wrote a backup" both end with
  no error, and the owner needs to tell them apart. Return a note and an error
  together for a run that did part of its work.
- **A panic** becomes that run's error; a failure is printed and logged as a
  `system` entry (JOB-3, JOB-4).

`Housekeeping` registers the jobs every app has (JOB-7): `purge`, `prune-logs`
(only while the activity log is on), `backup`, and the `instances` job. Each
purge step runs whatever happens to the one before (DATA-20).

## Sessions and devices

The rules are AUTH-9 to AUTH-13 in `../../webserver-spec/spec/03-auth.md`; the
routes are under `sessions` in `05-http.md`, and an admin's view of an account's
devices is PORTAL-9 in `11-ops.md`. In Go:

- **A session records its sign-in address and browser** in `signInResponse`
  just after the session is made, since every way of signing in ends there and
  the transaction that makes it has no request to read. They are best effort,
  and optional, so a session from before they existed still loads.
- **Last seen** is written, and the session renewed, at most every 15 minutes, by
  `Guard.renewSession`, for the same reason as an API key's last use (bolt's
  single writer). It runs after the route, so a route sees `LastSeenAt` as it
  was. A reply a shared cache may keep renews nothing and carries no cookie
  (HTTP-32): a route that sets its own `Cache-Control` needs nothing extra. Nor
  does a streamed reply, since what feeds it may hold a read transaction that a
  write would wait for. The write is not
  in `LoadSession`: a stream re-checking its session is not the person being
  there.
- The ladder for an admin ending or reading someone's sessions is
  `models.MayActOn` (AUTH-26).

The list names only fields it means to show (`sessionRow`), so the secret's hash
and the CSRF token cannot reach a response through a change to the model.

## Monitoring

The rules are MON-1 to MON-5 in `../../webserver-spec/spec/08-background.md`. In
Go:

- **Request IDs** come from `middleware.RequestID`, the outermost middleware
  (LOG-9).
- **The cause of a 5xx** reaches the log and never the client:
  `serverError( c , cause )` returns the cause instead of writing a response;
  `ErrorHandler` (`server/middleware/errors.go`) answers with the generic message
  and the id, and `RequestLog` records the cause. Pass the real error at every
  call.
- **`/metrics`** is printed by `server/metrics` with no client library
  (MON-3, MON-4). Keep the no-path-labels rule for any metric you add.

## Live updates

The rules are LIVE-1 to LIVE-9 in `../../webserver-spec/spec/08-background.md`:
a stream sends a nudge, not the data, and the page reads again through the route
it always uses.

### Live screens: the way to add one

A screen that should show what other people (or background jobs) change, without
anyone pressing refresh, needs two lines: one where the change happens, one on the
screen. The Jobs screen is the worked example.

```go
// Wherever the thing changes, after it is saved. Never blocks; a nil
// Notifier (a test) tells nobody.
handlers.Changes.Tell( security.ScopeFrom( c ) , "orders" )

// Something that belongs to the whole server rather than one instance, such
// as the background jobs (main.go):
registry.OnChange = func( string ) { notifier.TellEveryone( "jobs" ) }
```

```js
// In the screen's init(): refresh is the function that already loads the list.
Changes.watch( "orders" , { screen: "orders" , refresh: () => this.refresh() } );
```

`Tell` logs and drops a topic that does not match LIVE-8's pattern. On the
server, `server/changes` keeps one `stream.Hub` per scope, so what a page hears
never crosses instances. `changesLimit` (256 in main.go) bounds open pages per
scope: each holds a connection and a goroutine while it is showing. The route is
`streamChanges` (`server/routes/changes.go`), a browser session only, and
`Guard.StillSignedIn` is its heartbeat check. A script holding an API key asks
the route it cares about instead.

### Underneath: server/stream

`server/stream` pushes server-sent events to a page: an `EventSource` there, a
`stream.Hub` here. `server/changes` is built on it, and the Logs screen's Live
button uses it directly, with a hub of its own, because its check is the log
reader's rather than anyone signed in.

```go
// main.go: one set of hubs per topic, a hub for each scope, closed on
// shutdown beside log_stream.
orders := stream.NewHubs( 32 )

// A route, behind whatever guards it needs.
func ( handlers *Handlers ) StreamOrders( c fiber.Ctx ) ( err error ) {
	raw := c.Cookies( handlers.cfg().CookieName )
	hub := handlers.Orders.For( security.ScopeFrom( c ) )
	// Asked on every heartbeat. It runs after the request has ended, so it
	// uses what was copied above and never c.
	err = stream.Serve( c , hub , func() bool {
		_ , _ , user , _ , release := handlers.Guard.LoadCookieSession( raw )
		defer release()
		return user != nil
	} )
	return
}

// Wherever something happens, in the scope it happened in. Never blocks.
handlers.Orders.Publish( scope , "changed" , "1" )
```

**A hub is per scope** (INST-10): `stream.Hubs` makes one `Hub` per key on first
use, and a page joins the hub of its own scope. The check above reads the
session through `Guard.LoadCookieSession`, which finds the right database for the
cookie's scope and hands back a `release` to call.

`Serve` handles what is unlike a normal request (LIVE-3 to LIVE-5; the write deadline is in [deviations.md](deviations.md)):

- **Middleware runs once, at connect.** The check you pass runs on every
  heartbeat and ends the stream when it says no. It runs after the request has
  ended: copy what it needs first, and never use `c` in it. `Guard.StillOwner` is
  the Logs screen's.
- **The writer has its own goroutine**, where a panic would end the process, so
  it recovers.
- **A stream never finishes by itself**, so `Hub.Close` has to end it on
  shutdown (LIVE-5). Forget that and every open page costs the whole drain
  timeout.

## Paging lists

The list shape (`limit`, `offset`, `next`, `total`; sortable lists) is HTTP-20 in
`../../webserver-spec/spec/05-http.md`. For a new list, put `Page` in its request
type (and `Direction` last, after its own `sort` enum), embed `Paged` in its
reply, and fill it with `cutPage` or `sortedPage` from
`server/routes/pagination.go`, so it pages the same way. The MCP list tools are
the routes themselves (MCP-8), so they take the same arguments and answer the
same shape.

**Paging bounds the response, not the read.** See [Known limits](#known-limits).

## Error pages

HTTP-19 in `../../webserver-spec/spec/05-http.md` defines what a browser sees
and what everything else sees. The code is `server/errorpage/errorpage.go`,
which decides by asking whether the request is a page load. Its text is the
`error_page` section of `language.yaml`, HTML-escaped.

**No blanket `index.html` fallback** (HTTP-24). The static server reads the
`data-path` values from `index.html` and serves it for exactly those paths, plus
`/signed-out/invalid|expired|ended`; `/login/...` and `/join/...` have routes of
their own. A new screen needs only its `data-path`; a page with a path of its own
outside `index.html` gets a route before the catch-all, as `ServeIndex` does.

## Maintenance mode

The rules are MAINT-1 to MAINT-6 and HTTP-10 in
`../../webserver-spec/spec/08-background.md` and `05-http.md`. The code is
`server/middleware/maintenance.go`, and the check is in
`server/routes/maintenance.go`.

## The API reference

The reference is four generated files, written from the code and committed:
`config/api.json` (OpenAPI 3.1), `config/mcp.json` (the MCP tools, see
[above](#configmcpjson-the-mcp-reference)), and `config/api.md` and
`config/mcp.md`, the same two again as tables a person reads (HTTP-26,
STRUCT-17). Nobody edits them by hand.

**Where the docs live.** Nowhere of their own: every route is declared once, as a
method on `*Handlers` whose doc comment ends with its `// @route(...)`, spelled exactly like the
Python template's decorator:

```go
type createUserRequest struct {
	DisplayName string `json:"display_name" jsonschema:"minLength=1,maxLength=80" error:"display name must be 1-80 characters"`
	Role        string `json:"role" jsonschema:"enum=admin,enum=user" error:"role must be admin or user"`
	models.LoginLinkRequest
}

// createUser makes an account and its first login link.
//
// @route("POST /api/admin/users", summary="Create an account",
//     tag="Admin", role=ADMIN, status=201,
//     description="Make a new account and its first login link, to hand to the person. role is admin or user. "
//         "Answers with user_id and the link.",
//     mcp_note="Answers with login_url (open it to sign in; ...), expires_at and max_uses. ...",  // feature:mcp
//     mcp="admin_create_user", call=withLoginLinkURL,  // feature:mcp
// )
func ( handlers *Handlers ) createUser( c fiber.Ctx , in *createUserRequest ) ( reply *createUserReply , err error ) { ... }
```

The doc comment above the declaration is for the code's readers and never reaches the docs.
The values are Python's (`"strings"`, adjacent ones joined so long text wraps, `ADMIN`,
`SESSION_ONLY`, `True`, tuples `errors=(404,)`, lists `use=[...]`), and the Go expressions in
`use`, `call` and `enabled` stay Go, copied as they are into the table so the compiler checks
them. A route with a tool shares one text with it: the tool's title is the summary (with
` (admin)` for an admin-only tool) and its description is the description, then `mcp_note`,
words only the tool shows. `mcp_title`/`mcp_description` replace them where a browser and an
agent get different things. Every tool line ends `// feature:mcp`, so pruning mcp cuts them.
`go generate` runs `server/apidoc/gen`, which reads the declarations
(`server/apidoc/routegen` documents every key) and writes `server/routes/routes_generated.go`:
the route table, the most specific path first, each route behind the guards its declaration
implies (its feature's switch from `featureGuards`, then `RequireLogin`, `RequireAdmin`,
`RequireOwner` or `RequireAPIKey`, then `RequireSession` for `SESSION_ONLY`, then any
`use=[...]`), and the MCP tools. It refuses an unknown key, a bad value, the old `//apidoc:`
directives, a `{param}` that is not a `path:` field, and two routes that could match one
request, by file and line. The request type is the
whole of what the route takes: a field tagged `path:"name"` or `query:"name"` comes from the URL,
the rest from the JSON body. The reply type is what it answers. github.com/invopop/jsonschema
turns both into JSON Schema and `server/apidoc/reflect.go` puts that in the docs' shape: `json`
names a field and `omitempty` makes it optional, a pointer may be null, and the `jsonschema` tag
carries `minLength`/`maxLength`, `minimum`/`maximum`, `enum`, `pattern`, `format`, `default`
and `example`, with `jsonschema_description` for the description. A type with an `APIName`
method is a named schema, one with `APIOneOf` a union, one with `APIDoc` has a description.

**The same types check every request,** before the handler runs and in this order: the body is
a JSON object ("malformed request body"), a browser session's POST carries its csrf_token (403),
a URL value reads as its type, no field is unknown (400 "unknown field: x"), then each field in
declaration order: present if required, the right JSON type ("malformed request body"), within its
limits. A missing field or a broken limit answers the field's `error` tag ("x is required" / "x
is invalid" / "x must be one of: ..." without one). The handler gets the checked value and returns
the reply, or a refusal. The MCP tool for the route (its `mcp=`) takes the same
type as its arguments, URL fields included, so its input schema and its checks are the route's.

**How it is built.** `apidoc.Build` (`server/apidoc`) walks the route table the app really
registers and pairs each route with its declaration (`apidoc.Mount` names the route after its
method and path), so paths and methods come from the code that serves them. The pages at `/login/*` and `/join/*` and
the catch-alls are the only routes left out. `operationId`, path parameters and
the shared error replies are worked out, and so is each route's list of error statuses: 400
for a request with fields or a csrf token, 401, 403 and 404 from its guards, and the
handler's own `errors=`. Everything else comes from the declaration.

**Who may call.** `access` (the default is anyone signed in; `PUBLIC`, `SESSION_ONLY` or `KEY_ONLY` otherwise) and `role` (`ADMIN`, or `OWNER`, which is session-only too) become `security` and `x-required-role`, and the guards (HTTP-3, HTTP-4). A test
(`mcp_parity_test.go`) calls every route with an admin key to check that the guards agree.
A route a key may call either has an MCP tool or an `mcp_http` reason (MCP-15; see [MCP](#mcp-the-api-keys-for-agents)). `feature`
becomes `x-feature` on the path, which scaffolding reads to cut a part out.

**What keeps it honest.** `server/routes/api_docs_test.go`: `TestEveryRouteIsDocumented` fails while a route is mounted without a declaration; `TestTheRouteTableIsCurrent` fails while `routes_generated.go` is not what the declarations say; `TestAPIDocsAreCurrent` fails while a committed file differs from what the code says (`scripts/api_docs.sh` runs `go generate`, then that test with `-update`). And every test app has `checkReplies` in front of its routes: each 2xx JSON reply is held against the documented schema. Since a handler returns its declared reply type, the docs cannot drift from it; this is the safety net for what the types cannot say, such as a field left out by `omitempty`.

**Scaffolding.** The template ships the three files for a project with every
part. A project scaffolded without some parts runs `scripts/api_docs.sh` once,
and its tests say so until it has. A maintainer who changes the template's docs
runs `scripts/refresh_api_docs.py` in the skill, which scaffolds a full project,
copies its files back and writes the template's own route table (with its feature
markers, so pruning cuts each route with its handler); `check_features.py` fails
while they are stale.

### Bulk routes

The twin route, its body and its reply are HTTP-21 in
`../../webserver-spec/spec/05-http.md`. `bulk=True` in a route's `@route(...)`
gives it a bulk version (`bulk_path=` names another path), and with `mcp=`
registers the tool `<tool>_bulk` (MCP-10).

An item is the route's request as its MCP tool takes it, URL fields and all;
`shared` holds body fields every item gets unless it sets its own. The body's
own shape is checked first (400: "items is required", "items must hold 1 to
100 entries", "unknown field: shared.x", "malformed request body"); then each
item, in order, gets `shared` under it, the route's own checks, and the
route's own handler. So an item is refused in the single route's words, its
audit entry and webhook are the single route's. `x-bulk-of` in api.json names
the route a bulk route repeats.

100 items (`apidoc.BulkMaxItems`) bounds the work. The generator refuses
`bulk=True` on a GET, a route with no `{id}`, one that writes its own reply or
reads its own body, and a tool with `call=`. Turn it on where people really do
change many at once (delete, restore, archive, move, label, disable), not
everywhere: every bulk route is another tool an agent has to read past. The code
is `server/apidoc/bulk.go`, `mcp.ForBulk` and the bulk parts of
`server/apidoc/routegen`; the tests are `server/routes/bulk_test.go` and
`bulk_mcp_test.go`.

## Webhooks

The rules are HOOK-1 to HOOK-17 in `../../webserver-spec/spec/08-background.md`.
The code is `server/webhooks/webhooks.go`, `server/models/webhook.go` and the
Webhooks routes. In Go:

- **Emitting** is `handlers.Webhooks.Emit( event , data )`, which writes one
  delivery row per endpoint that wants the event and returns (HOOK-6).
- **The events** are a fixed list in `server/models/webhook.go` (HOOK-3). To add
  one, append it to the list and emit it where the thing happens.
- **The secret** is sealed with the secret key on its own, the way a TOTP secret
  is (HOOK-2), and `models.RekeyRecord` carries it across a rotation and a
  restore.
- **The address check** (HOOK-12, HOOK-13) that counts is `net.Dialer.Control`,
  which runs after DNS with the address about to be dialled. The transport has no
  proxy, so `HTTP_PROXY` cannot route around it, and `CheckRedirect` stops
  redirects.
- **Per instance** (INST-9): the `webhooks` job sends each active instance's due
  deliveries, and one failing does not stop the others.

## File uploads

The rules are FILE-1 to FILE-32 in `../../webserver-spec/spec/06-files.md`: a
file arrives in pieces, each sealed under the file's own key, and is only ever
served as an attachment. The code is `server/models/file.go` (storage) and
`server/routes/files.go` (who may do what).

### A file arrives in pieces

FILE-1 to FILE-11 and FILE-26. The page's `files.js` never trusts its own count
of received pieces (FILE-8). The timeouts that bound a piece and a download are
in [deviations.md](deviations.md).

### Encryption: one key per file

FILE-12, FILE-13 and FILE-15. The sealed key field is in `rekeyFields` in
`server/models/two_factor.go`, so a rotation or a restore onto a new key rewrites
one field and no file data: neither `rotate-key` nor restore has any code for
files. Each piece is sealed with `ChaChaEncryptBound`.

### Who can reach what

FILE-16 to FILE-18 and FILE-27.

### On disk and cleaning up

FILE-14, FILE-22 and FILE-24. Delete is the usual
[soft delete](#soft-delete-and-restore). The `files` job is `sweepFiles` in
`server/jobs/files.go`, calling `models.SweepFiles`.

### Sending a file from a script

FILE-30.

## Why credentials are shaped `<id>.<secret>`

The shape, the sizes and the choice of hash (sha256 for random secrets, bcrypt
for the login link and for secrets a person chose) are AUTH-1 to AUTH-4 in
`../../webserver-spec/spec/03-auth.md`. In Go the id is the bolt key, so lookup is
one fetch, and comparisons go through `encryption.ConstantTimeEqual` (AUTH-4,
CRYPTO-7).

## Which crypto is used where, and why

The primitives and their parameters are CRYPTO-1 to CRYPTO-35 in
`../../webserver-spec/spec/07-crypto.md`. Everything lives in
`server/encryption/encryption.go`. Nothing else in the project imports a crypto
primitive directly -- that is what makes "how does this app handle secrets" a
one-file question.

| Primitive | Used for |
|---|---|
| `crypto/rand` | Every credential, key, and nonce |
| `bcrypt` | Hashing one-time login secrets, PINs, and password digests |
| `crypto/hmac` + `crypto/sha1` | TOTP codes (RFC 6238) |
| `chacha20poly1305` (XChaCha) | Session cookie payloads, values at rest, uploaded files |
| `sha256` + `crypto/subtle` | Session, API key, and invite link secret lookup, constant-time compare |
| `nacl/secretbox` | Available for authenticated blobs; unused by the base template |
| `curve25519` | Available for key exchange; unused by the base template |
| `kyber-k2so` | Available for post-quantum KEM; unused by the base template |

## At-rest encryption and the secret key tradeoff

The rules are DATA-26 to DATA-31 in `../../webserver-spec/spec/02-data-model.md`
and CRYPTO-9 to CRYPTO-12 in `07-crypto.md`; where `secret.key` sits for a
container and for a portable binary is CFG-43 in `09-config.md`
(`configuration.md` covers it in full). In Go, `server/db/db.go` seals and opens
in `encode`/`decode`, so models never think about it and no future model can
forget to. `config.Load` refuses to start with a malformed key, or a missing one
once a database exists (CRYPTO-11).

### What a sealed value is bound to

The subkeys and what each seals are CRYPTO-18 to CRYPTO-20; the binding of a
record to its bucket and key is DATA-26. `encryption.SubKey` derives them (the
same in both templates). `db.Rekey` reads a database sealed either way and writes
the new way, so rotating the key and restoring an old backup do the same
(DATA-30, CRYPTO-23).

## Default permission level for new features

A new route is open to anyone signed in unless its `@route(...)` says otherwise
(HTTP-3, HTTP-4): add `role=ADMIN` only when the user's request specifically
calls for it. A feature that needs to reference other users uses
`GET /api/team` (HTTP-29).

## Why auth is middleware, not a helper call

Protection comes from the route's declaration (HTTP-1, HTTP-2, HTTP-4). In Go,
`RequireLogin` and `RequireAdmin` are Fiber middleware, put in front of each
route by the route table (`server/routes/routes_generated.go`); the generator
derives each route's guards from its `@route(...)`. `LoadUser` runs on everything
and resolves the cookie at most once, so a handler and a middleware both asking
"who is this" do not cost two reads.

## CSRF

The token and the check are HTTP-8 and HTTP-9 in
`../../webserver-spec/spec/05-http.md`. `Api.post` in `static/js/api.js` attaches
the token automatically, so a new endpoint cannot forget it from the client side.

## Why the server holds so little app logic

The stated goal is that the server does auth, storage, and file serving --
not rendering pages or owning UI state:

- `server/static` serves whatever is in `static/`, unmodified except for gzip.
- `server/routes` exposes the minimum JSON API to make the auth model usable
  from a browser. How the admin panel looks lives in `static/js/`.

When adding features, put new server logic in new files under `server/routes/`
(one concern per file) and keep rendering in `static/`. The layout exists to
prevent a monolith; adding to the wrong file is how you get one anyway.

## Static asset caching policy

The rules are HTTP-22 to HTTP-24 in `../../webserver-spec/spec/05-http.md`, and
UI-49 and UI-51 in `10-frontend.md`. `server/static/static.go` implements them.
In Go:

- **A `304` is decided before gzipping.**
- **Path traversal is stopped two ways:** any request containing a `..` segment
  is rejected outright, and the resolved path is then confirmed to still be under
  the root. The second check is the real guarantee -- it verifies where the path
  landed rather than trying to blocklist how it got there. The first states the
  intent rather than leaving it as a property of the standard library.
- **A missing path is a 404,** whether or not it has an extension: see
  [Error pages](#error-pages).
- **The icon in every size, the web manifest and `/js/brand.js`** are made by
  `server/brand` from `app.name`, `app.accent` and `app.initials`, not served from
  `static/`; see [ui.md](ui.md#the-brand-one-color-and-a-monogram).

## Where state lives

OVR-5 and OVR-6 in `../../webserver-spec/spec/01-overview.md` hold the rules:
everything the app persists lives in one directory (`~/.config/<slug>/` by
default and `/app/data` in a container), everything it can be told lives in one
`config.yaml`, and nothing reads environment variables. With
[instances](#instances-closed-worlds-in-one-server) that directory holds
`control.db`, a directory per instance and the container-wide files beside them
(INST-1, INST-3).

That convention has its own reference: see `configuration.md`. Read it before
adding a setting or writing a file anywhere.

## Changing a stored record: migrations

The rules are DATA-24 and DATA-25 in `../../webserver-spec/spec/02-data-model.md`.
In Go the steps are the `migrations` list in `server/db/migrate.go`. The schema
version lives in its own `schema` bucket, unencrypted (DATA-31), and `db.Open`
runs whatever is missing, in order, before anything else sees the data. That
covers the server starting and `manage` opening the file with the server stopped,
so bolt's lock means nothing runs under a live server.

```go
var migrations = []Migration{
	{
		Name: "users: split name into first and last",
		Up: func( tx *Tx ) ( err error ) {
			err = tx.EachRecord( BucketUsers , func( key []byte , record map[string]any ) ( changed bool , each_err error ) {
				first , last , _ := strings.Cut( record[ "name" ].( string ) , " " )
				delete( record , "name" )
				record[ "first" ] , record[ "last" ] = first , last
				changed = true
				return
			} )
			return
		},
	},
}
```

`EachRecord` gives each record as generic JSON, because a migration has to keep
working after the Go struct has moved on: never use a model's struct in one.
`tx` also has the usual `Get`, `Put`, `Delete` and `ForEach`. A new database runs
none of the steps, so the structs must already describe the newest shape. To go
back to an older build, restore the `before-migration` copy (DATA-25). With
instances each database migrates on its own (INST-39).

## Live configuration

The rules are CFG-16 to CFG-37 in `../../webserver-spec/spec/09-config.md`. In Go
`config.yaml` changes under a running server -- the owner's Settings screen, a
hand edit, `config set` -- and every one of those goes through one function,
`config.Holder.Apply` (CFG-21). The watcher that notices hand edits is
`Holder.Poll` (CFG-19, CFG-20).

Anything that reads a setting per request reads `Holder.Get()` once per request
and uses that copy throughout, never a `Config` captured at startup (CFG-17).
That covers the guard (cookie lifetime and the Secure flag, whether API keys are
believed), the handlers, the rate limiter, the security headers, `/mcp`
(always routed, answering 404 while switched off), the control socket's
operations, and the activity log's settings. What is built once -- the
listener, the database, the control socket, fiber's proxy and body-limit
config -- reads `Holder.Boot()`, and its keys are tagged `[restart]` in
`defaults.yaml`. `liveConfig` copies the boot `Config` and overwrites only the
`[live]` fields (CFG-16).

## Where assets come from: disk or embedded

OPS-22 in `../../webserver-spec/spec/11-ops.md` is the rule: the binary needs
nothing beside it, and a `static/` directory or an app-dir `language.yaml` wins
over the compiled-in copy.
`server/assets.Resolve` decides, at startup, whether the frontend is read from
disk or from the copy compiled into the binary by `main.go`'s `go:embed` lines. Disk wins when
it is present; embedded is the fallback. It logs which it chose:

```
[assets] static=disk /srv/app/static language=embedded
```

That one line answers "why isn't my edit showing up" faster than any amount of
debugging, which is why it is printed on every start.

The rule is *disk wins* rather than a flag or a build tag, because the two
situations it distinguishes are never ambiguous in practice:

- A source checkout has `./static` next to the binary, and someone is editing
  it. Reading from disk is what makes the always-revalidate serving policy useful --
  edit, refresh, done (and `server/livereload` shows the save without the refresh).
- A binary copied somewhere on its own has no `./static`, so it uses what is
  inside it. This is what `build.sh` produces.

A useful third case falls out of treating the static tree and the language
file independently: dropping a `language.yaml` next to a shipped binary
rewords the UI without rebuilding anything, while the frontend stays
embedded. That is the supported way to translate or soften a deployment's copy
without a Go toolchain.

The disk case opens `./static` with `os.OpenRoot` and serves `root.FS()`
rather than raw file paths, so both sources are the same `fs.FS` interface and
`server/static` has exactly one code path. `fs.ValidPath` refuses `..`
elements for free, independently of the explicit check in the handler.

It is `os.Root` and not `os.DirFS` on purpose. `os.DirFS` follows symlinks
wherever they point -- its documentation says so -- so a link in `static/` to
`../config/secret.key` would serve the secret key to any visitor. An `os.Root`
refuses to resolve anything, symlinks included, that lands outside the
directory. Two consequences: a symlink that stays inside `static/` still
works, and the root holds the directory open for the life of the process, so
replacing `static/` wholesale (as opposed to the files in it) is only seen
after a restart. Static content should still be writable only by whoever
deploys the app -- the confinement is a backstop, not a licence to let
untrusted users write there.

### The single binary is also the CLI

`main.go` dispatches `manage`, `config`, `health` and `version` subcommands
before starting the server (CLI-8). The commands themselves live in
`server/manage`, and the container image runs the same binary (`docker exec
<name> /app/server manage ...`) -- one implementation, one entry point, no drift.

## The control socket

The rules are CLI-15 to CLI-21 in `../../webserver-spec/spec/11-ops.md`; why Go
needs the socket at all is in [deviations.md](deviations.md). The code is
`server/control`. A unix socket path is capped by the kernel, so
`control.Listen` checks the length first (CLI-16): the kernel's own error is a
bare "invalid argument".

With [instances](#instances-closed-worlds-in-one-server) the socket also carries
`restore-instance` (INST-38).

### Why the container's socket is on tmpfs

CLI-18 holds the rule. The image pins the socket to `/tmp/control` on the
container's tmpfs (`server/config/layout_container.go`) because the data
directory is normally shared from the host, and such a mount may be unable to
hold a socket: colima's refuses the bind with "operation not permitted".
`control.Listen` makes `/tmp/control` mode 0700 and refuses to start unless it is
a real directory, owned by this user, that nobody else can enter (CLI-16).

### Adding an operation

Add the endpoint in `server/control/control.go` and the matching method in
`client.go`. If a CLI command needs it, add it to the `backend` interface in
`server/manage/manage.go`; the compiler then requires both the socket
implementation and the direct-database one, which is what stops the two routes
from drifting apart.

## Known limits

The language-neutral limits (HTTPS and bearer credentials, rate-limit budgets,
backups, webhooks, logs and so on) are listed under "Known limits" in
`../../webserver-spec/spec/01-overview.md`; state them to the user rather than
letting them be discovered in production. Limits of this stack: [deviations.md](deviations.md).
