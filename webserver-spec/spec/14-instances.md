# 14. Instances

## Purpose

One server can host several **instances** of the same app. Each instance is a
closed world, with its own accounts, data, files and activity log, and nothing
in it can tell that any other instance exists. Above every instance sits the
container's one **owner**, who sees and manages all of them.

Roles, from the top:

| Role | Where | Appointed by |
|---|---|---|
| owner | the container: `control.db`, plus a seat in each instance | `manage transfer-owner` only |
| `instance_admin` | one instance | the owner only |
| `admin`, `user`, `viewer` | one instance | as today (`03-auth.md`) |

Instances are always on. A server with one instance looks and behaves as the
server did before instances. The only addition is the owner's Instances
screen.

## Rules

### Layout

- **INST-1** Each instance MUST have its own database file, file storage and
  activity log, under `<app dir>/instances/<iid>/`: `app.db`, `storage/` and
  `logs/`.
- **INST-2** An instance database has the same buckets and schema as the
  single database had before instances. App code and app buckets do not
  change shape.
- **INST-3** Container-wide state lives in `<app dir>/control.db`. It has the
  same buckets as an instance database, plus `instances` (the registry). It
  holds only the owner, the control service accounts (the portal, INST-33),
  their credentials, and the registry. `config.yaml`, `secret.key`,
  `backups/` and `language.yaml` stay container-wide. The control activity
  log is `<app dir>/logs/`.
- **INST-4** An instance id (`iid`) is 12 base64url characters, from 9 random
  bytes (`[A-Za-z0-9_-]{12}`, 72 bits). It MUST
  NOT be sequential, derived from a name, or reused (a deleted instance keeps
  its registry row, so its id stays taken). The single letter `c` is
  reserved for control.
- **INST-5** Record ids inside an instance come from that database's own
  sequences. The same id existing in two instances is expected, and safe,
  because no code path reads an id through any database but the request's
  own (INST-7).

### One scope per request

- **INST-6** A request belongs to at most one **scope**: an `iid`, or `c` for
  control. It is chosen only by the request's credential (INST-11 to
  INST-16), never by the URL path, a query parameter, a header or the body.
- **INST-7** Handlers MUST read the database only through the request's
  bound `Store`: Go `security.StoreFrom(c)`, Python `get_store(request)`.
  There is no server-wide `Store` that a handler can reach. A public route
  that takes a credential in its body (sign-in, join) binds the `Store` from
  that credential before it reads anything. Asking for the `Store` on a
  request with nothing bound is a programming error: it answers 500, logs,
  and never falls back to any database.
- **INST-8** Control scope reaches only an explicit list of routes:
  - `/api/me`, `/api/logout`, `/api/language`, `/api/health`
  - the caller's own account, sessions, keys, password and two-factor
    (`/api/account/*`, `/api/bulk/account/*`, `/api/keys*`)
  - sign-in (`/api/login*`, `/api/join/*`), `/api/ready`, the API and MCP
    references, `/api/logs/events`, and `/api/live` (live reload of the
    frontend's own files, which holds no data)
  - `/api/changes`, so the owner's screens hear of changes: a control session
    hears only what is published for control (the `jobs` topic is), never an
    instance's topics
  - `/metrics`, for a control API key: its numbers are the container's
  - `/api/owner/*`, including the container-level screens of INST-28
  - the page shell and static files

  Every other route answers 404 `not_found` to a control credential. The
  list is deny-by-default: a route an app adds is unreachable from control
  until it is listed.
- **INST-9** Background work that touches instance data (housekeeping,
  webhook delivery, app jobs) MUST run once per active instance, with that
  instance's `Store` passed in. A failure or panic in one instance's run is
  caught and logged, and MUST NOT stop the others. Control has its own
  housekeeping run (expired sessions, tokens, keys). The job registry's own
  records (JOB-3) live in `control.db`. Webhooks are per instance: endpoints
  and deliveries are in the instance's own database, with their secrets sealed
  under its root key (INST-11). Managing them is the owner's, as the seat
  (INST-28).
- **INST-10** In-memory state that holds instance data (caches, live-update
  hubs, websocket rooms, guess limiters) MUST be keyed by scope. Per-IP rate
  limits stay container-wide.

### Keys

- **INST-11** Each instance has its own **root key**,
  `SubKey(secret.key, "instance:" + iid)` (CRYPTO-19), which is a valid key in
  its own right. Everything of that instance that the single database sealed
  with `secret.key` (`db`, `files`, `totp`, `webhooks`, `logs`) derives its
  subkeys from the root instead, by the same CRYPTO-19 rule. `control.db`,
  the control log and the session cookie use `secret.key` itself, exactly as
  the single database did. A record,
  sealed field or file key copied from one instance's database into another's
  MUST fail to open.

### Credentials

- **INST-12** Every credential issued since instances exist has three parts,
  `<scope>.<id>.<secret>`. The `id` and `secret` parts keep their sizes from
  AUTH-2 and the API key section.
- **INST-13** The session cookie carries the scope *inside* the sealed value,
  as the whole three-part credential `<scope>.<id>.<secret>`, never beside
  it. A browser is signed into one
  scope at a time. Signing in to another scope ends the current session
  (AUTH-10).
- **INST-14** Resolution, for any credential:
  1. Parse the shape. A two-part credential goes to INST-16.
  2. Look the scope up in the in-memory registry. Only `c`, or an `active`
     instance, continues.
  3. Resolve the `id` and `secret` in that scope's database only.
  4. Bind the scope, its `Store`, and the account to the request.
- **INST-15** An unknown scope, an archived instance and a wrong secret MUST
  give the same answer (status, body and `code`) as any other failed lookup
  (AUTH-5). They MUST also cost the same hash work: a dummy sha256 compare for
  sha256 credentials, and a dummy bcrypt compare for login links.
- **INST-16** Two-part credentials (from before instances) resolve only in
  the one instance named by `meta.legacy_instance` in `control.db`, and only
  while `meta.legacy_credentials` there is true. That is a stored value, not
  a config key: the migration turns it on (INST-40), and afterwards it can
  only be turned off. The owner's Instances screen shows how many legacy
  credentials were used in the last 30 days, and offers to turn them off.
  Each accepted legacy session, key or link counts once in that window,
  however often it was used (`meta.legacy_uses`, one day per credential).
  Ending legacy credentials clears the count.

### Password sign-in

- **INST-17** Usernames are unique within one scope only.
- **INST-18** `GET /i/{scope}` serves the sign-in page and sets a cookie
  `instance_hint` holding `scope`: not secret, `HttpOnly`, `SameSite=Strict`,
  `Path=/`. It answers the same whether or not the scope exists. `/i/c` is
  the owner's sign-in.
- **INST-19** `GET /api/login/options` reads `instance_hint`:
  - For a live scope, it returns that scope's salt and flags (INST-32).
  - For an unknown scope, or one whose owner switched passwords off
    (INST-32), it returns a stand-in salt,
    `HMAC-SHA256(SubKey("fake-salt"), scope)`, encoded like a real one, and
    the container-wide flags. Password sign-in then fails exactly like a
    wrong password. An instance without passwords therefore looks like one
    that does not exist; its form shows and never works.
  - With no hint, it uses the only instance when there is exactly one, and
    otherwise answers like an unknown scope.

### The owner

- **INST-20** The owner is the account marked by `meta.owner_user_id` in
  `control.db`. Its password, two-factor and recovery codes live there.
- **INST-21** Every instance has one **owner seat**: a user record of
  `kind: "owner"`, role `admin`, marked by that instance's
  `meta.owner_user_id`. It is created with the instance. The seat is the
  owner inside that instance, so every rule that names "the owner" inside an
  instance (AUTH-25 to AUTH-30, RequireOwner) means the seat.
  - The seat MAY hold sessions and API keys.
  - It MUST NOT hold a password, a PIN or two-factor. Those routes refuse with
    409 `owner_seat`, and so does a login link it asks for itself. The
    Account page does not offer the seat any of them.
  - Login links for the seat come only from control (INST-22), or from the
    portal's `owner_sign_in` (`04-api-keys-mcp.md`), which the owner turns on
    per instance.
  - Nothing in an instance acts on its seat (AUTH-26).
- **INST-22** Moving between scopes is a hand-off.
  - `POST /api/owner/instances/{iid}/enter` takes a control session (not a
    key, not key-born). It makes a one-use, 60-second login link for that
    instance's seat, and the page follows it. That replaces the cookie, and
    the control session ends.
  - `POST /api/owner/control` takes the seat's session (not a key, not
    key-born). It does the same in the other direction, with a link for the
    control owner.
  - Both are logged in both scopes.
- **INST-23** With `instances.owner_two_factor_required` (default true), the
  owner cannot create a second instance, or connect ProjectPortal in control
  (which makes a control key, INST-33), until two-factor sign-in is on for
  the control owner. A second instance made by a control key is held to the
  same test: the control owner's two-factor, not the key's account's.
- **INST-24** `manage transfer-owner --user-id N` acts on `control.db`. The
  seats don't change: they stand for whoever is the owner.

### Roles inside an instance

- **INST-25** Role ranks: `viewer` 1 < `user` 2 < `admin` 3 <
  `instance_admin` 4. The seat is an `admin` by role, and above everyone by
  the owner rule. A key's role is still capped by its account's role
  (`LowerRole`). A key never carries `instance_admin`: the highest role a
  key can name is `admin`, which an `instance_admin` key gets as its
  account's narrowing.
- **INST-26** The ladder (AUTH-26 inside an instance), checked in the
  change's own transaction:
  - Nobody acts on the seat.
  - Only the seat acts on an `instance_admin`: creating one, promoting to it,
    demoting, disabling, revoking, resetting two-factor, deleting. An
    `instance_admin` never acts on another `instance_admin`.
  - One exception (capability `instance_admin_sign_in`): the service account
    a control key made in this instance (`made_by_control`, INST-33) may
    `POST /api/admin/users/{id}/reissue-login` for an `instance_admin`, so the
    portal can open the app for a group's admin more than once. It may do
    nothing else to an `instance_admin` (403 `owner_required`), and no other
    admin or service account gets it. The entry is logged with the usual
    actor fields. `/api/me` lists `instance_admin_sign_in` while API keys and
    `auth.portal` are on.
  - An `instance_admin` acts on `admin` and below.
  - An `admin` acts on `user` and `viewer`, and MAY promote a `user` to
    `admin` (AUTH-27).
  - Only an `instance_admin` or the seat acts on an `admin`, demoting
    included.
- **INST-27** `instance_admin` is granted and removed only through the role
  route (`POST /api/admin/users/{user_id}/role`) by the seat, or through
  `POST /api/owner/instances/{iid}/admins` from control. Any other caller
  that names it gets 403 `owner_required`.
- **INST-28** Powers that reach outside an instance are container-level.
  They belong to the owner's own session only, in control or as the seat:
  - `config.yaml` and the Settings screen
  - backups and restore, and transfer-owner
  - webhooks (outbound HTTP)
  - the portal connection
  - disk-wide figures, the registry, and other instances' logs

  An `instance_admin` gets the same 404 an unknown route gets.
- **INST-29** Powers that were the owner's and stay inside one instance go to
  `instance_admin` as well as the seat:
  - acting on admins (INST-26)
  - per-account password access
  - letting an own key mint keys for others (`may_mint_keys`)
  - invite link settings
  - theme defaults
  - reading this instance's activity log, which is its own
    (`instances/<iid>/logs/`, sealed under its root key): its days, search,
    download, live stream and names for addresses. Its live stream is its
    own too, so no count, size or nudge crosses instances. The log settings
    in `GET /api/owner/logs/days` are null for an `instance_admin`; deleting
    a day and pruning stay the owner's. The owner reads the log of the scope
    they are in: the control log in control, the instance's as the seat.
- **INST-30** `GET /api/admin/storage` answers `{used_bytes, quota_bytes}`:
  this instance's bytes and its storage limit, 0 when it has none. Disk free
  and total are in `GET /api/owner/storage` only.

### The registry and the owner's Instances screen

- **INST-31** A registry row is `{iid, name, status, created_at, archived_at,
  limits, auth_overrides}`. `status` is `active`, `archived`, `offline` (being
  restored, INST-38) or `purged` (its files are gone, INST-34). The registry
  is loaded into memory at start. It is changed only by a
  `control.db` transaction, followed by an in-memory swap.
- **INST-32** Limits and overrides:
  - `limits` are `max_accounts`, `storage_bytes` and `requests_per_minute`.
    Zero means the container default (`instances.default_*`).
  - An account past `max_accounts` answers 409 `instance_full`. An upload past
    `storage_bytes` answers 413 `instance_quota`. A request past
    `requests_per_minute` answers 429, like the per-IP limit.
  - `auth_overrides` may only tighten `config.yaml`: each one,
    `passwords_off`, `invite_links_off` and `api_keys_off`, only switches
    something off for this instance, so none can loosen it.
    - Passwords off: INST-19's stand-in answer, and setting a password
      answers 404.
    - Invite links off: making one answers 404, and an existing link
      answers like a bad one.
    - API keys off: every key in the instance is refused like a revoked
      one.
- **INST-33** Control service accounts:
  - The portal may hold a control key: an admin key of a service account in
    `control.db`, made by the owner with Connect from the control session.
    It may list instances (`GET /api/owner/instances`), create them
    (`POST /api/owner/instances`), rename them
    (`POST /api/owner/instances/{iid}/rename`) and appoint or remove their
    instance admins (`POST /api/owner/instances/{iid}/admins`, which never
    appoints a service account), so it can follow an app instance it moved
    to another group. Nothing else on the Instances screen: archive,
    restore, limits, overrides, accounts, storage, export and enter stay the
    owner's session's, and answer the key 404. The owner's own keys in
    control are not control keys in this sense.
  - Inside an instance the portal works through that instance's own service
    account and key, exactly as before instances. When a control key creates
    an instance, the reply carries `portal_key`: an admin key, allowed to make
    keys, for a service account of the same name made inside the new
    instance, expiring with the calling key. That account is marked
    `made_by_control` and starts with `signs_in_owner` on (KEY-38), so the
    portal may sign the owner, as the seat, into the instance, and may
    reissue its instance admins' login links (INST-26).
  - A control key never acts inside an instance.
- **INST-34** Archiving and restoring:
  - Archiving makes every credential in the instance fail at once (INST-15)
    and stops its jobs.
  - Restoring within `instances.purge_after_days` (default 30) brings the
    instance back unchanged.
  - After that, housekeeping (the `instances` job, JOB-7) deletes the instance
    directory and marks the row `purged`. Restoring or exporting it then
    answers 410 `instance_purged`. The row stays, so the `iid` stays taken
    (INST-4). The status is read again in the transaction that marks the row,
    so an instance brought back meanwhile keeps its files. Backups made earlier still hold it until they rotate out, and
    the screen says so.
- **INST-35** Creating an instance makes its database, its seat, and a login
  link for its first `instance_admin`, in that order. It returns
  `{iid, login_path}`.
- **INST-41** The Instances screen (`/owner/instances`) shows only in the
  owner's control session. It lists every instance with its status,
  accounts, storage and the disk line, and offers create (showing the first
  instance admin's link once), open (INST-22), instance admins, rename,
  limits, sign-in overrides, download (INST-37), archive and restore, and
  ending legacy credentials. In control the page hides every screen that
  needs an instance (Users, Invite links, All keys, Files, MCP). As the
  seat, the sidebar offers "Back to Instances" (`POST /api/owner/control`).
  An `instance_admin` gets the admin screens and Logs, and the Users screen
  offers the buttons the ladder allows (INST-26); nobody is offered a link
  for the seat.

### Backups, export, restore

- **INST-36** A container backup is manifest `format` 2 (BAK-4): it holds
  `control.db`, every instance directory (`instances/<iid>/app.db` and
  `storage/`) and `config.yaml`, with `instances` (the list of `iid`s) added
  to the manifest. Each database is copied consistently on its own; two
  instances are not copied at the same instant, which nothing needs, because
  no record refers across them. A format 1 backup, from before instances,
  still restores, and the next start moves it into an instance (INST-40).
- **INST-37** An instance export is a `.tar.gz` holding:
  - `manifest.json`, the backup manifest with `"instance": iid`
  - `instance.json`, the registry row
  - `app.db`, a consistent snapshot, and `storage/`
  - `instance.key`, the instance's root key (INST-11), only when the owner
    asks for it

  Without `instance.key` it opens only with this container's `secret.key`.
  One account, rather than a whole instance, moves to another instance by
  export and import (AUTH-79 to AUTH-88).
  The export never holds `secret.key`: that would open every instance.
  Exporting is audited in the control log.
- **INST-38** Restoring one instance puts an export (INST-37) back into the
  instance it came from, and leaves every other instance serving. It runs as
  `manage restore-instance --from <file> --yes [--instance <iid>]
  [--key-file <old secret.key>]`: through the control socket while the server
  runs, or on the files when it is stopped. There is no web route: an export
  is far larger than `server.body_limit_bytes`, and the file is already on the
  server.
  1. Everything that can fail runs first, in a staging folder: the archive
     holds only an export's names (no `..`, no absolute paths); its manifest
     names an `iid`, which `--instance` must match when given; that instance
     is `active` here (an archived one is brought back first, a purged one is
     refused); `encrypt_at_rest` matches; the schema is not newer than this
     build's. The key is the manifest's fingerprint (this container's
     `secret.key`, or `--key-file`), or the packed `instance.key` proved by
     reading the database. The database is moved onto this container's
     instance root and read back whole.
  2. Then the status becomes `offline`, and the restore waits up to 30
     seconds for requests already inside the instance to finish. If they
     don't, it is brought back unchanged and the restore is refused (409 over
     the socket).
  3. `app.db` and `storage/` are swapped by renames. What was there is kept
     as `instances/<iid>.before-restore-<UTC stamp>/`, which nothing reads
     (it is not shaped like an `iid`). The log folder and the registry row
     stay as they are: the name, limits and overrides are the owner's current
     choices.
  4. The status returns to `active`, on failure too. `app.db` is moved out
     first and in last, so a start that finds an instance still `offline`
     knows a crash cut the swap short when `app.db` is missing: it puts the
     newest set-aside files back. Either way the row becomes `active` again,
     or `archived` when it was that.

  While offline, an API request whose credential names that `iid` answers
  503 `instance_offline` (with `Retry-After`) without its secret being
  checked. That tells only someone who already holds the `iid` that a restore
  is running; the page itself still loads. A control route that opens the
  instance meanwhile answers the same 503 `instance_offline` with
  `Retry-After`, never the generic 500. Links, keys and sessions are what
  the export held: any revoked since it was made work again, and the CLI says
  so.
- **INST-39** Each instance's `app.db` migrates on its own when it is first
  opened after an upgrade, with its own pre-migration copy (DATA
  migrations). `control.db` has its own migration list.

### Moving an account between instances (capability `account_move`)

- **INST-42** `POST /api/owner/instances/{iid}/users/{user_id}/move` (the
  owner's control session or a control key) moves one account of instance
  `iid`, with what it made, into instance `to_iid` of the same container.
  Body `{to_iid, into_user_id?, on_name_clash?, dry_run?, keep_source?}`.
  It is AUTH-79's export piped straight into AUTH-79's import inside the
  process: the same bundle, never written to disk or sent anywhere, so every
  rule of AUTH-81 to AUTH-87 holds (new ids through the id map, names by
  `on_name_clash`, files sealed again under the target's keys, all parts in
  one target transaction, `not_transferred`), except that `transfer.max_bytes`
  does not apply. This is the move ProjectPortal uses when both instances are
  in one container; the export and import routes are for two containers.
- **INST-43** The receiving account is `into_user_id` when given (merged
  into, AUTH-85); otherwise the move creates it in the target, in the same
  transaction as the import, with the source's `display_name`, `role`,
  `expires_at` and, when it has one, `username`. Never copied: as AUTH-81.
- **INST-44** Refusals, in this order, before anything is written: 404 when
  `iid`, `to_iid` or either account does not exist; 400 `invalid` when
  `to_iid` is `iid`, or `on_name_clash` is not `suffix`, `merge` or `skip`;
  503 `instance_offline` / 410 `instance_purged` for either instance that is
  not active (an archived one is 409 `conflict`); 409 `owner_seat` when either
  account is a seat, 409 `conflict` when either is a service account; 409
  `instance_full` when a new account would pass `max_accounts`; 409
  `conflict` when the username is taken in the target; then the import's own
  (413 `instance_quota`, 409 `unknown_part` cannot happen inside one build).
- **INST-45** Unless `keep_source`, the source account is deleted (AUTH-24)
  after the target transaction commits, in a transaction of its own; if that
  delete fails the reply still answers 200 with `source_deleted: false`, and
  the account is in both places until the caller deletes it. `dry_run` runs
  the import and throws it away, creates nothing and deletes nothing.
- **INST-46** Reply (200): `{dry_run, user_id, created, source_deleted,
  parts: [{name, imported, merged, skipped, clashes}], not_transferred:
  [{name, reason}]}`. `user_id` is the receiving account (0 on a dry run that
  would create one). The control log gets `account moved` with both iids and
  both account ids; the source writes `user data exported` and the target
  `user data imported`, and their webhooks fire as AUTH-81 and AUTH-86 say.
  `/api/me` lists `account_move` whenever the route exists.

### Moving a pre-instance app

- **INST-40** On the first start of a build with instances, before serving,
  a database at `<app dir>/app.db` with no `control.db` beside it is moved.
  `manage migrate-instances [--dry-run]` does the same on demand.
  1. Copy `app.db` to `app.db.before-instances-<UTC stamp>`.
  2. Make a new `iid`. Move `app.db` and `storage/` into
     `instances/<iid>/`.
  3. Re-seal every record, and every sealed field (`files.key`,
     `totp_secret`, `totp_pending`, `webhooks.secret`), under the instance's
     subkeys. File bytes are not rewritten: only their per-file key is.
     A database sealed the old way (its records bound to nothing) is read
     that way here, so it moves in the same start, and the kept copy stays
     as it was.
  4. Create `control.db`, with the instance's `password_salt` copied into its
     `meta`. Make the control owner from the old owner: display name,
     username, password hash, two-factor secret and recovery codes.
  5. Turn the old owner's record into the seat: `kind: "owner"`, and the
     password, PIN and two-factor removed. Its id, sessions and keys stay, so
     the owner's app data, browser and scripts keep working.
  6. Every other account keeps its role. Nobody becomes `instance_admin`.
  7. Set `meta.legacy_instance` to the new `iid` and
     `meta.legacy_credentials` to true.
  8. Old logs stay where they are, as the control log.

  A failure at any step stops the server with the reason, and leaves the
  pre-migration copy in place. A dry run reads a temporary copy, prints
  what it would do and changes nothing.

## Wire formats

Credential shapes (INST-12):

```
Authorization: Bearer <scope>.<id>.<secret>
/login/<scope>.<id>.<secret>
/join/<iid>.<id>.<secret>
cookie: seal("<scope>.<id>.<secret>")
```

`GET /api/me` adds `scope` (`"c"` or the `iid`), and for an instance,
`"instance": {"id", "name"?}`. `name` is there only for the seat: nobody
else in an instance learns what the owner calls it. `role` and
`account_role` may now be `instance_admin`, and `kind` may be `owner`.
`capabilities` adds `"instances"`, `"account_move"` (INST-42), and `"instance_admin_sign_in"` while API
keys and `auth.portal` are on. `contract` is 4.

Owner routes, for the owner's control session unless marked:

| Route | Body | Answer |
|---|---|---|
| `GET /api/owner/instances` (or a control key) | | `{"instances": [{iid, name, status, accounts, limits, auth_overrides, created_at, archived_at}], "legacy_credentials", "legacy_instance"?, "legacy_used_30d"?}`. `legacy_instance` and `legacy_used_30d` only while legacy credentials work. `accounts` leaves the seat out, and is null for an instance that is not active. |
| `POST /api/owner/instances` (or a control key) | `{name, admin_name?}` | `201 {"iid", "admin_user_id", "login_path", ..., "portal_key"?}`: the first instance admin and their one-use link (INST-35); `portal_key` only for a control key (INST-33). 403 `two_factor_needed` per INST-23. |
| `POST /api/owner/instances/{iid}/rename` (or a control key) | `{name}` | `{"ok": true}` |
| `POST /api/owner/instances/{iid}/archive` | | `{"ok": true}` |
| `POST /api/owner/instances/{iid}/restore` | | `{"ok": true}`, 409 if it is not archived, or 410 `instance_purged` |
| `POST /api/owner/instances/{iid}/limits` | `{max_accounts?, storage_bytes?, requests_per_minute?}` | `{"ok": true}` |
| `POST /api/owner/instances/{iid}/auth-overrides` | `{passwords_off?, invite_links_off?, api_keys_off?}` | `{"ok": true}` |
| `GET /api/owner/instances/{iid}/accounts` | | `{"users": [...]}`, rows as `GET /api/admin/users`, the seat left out; 503 `instance_offline` |
| `POST /api/owner/instances/{iid}/admins` (or a control key) | `{user_id, on}` | `{"ok": true}`. `on: false` makes them an admin. 409 for the seat, 403 for a service account, 404 for no such account, 503 `instance_offline` |
| `POST /api/owner/instances/{iid}/enter` (owner session) | | `{"login_path"}`, one use, 60 seconds; 503 `instance_offline` while it is restored |
| `POST /api/owner/control` (seat session) | | `{"login_path"}`, one use, 60 seconds; 404 to anyone but the seat |
| `POST /api/owner/instances/{iid}/users/{user_id}/move` (or a control key) | `{to_iid, into_user_id?, on_name_clash?, dry_run?, keep_source?}` | INST-46; refusals INST-44 |
| `POST /api/owner/instances/{iid}/export` (owner session) | `{include_key?}` | the archive (`application/gzip`, INST-37); 404 unknown, 410 `instance_purged` |
| `GET /api/owner/storage` | | `{"disk_free_bytes"?, "disk_total_bytes"?, "instances": [{iid, bytes}]}`. `bytes` is the whole instance folder: database, files and log. Purged instances are left out. |
| `POST /api/owner/instances/legacy-credentials/end` | | `{"ok": true}`. It cannot be turned back on; whether it is on is in `GET /api/owner/instances`. |

Error codes added:

| Code | Status |
|---|---|
| `instance_full` | 409 |
| `instance_quota` | 413 |
| `instance_offline` | 503 |
| `instance_purged` | 410 |
| `owner_seat` | 409 |
| `two_factor_needed` | 403 |

## State and flows

`control.db` buckets are those of an instance database, plus `instances`.
Its `meta` holds `owner_user_id`, `password_salt`, `legacy_instance` and
`legacy_credentials`.

Config keys (`09-config.md`):

| Key | Default |
|---|---|
| `instances.owner_two_factor_required` | true |
| `instances.purge_after_days` | 30 |
| `instances.max_open` | 64 |
| `instances.default_max_accounts` | 0, no limit |
| `instances.default_storage_bytes` | 0, no limit |
| `instances.default_requests_per_minute` | 0, no limit |

Owner entering an instance:

1. Control session.
2. `enter` makes a one-use 60-second login link for the seat (scope `iid`).
3. The page posts it to `/api/login`.
4. A new cookie holds the instance scope, and the control session is
   deleted.

## Implementation notes

| | Go | Python |
|---|---|---|
| Registry and pool | `server/instances/` (`Registry`, `Pool`: lazy open, idle close, `instances.max_open`) | `app/core/instances.py` |
| Bound store | `security.StoreFrom(c)`, set by `Guard.LoadUser` or by a public route from its credential | `get_store(request)`, set by `LoadActor` |
| Control allowlist | `security.ControlAllowed(method, path)` | `security.control_allowed(method, path)` |
| Migration | `server/instances/migrate.go` | `app/core/instances_migrate.py` |
| Owner routes | `server/routes/owner_instances.go` | `app/routes/owner_instances.py` |
| Restoring one instance while serving (INST-38) | `manage` asks the running server over the control socket, which runs the restore in-process | No control socket: `manage` works on the files itself. The server reads an instance's registry row from `control.db` on every acquire, so a status `manage` writes is seen at once, and each instance has `instances/<iid>/instance.lock`: requests hold it shared, the restore takes it exclusive for the swap, which is how step 2 waits for requests already inside. A refusal there is exit status 1 with the reason, where Go answers 409. |

## Why

- One database per instance makes isolation a property of the layout, not a
  rule every query has to keep. A forgotten filter can't leak, because nothing
  else is in the file.
- The scope comes from the credential, not the URL. So no URL, page or route
  shows that another instance exists, and app routes and the frontend need no
  prefix.
- Per-instance subkeys turn a database handle mix-up into a decryption
  failure, not a leak.
- The owner seat keeps every existing "owner" rule working inside an
  instance, unchanged. Its lack of password and two-factor keeps the strong
  sign-in in one place.
- Instance admins may be people the owner doesn't fully trust. So anything
  that reaches the network, the whole disk or other instances stays with the
  owner (INST-28).
