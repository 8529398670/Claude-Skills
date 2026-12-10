# Plan: Instances (isolated tenants) in the webserver skills

Written 2026-12-09 from scratch, then revised in a second security pass.
`PLAN-user-groups.md` and `PROMPT-user-groups.md` are discarded.

**The spec is authoritative.** Some details changed during the Go build, and
`webserver-spec/spec/14-instances.md` records how they ended up:
- The iid is 12 characters (9 bytes).
- The cookie seals the whole three-part credential.
- The owner seat is made with each instance.
- The control allowlist is INST-8.
- Overrides only switch things off; there is no `override_loosens` code and
  no per-instance two-factor requirement yet.
- An instance with passwords off answers the sign-in page like an unknown one.

## Progress (Go template)

Done, tested on all features and on none:
- Storage, registry, keys and binding.
- The move from a single database.
- Jobs and webhooks per scope.
- Backups (format 2) and rotation.
- The control CLI with `--instance`.
- Owner Instances routes, including the enter and back hand-off.
- Limits (accounts 409, storage 413, requests per minute 429).
- Sign-in overrides.
- Isolation, hand-off and uniform-answer tests.
- Appointing instance admins (role route and `/admins`), and INST-29
  delegation: password access, key minting, reading the instance's own log.
- `GET /api/owner/storage`; `/api/admin/storage` as `{used_bytes, quota_bytes}`.
- A log per instance (`instances/<iid>/logs/`), with live streams per scope.
- One-instance export (`instance.key` only on request, never `secret.key`).
- `/api/me` scope and instance (name for the seat only), contract 4.
- The frontend: the Instances screen, Back to Instances, instance admin roles
  and the ladder on the Users screen, Logs for instance admins. Checked in
  the browser at desktop and 375px.

- Restoring one instance (INST-38): `manage restore-instance`, through the
  control socket while serving, with the offline swap; 503
  `instance_offline` for that instance's credentials meanwhile.
- The isolation walk over every route in api.json and every tool in
  mcp.json (`routes/instances_isolation_test.go`), and the ladder matrix
  (`routes/instance_ladder_test.go`). They found and fixed: an instance admin
  could not rename an admin (rename now follows the ladder), the seat's
  reissue-login answered 500 instead of 409 `owner_seat`, and
  `POST /api/owner/control` answered 500 with no control owner.

The Go side is complete.

## Progress (Python template)

Done, tested on all features and on none (each changed test file run on its
own, not the whole suite):
- Everything in the Go list above, with byte-identical formats: generated
  api.json, mcp.json, api.md and mcp.md match Go's.
- No control socket: `manage` opens the files itself. The server reads the
  registry row from control.db on every acquire, and a shared/exclusive flock
  per instance (`instance.lock`) coordinates `restore-instance` with a running
  server. To be noted in the spec's implementation notes with the docs.
- Ports of the Go instances, isolation walk, ladder, instance admin and owner
  instances tests; `route_support.py` rebuilt for control.db plus instances.
- Found and fixed along the way: signing in did not end the previous session
  in its own scope (the hand-off left the control session alive); the invite
  join's webhook call lacked the store; `RequireAPIKey` was fenced
  `mcp|metrics` instead of `api_keys`, leaving key-only routes unguarded in a
  project without MCP or metrics; `contract_check.sh` (both templates) took
  an instance admin for an ordinary account.

## Progress (both: control keys, INST-33)

Done in Go and Python, with tests: an admin key of a service account in
control.db (Connect from the owner's control session) may list and create
instances (`Guard.RequireOwnerOrControlKey`); create then also answers
`portal_key`, a key for a same-named service account inside the new
instance, expiring with the calling key. Everything else on the Instances
screen stays the owner's session's and answers the key 404. Connect in
control, and a second instance made by a key, wait for the control owner's
two-factor (INST-23). Spec INST-23 and INST-33 reworded to match.

## Progress (docs)

Done: spec 05-http and 10-frontend name the instance routes, roles and
screen (`webserver-spec/tests` passes); spec implementation notes carry
Python's no-socket restore; both skills' references (architecture, frontend,
configuration), both UPGRADING.md `instances` entries, `webserver-upgrade`
(contract 4), and both SKILL.md files with portal contract v4.

Done since: the Instances screen shows how many legacy credentials were used
in the last 30 days (`legacy_used_30d`, `meta.legacy_uses`, INST-16), and the
seat's Account page leaves out the Password, PIN, two-factor and own-link
cards (`App.isSeat`).

Still open:
- ProjectPortal's own side of contract v4 is under way in that project
  (2026-12-10): the portal takes `instances` itself. Each group is a portal
  instance with a matching instance in every app, made through control keys.
  It needs two template changes first, plus a test fix: see
  `ProjectPortal/PROMPT-portal-contract-v4.md`
  (`instance_admin_sign_in`, `owner_sign_in` on for control-made accounts,
  the parity walk's control-key routes).

Then: Rook, only when she says go.

## Context

One container runs one app (Rook, TodoBoard, ...). The owner wants to host several
**instances** of that app inside it. Each has its own Instance Admin and their
people. An instance cannot learn that another one exists: no list, URL, error,
username clash or shared counter may reveal it. The owner sits above all of them
and sees and manages everything.

Roles, top down:

- **Owner**: one per container.
- **Instance Admin**: one or more per instance, appointed only by the owner.
- **Admin**, **User**, **Viewer**: today's roles, inside one instance.

Decisions she made: the instance comes from the credential, never the URL;
accounts are separate per instance; only the owner appoints Instance Admins; the
name is "Instance".

**Threat model change.** Today every admin is someone the owner trusts.
Instance Admins can be outsiders (a club, a client). So any power that reaches
outside an instance is container-level (owner only). That covers outbound HTTP
(webhooks), disk-wide figures, config, backups, logs from other instances, and
the portal. The work does not just move today's owner powers down a level: each
one is sorted below.

## 1. Storage: one database per instance

Isolation comes from the layout, not from filters added to queries.

```
<app_dir>/
  control.db             owner account + credentials, instance registry,
                         portal service account, control activity
  instances/<iid>/
    app.db               today's database and schema, one per instance
    storage/             that instance's files
    logs/                that instance's activity log
  secret.key  config.yaml  backups/  logs/ (control log)
```

- **One database per request.** A request handles exactly one instance's
  `Store`.
  - The global handle is removed outright. In Go that is the `Handlers.Store`
    field; in Python, `app.state.store`. A missed call site then fails to
    compile (Go) or raises (Python) instead of reading the wrong database.
  - Handlers use `db.StoreFrom(c)` / `get_store(request)`. These answer 500 if
    no instance is bound, and never fall back to another database.
  - App data (Rook games, TodoBoard boards) is scoped with no per-query rule
    to forget.
- **Per-instance keys.**
  - Subkeys are `SubKey("instance:" + iid + ":" + purpose)` for db, files,
    totp and webhooks. Since `iid` is fixed length with no `:`, the label is
    unambiguous.
  - A record, file key or TOTP secret moved into another instance's file
    fails to decrypt. A handle mix-up fails closed.
- **The instance id.** `iid` is 10 random base64url characters (60 bits).
  It is never sequential, so it can't be counted or guessed. Users of an
  instance see only their own `iid` (it is in their keys and links).
- **Ids inside an instance.** Record ids (user 5, game 12) are per-database
  sequences, so the same number exists in many instances. That is safe,
  because an id is only ever read through its own instance's `Store`.
- **The registry.** Each `control.db` entry has `iid`, `name`, `status`
  (active, archived, offline), `created_at`, `archived_at`, `limits`,
  `auth_overrides` and `schema_version`. The server keeps it in memory.
- **Instance databases are opened lazily** and closed when idle, under a cap
  set by `instances.max_open`. A slow first open doesn't reveal anything
  useful, because ids can't be guessed.

## 2. Resolving the instance from the credential

A credential with three parts, `<iid>.<id>.<secret>`, is distinct from today's
two-part `<id>.<secret>`.

| Credential | New form |
|---|---|
| API key | `Bearer <iid>.<id>.<secret>`, or `Bearer c.<id>.<secret>` for a control key |
| Login link | `/login/<iid>.<id>.<secret>` |
| Invite link | `/join/<iid>.<id>.<secret>` |
| Session cookie | Already sealed, so the `iid` (or `c` for control) goes **inside** it. One browser is signed into one instance at a time. |

- **The choke point.** `Guard.LoadUser` / `resolveSession` / `resolveAPIKey`
  (Go `server/security/security.go`) and `resolve_actor` (Python
  `app/core/security.py`) work in this order:
  1. Parse the credential.
  2. Look the `iid` up in the in-memory registry.
  3. Open that instance's `Store` and resolve the account there.
  4. Bind both to the request.
- **Failures look alike.** An unknown `iid`, an archived instance and a wrong
  secret all give the same 401 with the same body.
  - The same hash work still runs: a dummy sha256 or bcrypt compare, matching
    the credential type.
  - So a holder of a stale link can't tell "archived" from "revoked".
- **No credential.**
  - The request has no instance. Public routes (health, language, sign-in and
    join pages) need none.
  - Every other route answers 401. Control-only routes reached with an
    instance credential answer 404.
- **Password sign-in.**
  - Usernames are unique per instance only.
  - The Instance Admin hands out the instance's sign-in address `/i/<iid>`.
    It sets a non-secret `instance_hint` cookie and shows the normal form.
  - `GET /api/login/options` returns that instance's salt. For an unknown
    `iid` it returns a deterministic fake salt (`HMAC(secret, "fake-salt:"+iid)`)
    and the same flags.
  - Sign-in then fails exactly like a wrong password, so the form never
    confirms that an instance exists.
  - Owner password sign-in goes to `control.db` through `/i/c`.
- **Credentials from before instances** (two parts).
  - They are accepted only when `instances.legacy_credentials` is on, which
    the migration sets. They are looked up in `control.db`, then in **the
    migrated instance only**, never in a newer one.
  - The owner console shows how many are still in use, with a button that
    turns legacy credentials off.
  - Every credential issued from now on has three parts.

## 3. The owner

- **Where the owner lives.** The owner account lives in `control.db`, with
  its sessions, keys, 2FA and password.
- **Two-factor.** A second instance can't be created until the owner has 2FA
  on (`instances.owner_two_factor_required`, default true). The owner's
  session reaches everything.
- **Entering an instance.**
  - The owner's control session holds a *current instance*, switched from the
    owner console.
  - Inside an instance the owner acts as the **owner seat**: a user row of
    `kind: "owner"`, made when the owner first enters.
  - The seat has **no credentials of its own**: no sessions, keys, links,
    password or 2FA. It is reachable only through the owner's control session
    or keys.
  - It shows as "Owner", nobody in the instance can act on it, and it
    outranks Instance Admin.
- **Owner keys.** By default, an owner key is bound to one instance and
  carries that `iid`.
  - A **control key** (`c.` prefix) can only be made from the owner's signed-in
    session, with 2FA. It acts on control routes. It may name one instance per
    request with the header `Instance: <iid>`.
  - That header is honoured **only** on control keys. On any other credential
    it answers 404.
- **The owner console** (control routes, owner only, `/api/owner/instances*`):
  - List instances: name, status, account count, storage used, last activity.
  - Create an instance; the reply includes a login link for its first
    Instance Admin.
  - Rename an instance. Appoint or remove an Instance Admin. List an
    instance's accounts.
  - Archive an instance: every credential gets 401 at once. The owner can
    restore it for `instances.purge_after_days` (30). Housekeeping then deletes
    the directory. Backups still hold it until they rotate out, and the purge
    screen says so.
  - Set limits: maximum accounts, storage quota, request budget per minute.
  - Set auth overrides, where an instance can only tighten what `config.yaml`
    allows. For example, passwords off for this instance, or 2FA required.
  - Export or restore one instance (see section 6).

## 4. Roles and powers inside an instance

**The ladder** (`mayActOnTx` / `may_act_on_tx`). Today's rules, with "the
owner" inside an instance now read as "an Instance Admin, or the owner seat":

- Nobody acts on the owner seat.
- Only the owner (from control) creates, removes, demotes, disables or resets
  an Instance Admin. Instance Admins can't act on each other.
- Instance Admins act on Admins and below. Only they demote an Admin.
- Admins act on Users and Viewers, and may promote a User to Admin (today's
  AUTH-27). Becoming an Admin still ends sessions (AUTH-28).
- `RoleRank` becomes viewer < user < admin < instance_admin; the owner seat is
  above. `ValidRole` accepts `instance_admin` only on the owner's routes.

**Today's owner-only powers, sorted:**

| Power | Goes to |
|---|---|
| Users, roles, expiry, password access per user, 2FA reset | Instance Admin (with the ladder) |
| Key minting for others (`may_mint_keys`), invite link settings, theme defaults | Instance Admin |
| Webhooks (outbound HTTP) | Owner only, set per instance from control |
| `config.yaml` / Settings screen, backups, restore, transfer-owner | Owner only (container) |
| Portal connect / owner sign-in for the portal | Owner only (container) |
| `GET /api/admin/storage` | Instance Admin sees only their instance's usage against its quota. Disk free/total is owner only. |
| Activity log | Instance Admin: their instance's log. Owner: all, plus the control log. |

Service accounts are container-level only (the portal). Instances can't create
them in this version.

## 5. Everything else that becomes per instance

- **Jobs.**
  - The job function signature gains the `Store`.
  - The registry runs housekeeping and webhook delivery once per active
    instance, keeping `last_started` per instance.
  - A panic or error in one instance's run is caught and logged, and the
    others still run.
  - App jobs register the same way.
- **Rate limits.**
  - Per-IP limits stay container-wide.
  - Guessing guards are keyed by `iid` plus name or id.
  - Each instance's request budget stops it from starving the others.
- **Quotas.** The per-user file quota stays, and the instance storage cap is
  checked in the same transaction.
- **Migrations.** Each `app.db` migrates on its own, with today's
  pre-migration copy and steps. `control.db` has its own short list.
- **The `manage` CLI and control socket.** Commands that touch accounts take
  `--instance <iid>`. Without it they refuse, unless only one instance exists.
- **In-memory state in apps.** Rook's game hubs, websocket rooms and caches
  are keyed by `iid`. This goes on the app checklist, and the isolation test
  catches misses.

## 6. Backups, export, restore

- **Container backup.** `control.db` plus every instance directory, with
  today's manifest and an `instances` list.
- **One instance.**
  - Export makes a `.tar.gz` of `instances/<iid>/`, a manifest with
    `instance: iid`, and the registry row. It is sealed with that instance's
    subkeys, so only this container can open it, unless the owner includes
    the key, as with backups today.
  - Restore puts only that instance offline (its credentials answer 503 while
    it runs) and leaves the others serving.

## 7. Moving existing apps (one-way, automatic)

This runs on the first start of the new build, before serving. It is also
available as `manage migrate-instances [--dry-run]`.

1. Make the usual pre-migration copy (`app.db`, `storage/`).
2. Create `instances/<new iid>/` and move `app.db` and `storage/` into it.
   - Records are re-sealed under the instance subkeys.
   - Files are re-sealed by sealing only their per-file key again
     (`files.key`); the bytes don't change.
   - TOTP secrets and webhook secrets are re-sealed.
3. Old logs stay in `<app_dir>/logs` as the control log, readable only by the
   owner.
4. Create `control.db`. Move the owner's sessions, keys, 2FA and password
   there, and the portal service account with its keys.
   - The owner's old user row becomes the owner seat, keeping its id, so the
     owner's own app data stays theirs.
   - The owner's old keys become control keys bound to the migrated instance.
5. Every other account stays as it is. Nobody becomes an Instance Admin
   automatically.
6. Turn `instances.legacy_credentials` on, so old keys, links and sessions keep
   working.

No per-app shell script is needed. An app with state outside `app.db` gets a
step in its own `UPGRADING.md`.

## 8. Portal contract v4

- `/api/me` reports `contract: 4` and capability `instances`, plus either
  `instance: {id, name, role}` or `scope: "control"`.
- The portal holds a control key (a service account in control) that lists
  and creates instances; creating one also answers `portal_key`, a key for a
  service account inside the new instance, which the portal uses for
  everything there. There is no `Instance:` header (as built; INST-33).
- Join and Open take an `instance` id.
- The same text goes in both `SKILL.md` "Portal contract" sections and in
  `ProjectPortal/CROSS_PROJECT.md`. The portal's own changes are a separate
  plan.

## Order of work

Everything goes on `master`, with no branches. Commits are left to
`gitPushUpdate.sh`.

Opus does steps 1 to 4. Sonnet subagents then do the mechanical `StoreFrom` swap
and the Python twin, and I review their diffs and tests.

1. **Spec first.**
   - Add `webserver-spec/spec/14-instances.md`, with rules `INST-n` for every
     rule above.
   - Update `02-data-model`, `03-auth` (AUTH-25 to 30), `04-api-keys-mcp`,
     `06-files`, `07-crypto`, `08-background`, `09-config`
     (`instances.*` keys), `11-ops`, `12-structure` and `13-conformance`.
   - Delete `PLAN-user-groups.md`, `PROMPT-user-groups.md` and the on-hold
     memory note.
2. **Go core.** In `go-webserver/assets/template`:
   - `control.db` and the registry.
   - Per-instance subkeys (`server/encryption`).
   - `StoreFrom`, with the global handle removed.
   - Credential parse and resolve (`server/security`).
   - The owner seat and the ladder (`server/models/owner.go`, `user.go`).
   - Jobs per instance.
   - The migration.
3. **Go routes and screens.**
   - The owner Instances screen and the owner's instance switcher.
   - `/i/<iid>` sign-in.
   - The owner routes split as in the section 4 table.
   - `language.yaml` keys `instances.*`.
   - `config/api.json` and `config/mcp.json`.
4. **Go tests** (below).
5. **Python twin** of steps 2 to 4 in `python-webserver/assets/template`.
   Formats, labels and codes are byte-identical to Go.
6. **Docs.**
   - `SKILL.md` in both skills, plus `references/architecture.md` and
     `references/frontend.md`.
   - Both `UPGRADING.md` files get an `instances` step and an app checklist:
     `StoreFrom` everywhere, jobs that take the `Store`, in-memory state keyed
     by `iid`, and any owner-only app routes sorted by the section 4 table.
   - `webserver-upgrade/SKILL.md`, so `status` shows contract 4.
7. **Adopt in Rook**, only after she says go.

## Verification

- **Isolation test, in both suites.**
  - Fixture: instances A and B, each with an Instance Admin, an admin, a
    user, keys, links, a file, a webhook and app records. Every record in B
    carries a unique canary string.
  - The test walks every route in `api.json` and every tool in `mcp.json`,
    with each of A's credentials. It tries ids 1 to N in every id slot.
  - It asserts:
    - No response from A ever contains a B canary.
    - B's database and files are byte-identical afterwards.
    - A credential with its `iid` swapped to B's gets 401.
    - The `Instance:` header from any non-control credential gets 404.
    - Every response for an unknown `iid` (sign-in options, login, join) has
      the same status and shape as for a real one.
  - New routes are covered automatically.
- **Crypto test.** A record, file key or TOTP secret copied from B's file
  into A's fails to open.
- **Ladder matrix.** Owner, owner seat, Instance Admin, admin and user,
  against every account action. Instance Admins get 404 on all
  `/api/owner/*`, on webhooks and on disk figures.
- **Migration test.**
  - A fixture database at the current version migrates.
  - Old keys, links and sessions still work while legacy credentials are on,
    and get 401 once it is off.
  - The owner's app data now belongs to the owner seat.
  - A dry run changes nothing.
- **Test runs.** Quick, targeted runs while building. Ask before any long
  full suite.
- **In the browser.**
  - Scaffold a throwaway app from each template and create two instances.
  - In the browser pane, at 375px and at desktop width, check that each
    Instance Admin sees only their own instance and the owner sees both.
- **Upgrade dry run.** `webserver-upgrade` against a copy of an existing app.

## Risks she should know

- **One root key.** A single `secret.key` roots every subkey. Whoever takes
  the container takes every instance. That is accepted: this design isolates
  instances inside the app, not at the operating-system level.
- **One origin.** All instances share one origin and one codebase.
  - An XSS bug would act inside the victim's own session, which belongs to
    one instance, and cookies stay HttpOnly.
  - But a bug like that is shared by every instance.
- **The portal's key is now owner-level.** It reaches all instances, as it
  reaches the whole app today. Revoking it still cuts it off at once.
- **Legacy credentials** are a second lookup path until she turns them off.
  They work only for the migrated instance, and the console shows when
  they're unused.
