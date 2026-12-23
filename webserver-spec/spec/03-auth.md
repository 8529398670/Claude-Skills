# 03. Authentication and accounts

## Purpose

Decide who a browser is. People get in through links, never a signup form:
a **login link** signs in one existing account, an **invite link** lets a group
create accounts, and an optional **password** is set only by someone already
signed in. Any of the three may be followed by a **two-factor** code. The result
is a **session**, named by an encrypted cookie. API keys, the non-browser way
in, are `04-api-keys-mcp.md`.

## Rules

### Credentials

- **AUTH-1** Every random credential (session, login link, invite link,
  challenge, API key) MUST be shaped `<id>.<secret>`: `id` is the record's
  storage key, so lookup is one fetch; only a hash of `secret` is stored, so a
  stolen database holds nothing replayable.
- **AUTH-2** Sizes (random bytes before base64url, no padding):

  | Credential | id | secret | secret stored as |
  |---|---|---|---|
  | session | 16 | 32 | sha256 hex |
  | login link | 12 | 24 | bcrypt |
  | invite link | 12 | 24 | sha256 hex |
  | 2FA challenge | 12 | 24 | sha256 hex |
  | CSRF token (per session) | | 24 | plain, inside the session record |

- **AUTH-3** Secrets that are random get sha256; secrets a person chose (PIN,
  password digest) get bcrypt. The login link is the one random secret that is
  bcrypt'd, because it is checked once per sign-in, never per request.
- **AUTH-4** Every comparison of a hash MUST be constant-time.
- **AUTH-5** A failed lookup MUST NOT say which check failed: wrong shape,
  unknown id, wrong secret, expired, used up, and disabled account all give the
  same answer.

### Sessions

- **AUTH-6** The session cookie MUST carry only the sealed credential, never a
  user id or role. Its value is the session credential sealed with the
  `cookie` subkey (XChaCha20-Poly1305, base64url without padding; see `07-crypto.md`).
- **AUTH-7** Cookie attributes: name `server.cookie_name`, prefixed `__Host-`
  whenever `server.secure_cookies` is true; `Path=/`, `HttpOnly`,
  `SameSite=Strict`, `Secure` iff `server.secure_cookies`, `Max-Age` = the
  session TTL, no `Domain`. Toggling `secure_cookies` therefore signs everyone out.
- **AUTH-8** A session is live while: the record exists, the secret matches,
  `now <= expires_at`, the user exists and is not disabled (expired accounts
  count as disabled), and, if the session is key-born, the key that made it is
  still live. An expired session record is deleted when it is found.
- **AUTH-9** Sliding expiry: on use, at most once per 15 minutes, the session's
  `last_seen_at` is written and `expires_at` moves to
  `min(now + auth.session_ttl_seconds, created_at + auth.session_max_age_seconds)`,
  never earlier than it already was. When it moves, the cookie is re-sent with
  the new `Max-Age` (the full `auth.session_ttl_seconds`). A request whose reply a shared cache may keep (HTTP-32)
  MUST NOT renew: neither field is written and no cookie is sent. So whether to
  renew is decided once the reply's headers are known, and before they are sent.
  A server MAY also leave a request with a streamed reply unrenewed.
  `Expires` is not required, and neither the order nor the casing of the
  attributes matters. A cookie that cannot be opened is simply no session; it
  is not cleared. A request with an `Authorization: Bearer` header is never
  read for a cookie: a bad key there is nobody, not the browser's account.
- **AUTH-10** Signing in on a browser that already holds a session MUST delete
  that old session record server-side, not only replace the cookie. With
  two-factor on, that happens when the code succeeds and the new session is
  made, not when the challenge is issued.
- **AUTH-11** Signing out (`POST /api/logout`) deletes the session record and
  clears the cookie (overwrite with empty value, `Max-Age` of 0 or less, same
  attributes).
- **AUTH-12** Every way of signing in for an existing account MUST end in one
  function, inside the transaction that spent the first factor: it refuses a
  service account, and for an account with 2FA on (and `auth.two_factor` on)
  stores a challenge instead of a session. There is no other path to a session.
- **AUTH-13** Feature `sessions`: right after sign-in, the session records the
  client IP and the User-Agent (truncated to 256 characters). This is an
  update, never an insert, so it cannot resurrect a session ended meanwhile.
  People can list their live sessions newest first, label one (max 80
  characters), end one, or end all others. Asking about a session that is not
  yours answers exactly like one that does not exist.

### Login links

- **AUTH-14** A login link is for one existing account. An account has at most
  one live link; issuing a new one deletes the old. Used-up and expired ones
  stay for `purge` (AUTH-18). The record keeps the bcrypt of the credential's
  secret part only. An unlimited link is stored as `max_uses: 0` with
  `unlimited: true` and still counts its uses; one that never expires has no
  `expires_at`.
- **AUTH-15** Options, the same at every door (UI, API, MCP, CLI, scripts):
  - uses: once (default), N in 1-1000, or unlimited (`max_uses: 0`);
  - expiry: `expires_in_minutes`, 0 for never, at most 365 days; left out, a
    once link lasts `auth.login_token_ttl_seconds` (30 min) and any other
    `auth.multi_use_login_token_ttl_seconds` (7 days).
  Out-of-range values are refused with 400 `max_uses must be 0 (unlimited) or
  1-1000, expires_in_minutes 0 (never) or 1-525600`.
- **AUTH-16** `GET /login/{credential...}` MUST only serve `index.html` with
  `Referrer-Policy: no-referrer`; it spends nothing. The page shows a confirm
  step (and warns when it would switch accounts), then POSTs the credential to
  `POST /api/login`.
- **AUTH-17** Redeeming: trim whitespace, then `/`, from both ends of the
  credential; run the bcrypt comparison first, outside any write transaction
  (a wrong shape, an unknown id or a link no longer usable compares against a
  dummy hash, so all take the same time); then in one write
  transaction re-check the link still has a use left and is unexpired, check the
  account is enabled, count the use (`uses++`, `used_at = now`), and run the
  sign-in of AUTH-12. Two requests racing for the last use MUST NOT both succeed.
  Any failure answers 400 `invalid login link`.
- **AUTH-18** Used-up and expired links are kept until `purge`, which drops
  expired rows, and used-up rows that never expire 30 days after their last use.
  Redeeming one still answers 400 `invalid login link` (AUTH-5); the server does
  not tell a used link from an unknown one.
- **AUTH-19** Anyone signed in by browser may mint a link for their own account
  (`POST /api/account/login-link`) and cancel it. Making the link MUST refuse API
  keys, except one the account has given `may_sign_in` (KEY-18); the MCP tool
  `create_my_login_link` is that door, and `cancel_my_login_link` cancels it.
- **AUTH-20** First-run bootstrap: when no enabled admin exists at startup, the
  server creates an admin named `Owner` (who becomes owner) and prints a
  one-time login link for it to its own log (stdout; the block is OPS-17), which
  lasts `auth.login_token_ttl_seconds`. It never fires while an enabled admin
  exists in `control.db`. The owner of AUTH-25 is settled first. A server with
  no instance also gets one, named `Default`, holding only its owner seat, so
  the owner has somewhere to go at once.

### Account lifecycle

- **AUTH-21** Four look-alike operations and what each ends:

  | | live link | sessions | API keys | password | account |
  |---|---|---|---|---|---|
  | Reissue login | replaced | kept | kept | kept | kept |
  | Cancel link | deleted | kept | kept | kept | kept |
  | Disable | deleted | deleted | refused while disabled | kept | disabled |
  | Revoke access | deleted | deleted | revoked | removed | kept, enabled |
  | Delete | all links deleted | deleted | rows deleted | gone | deleted |

  Disable, revoke and delete each run as one transaction with the account
  change, so nothing issued concurrently survives. Revoke and delete also end
  2FA challenges and everything the account's keys made in other accounts
  (key-born links and sessions). None touch invite links directly.
- **AUTH-22** Account ids come from a monotonic sequence and are never reused.
- **AUTH-23** Accounts MAY have an expiry (`POST /api/admin/users/{user_id}/expiry`);
  past it, the account counts as disabled everywhere.
- **AUTH-24** Deleting an account removes only the core records listed above.
  App records that hold a `user_id` are the app's decision (delete in the same
  transaction, or render a missing user as `#<id>`).

### Copying an account's data (capability `user_data_copy`)

What a person made inside the app (AUTH-24's app records) can be copied to
another account in the same database: what ProjectPortal's "Duplicate a
person" and "Import data from someone" call after making the account.

- **AUTH-55** `POST /api/admin/users/{user_id}/copy-from` (role ADMIN; a
  session, an admin key or the portal's service account key; MCP tool
  `admin_copy_user_data`) copies the data of `from_user_id` to `user_id`. Body
  `{from_user_id, on_name_clash?, dry_run?}`. `/api/me` lists `user_data_copy`
  whenever the route exists; the contract stays 4.
- **AUTH-56** Refusals, in this order: 400 `invalid` when `from_user_id` is
  `user_id`, or `on_name_clash` is not `suffix`, `merge` or `skip`; 404 when
  either account does not exist; 409 `conflict` when either is the owner, an
  owner seat (INST-21) or a service account; 403 `owner_protected` /
  `owner_required` when AUTH-26 refuses the caller on either account (the
  same check as reissue-login).
- **AUTH-57** What is copied is a list of **parts**, each one kind of record,
  in registration order: the template's own first (`themes` with feature
  `appearance`, `shortcuts` with `shortcuts`, `files` with `files`), then the
  app's (`12-structure.md`). All parts run in **one transaction**: a part that
  fails leaves nothing of any part behind. A later part may point its copies
  at an earlier part's copies through the id map (old id to new id, per part).
- **AUTH-58** Every copy is a new record with a new id, owned by the target;
  the source is never changed. Never copied: sessions, API keys, login and
  invite links, webhooks, the password, the PIN, two-factor. Themes and
  shortcuts are copied only to an account that has none of its own (the
  target's own are never replaced). Each file gets a new id and a new file
  key, its bytes sealed again under that key (`06-files.md`), so deleting one
  copy never touches the other; a file whose bytes are missing is skipped.
  The copy is not held to the target's file quota.
- **AUTH-59** A record whose name the target already has (trimmed, in any
  case) follows `on_name_clash`: `suffix` (the default) copies it with
  ` (from <source display name>)` added, cut to the field's limit and numbered
  (` (from Alice 2)`) while that is taken too; a file's suffix goes before its
  extension. `merge` puts the copied items into the target's record of that
  name where the part supports it, and is `suffix` elsewhere (files, the
  common-case helper). `skip` leaves it out.
- **AUTH-60** Reply (200, the same for a dry run): `{dry_run, parts: [{name,
  copied, merged, skipped, clashes}], not_copied: [{name, reason}]}`. `parts`
  and `not_copied` are always arrays, in registration order. `clashes` lists
  the source's names that clashed, at most 50. A part registered as not
  copied (records shared between people: a game, a conversation) is listed
  under `not_copied` with its reason, and nothing of it is copied.
- **AUTH-61** `dry_run: true` runs every part and throws the transaction
  away: it writes nothing, files' bytes included, sends no event and writes
  no audit entry. A real copy writes the audit entry `user data copied` (with
  the actor fields) and the webhook event `user.data_copied` (HOOK-4).

### View links (capability `view_links`)

A view link opens one account read-only for whoever holds it, with no account
and no sign-in of their own: "look at what Alice sees".

- **AUTH-62** Routes: `GET`/`POST /api/account/view-links` and
  `POST /api/account/view-links/{link_id}/revoke` (SESSION_ONLY: a person's
  own links); `GET`/`POST /api/admin/users/{user_id}/view-links` and
  `POST /api/admin/users/{user_id}/view-links/{link_id}/revoke` (role ADMIN, a
  session or an admin key, the portal's included; MCP tools
  `admin_list_view_links`, `admin_create_view_link`, `admin_revoke_view_link`).
  The admin routes follow AUTH-26; the owner seat and service accounts get
  none (409). `/api/me` lists `view_links` always.
- **AUTH-63** Options, the same at every door: `label` (at most 80
  characters), `max_uses` (absent or 0 unlimited, else 1-1000),
  `expires_in_minutes` (absent 7 days, 0 never, at most 365 days),
  `show_banner` and `auto_open` (booleans, absent false; AUTH-77, AUTH-78);
  anything else is 400 `invalid`. An account may hold any number of links. The reply
  is `{view_path: "/view/<credential>", link}`, shown once; a link is listed
  as `{id, user_id, label, max_uses, uses, show_banner, auto_open, created_by,
  created_at, expires_at, last_used_at, revoked_at, live}`, newest first. Revoked and expired links
  stay listed 30 days, then `purge` drops them.
- **AUTH-64** The credential is AUTH-1's shape, its secret random and stored
  as sha256 (AUTH-3). `GET /view/{credential...}` only serves `index.html`
  with `Referrer-Policy: no-referrer` and spends nothing (as AUTH-16); the
  page asks to confirm, warns that a signed-in visitor will be signed out of
  their own account, then POSTs `{credential}` to `POST /api/view` (public,
  same-origin, AUTH-46). A link made with `auto_open` skips the question
  (AUTH-78).
- **AUTH-65** Redeeming runs in one write transaction: the link exists, the
  secret matches, it is not revoked, expired or used up, and the account is
  enabled and a person; then `uses++`, `last_used_at`, and a new session
  marked with the link id, ending no later than the link. The browser's old
  session ends (AUTH-10). A view never asks for a two-factor code. Every
  failure is 400 `invalid view link` (AUTH-5). The activity log gets `view
  link used` with the address; making and revoking a link are logged too.
- **AUTH-66** A view link's session acts with role `viewer` whatever the
  account's role, so HTTP-12 refuses every write. On top of that it may not
  read, and gets 403 `view_only` on, the account's sign-in settings:
  `/api/account/sessions*`, `/api/account/login-link*`,
  `/api/account/view-links*`, `/api/account/two-factor*`,
  `/api/account/password*`, `/api/account/pin*`, `/api/keys*` (and their
  `/api/bulk/` forms). It may sign out. `/api/me` carries
  `viewing: {link_id, label, show_banner}` and no `login_link`; `label` is
  empty unless the link has `show_banner` (AUTH-77).
- **AUTH-67** Revoking a link ends every session it made, at once; its
  expiry ends them on their next request. A link that is used up opens no
  more views, and those it opened stay until it is revoked or expires.
  Revoking all of an account's credentials (AUTH-21) revokes its view links;
  deleting the account deletes them; disabling it stops every view.
- **AUTH-68** A view link's sessions are the account's sessions: they show on
  its devices list, and ending all its other sessions ends them.
- **AUTH-77** `show_banner` decides whether the page says it is a view
  (UI-65). Off, the default, nothing on the page says so (the sidebar names
  the account without its role) and `/api/me` gives no label; the session is read-only all the same (AUTH-66), and opening a
  login link in the browser replaces it (AUTH-10).
- **AUTH-78** `auto_open` lets the page open the view without the button.
  It needs `max_uses` 0, else 400 `auto_open needs unlimited uses`: the
  button exists so a link preview cannot spend a visit, and an unlimited
  link has none to spend. The GET still spends nothing; the page POSTs
  `{credential, auto: true}`, and for a link without `auto_open` the server
  answers 409 inside the redeem transaction, before `uses++`, so nothing is
  spent and the page shows the question. A visitor signed in to their own
  account (not viewing) is always asked (AUTH-64's warning).

### Mirrors (capability `user_data_mirror`)

A mirror keeps one account's data copied into another, and the copies
current, so one account can gather what several others make. It is built on
AUTH-57's parts.

- **AUTH-69** Routes (role ADMIN: a session, an admin key or the portal's
  service account key; MCP tools in brackets): `POST /api/admin/mirrors`
  `{from_user_id, to_user_id, two_way?, on_name_clash?}`
  (`admin_create_mirror`); `GET /api/admin/mirrors?user_id=` (every mirror,
  or those the account is on; `admin_list_mirrors`);
  `POST /api/admin/mirrors/{mirror_id}/sync` (`admin_sync_mirror`);
  `POST /api/admin/mirrors/{mirror_id}/delete` `{remove_copies?}`
  (`admin_delete_mirror`). The mirrored people are not told. `/api/me` lists
  `user_data_mirror` always.
- **AUTH-70** Creating refuses as AUTH-56 does, for both accounts, plus 409
  `conflict` when the two already have a mirror in either direction. It runs
  the first sync at once and answers `{mirror}`. A mirror is `{id,
  from_user_id, to_user_id, two_way, on_name_clash, created_by, created_at,
  last_sync_at, last_report: [{name, copied, updated, deleted, conflicts,
  skipped}], not_mirrored: [{name, reason}], last_error}`.
- **AUTH-71** A part is mirrored when it can list one account's records,
  write one and delete one; the common-case helper's parts can, and `files`
  can. `themes` and `shortcuts` are not mirrored (each account keeps its own
  settings); a part that is not mirrored is listed under `not_mirrored`.
- **AUTH-72** A sync runs every part of one mirror in one transaction. Each
  copy is linked to its original. A record the source side makes is copied
  as a new record (AUTH-58), its name by AUTH-59 (`merge` is `suffix` here;
  under `skip` a clashing record is skipped and tried again next sync). A
  change to the original is written over the copy, keeping the copy's own
  name unless the original's name changed. A deleted original deletes the
  copy; a soft delete or restore is an ordinary change.
- **AUTH-73** One-way, a change the target makes to a copy stays until the
  original next changes, and a copy the target deletes stays deleted. With
  `two_way`, the target's own records are mirrored back to the source the
  same way, a change to either side of a pair is written to the other, and a
  delete on either side deletes the other; when both sides changed since the
  last sync, the side with the later `updated_at` wins (the source when
  either has none) and the sync counts a conflict.
- **AUTH-74** A record that arrived through any mirror is never mirrored
  onward: mirrors neither chain (A to B to C) nor loop. Gathering several
  accounts into one is one mirror from each.
- **AUTH-75** Every mirror is synced by the background job `mirrors`, every
  30 seconds, in every database (INST-9); `sync` runs one now and answers
  `{mirror}`. A failed sync changes nothing, keeps its error in
  `last_error`, and is tried again.
- **AUTH-76** Deleting a mirror keeps its copies as ordinary records, unless
  `remove_copies`, which deletes every copy it made on either side and
  answers how many (`{ok, removed}`). Deleting either account deletes its
  mirrors and leaves the copies. Creating and deleting write the audit
  entries `mirror created` and `mirror deleted`, and the webhook events
  `mirror.created` and `mirror.deleted` (HOOK-4); a sync sends none.

### Moving an account to another instance (capability `account_transfer`)

What a person made in one instance carried into an account of another
instance of the same app, the same server or not: what ProjectPortal's "Move
to another instance" on one app account calls. AUTH-55's copy cannot do it:
the two databases have different root keys (INST-11) and nothing refers across
them. The portal relays: it reads the export from the source and sends it
unchanged to the import on the target, so the two never talk to each other.
Built on AUTH-57's parts. Within one container, `account_move` (INST-42)
does the same in one call, without a bundle leaving the process.

- **AUTH-79** `POST /api/admin/users/{user_id}/export` (body `{}`) and
  `POST /api/admin/users/{user_id}/import?on_name_clash=&dry_run=` (body: an
  export). Role ADMIN: a session, an admin key or the portal's service account
  key. No MCP tools: the body is a binary stream, no use to an agent.
  `/api/me` lists `account_transfer` whenever both routes exist; the contract
  stays 4.
- **AUTH-80** Refusals for both, in this order: 404 when the account does not
  exist; 409 `conflict` when it is the owner, an owner seat (INST-21) or a
  service account; 403 `owner_protected` / `owner_required` when AUTH-26
  refuses the caller on it. Import adds, before any work: 400 `invalid` when
  `on_name_clash` is not `suffix`, `merge` or `skip`, or `dry_run` is not
  `true` or `false`; then, reading the bundle, 400 `bad_bundle`, 409
  `format_unsupported`, 409 `app_mismatch`, 409 `unknown_part` (AUTH-82), and
  413 `too_large` (AUTH-83).
- **AUTH-81** The export is a **bundle**: a gzip'd tar,
  `Content-Type: application/x-transfer+gzip`, streamed as it is made (never
  built whole in memory or on disk), read from one consistent snapshot. Its
  entries, in this order:
  - `manifest.json` (Wire formats);
  - `files/<file id>`: the plaintext bytes of each `ready`, not deleted file of
    the account, opened with the source's keys, named by the source's file id;
  - `parts/<part name>.jsonl`: one JSON object per line, one file per part
    that is transferred, in registration order.

  Never exported: sessions, API keys, login, invite and view links, webhooks,
  mirrors, the password, the PIN, two-factor. Export changes nothing at the
  source and writes the audit entry `user data exported` and the webhook event
  `user.exported` (HOOK-4).
- **AUTH-82** A bundle is well formed when: it is gzip and tar;
  `manifest.json` is the first entry and parses; every other entry is a
  regular file named `files/<id>` or `parts/<name>.jsonl` (no other path, no
  `..`, no links, no directories, no name twice); every `files/` entry comes
  before every `parts/` entry; each part file is a part the manifest lists,
  each line a JSON object, and its line count is the manifest's `records`
  (a part with none may leave its file out); and each `files/<id>` is named by
  a record of the `files` part, its size that record's `size`. Anything else is 400 `bad_bundle`. A `format`
  newer than the build reads is 409 `format_unsupported`; an `app` that is not
  this app's slug is 409 `app_mismatch`; a part this app has not registered
  (the source runs a newer build) is 409 `unknown_part`, its message naming
  the part. The manifest checks run before anything else is read.
- **AUTH-83** The import body is exempt from `server.body_limit_bytes`
  (HTTP-6) and is read as a stream. Both the bytes received and the bytes
  unpacked are capped at `transfer.max_bytes` (default 2 GiB): past either,
  413 `too_large`. The account's file quota (FILE-22) does not apply, as for a
  copy (AUTH-58); the instance's `storage_bytes` does (413 `instance_quota`,
  INST-32).
- **AUTH-84** Import runs every part in **one transaction** on the target's
  database, as AUTH-57: all parts or none. The bytes of each file are sealed
  under a new file id and a new file key into `uploads/` as they arrive, before
  the transaction opens, so the writer is held only for the records; after the
  commit they move into `storage/files/` (FILE-33). A failure at any point
  removes every staged file. A file record whose bytes are not in the bundle is
  skipped and counted, as a copy skips missing bytes.
- **AUTH-85** Each record imported is new, owned by `user_id`, with a new id;
  references between parts go through the id map, exactly as a copy
  (AUTH-57). Names follow AUTH-59's `on_name_clash` (default `suffix`), the
  suffix built from the manifest's `display_name`. Themes and shortcuts are
  imported only into an account that has none of its own. The receiving
  account is an existing one: the portal makes it first (from the manifest's
  `account`) or picks one the person already has there, which is then merged
  into.
- **AUTH-86** Reply to an import (200, the same for a dry run):
  `{dry_run, parts: [{name, imported, merged, skipped, clashes}],
  not_transferred: [{name, reason}]}`, both arrays always present and in
  registration order, `clashes` at most 50. `dry_run: true` reads the whole
  bundle, runs every part and throws the transaction away: it writes nothing,
  stages no bytes, sends no event and writes no audit entry. A real import
  writes the audit entry `user data imported` and the webhook event
  `user.imported` (HOOK-4).
- **AUTH-87** A part leaves and enters an instance through an export and an
  import function of its own beside its copy function (`12-structure.md`).
  The common-case helper's parts and the template's own (`themes`,
  `shortcuts`, `files`) have both. A part without them is not transferred and
  is listed under `not_transferred` with the reason `not transferable yet`; a
  part registered as not copied is listed with its own reason, unless it also
  has an export and an import: then it moves and is still never copied. That
  is for records shared inside one instance but owned by one person (a
  board): copying would hand out a second owner, while a move takes the
  owner's own along. Which records go is the part's choice; the house rule is
  that what the account owns alone moves, what it owns and shares is copied
  for it (the others keep the original), and what others own stays. Either way the
  rest of the account still moves, and the manifest's `not_transferred` and
  the import's say the same.
- **AUTH-88** Moving is export, import, then delete. The source account is
  deleted only by the caller, through the delete route (AUTH-24), and only
  after the import answered 200; neither route deletes anything at the
  source. A bundle holds the account's data in the clear: a relay MUST NOT
  keep it once the import has answered.
- **AUTH-89** Deleting an account that moved away: the delete route takes
  `{"moved": true}` (sent by whoever relayed the move, after the import's
  200; INST-45's delete always counts as moved). Then, in the delete's own
  transaction and before the account goes, each part's optional **left**
  function removes at the source what the move carried, by the same rule the
  part's export used: what the account owned alone goes; what it owned and
  shared stays with the others (the app hands its ownership to one of them);
  what others own stays. The common-case helper's parts and the template's
  own (`themes`, `shortcuts`, `files`, bytes included) remove the account's
  records. A part without one keeps AUTH-24's behaviour. Without `moved` a
  delete is unchanged. The audit entry and `user.deleted` carry `moved: true`.

### The owner

The rules in this part describe one database. With instances
(`14-instances.md`), each database has its own `meta.owner_user_id`: in
`control.db` it is the owner, and in an instance it is the owner seat
(INST-21). The rules below then hold per database. Inside an instance,
INST-26 adds `instance_admin` to the ladder.

- **AUTH-25** The owner is one id in `meta.owner_user_id`. Invariant: the owner
  is always an existing, enabled admin. On startup (and before any `manage`
  command), a database with no owner gets the lowest-id enabled admin.
- **AUTH-26** Acting on another account (disable/enable, revoke, reissue or
  cancel its link, end a session, rename, change role, reset 2FA, anything about
  a key that is not your own) follows one rule, checked inside the change's own
  transaction: nobody acts on the owner; only the owner acts on another admin
  (inside an instance, INST-26 lets an instance admin act on admins too).
- **AUTH-27** Nobody disables, revokes, deletes, resets 2FA for, or changes the
  role of themselves. The owner is always an admin. Any admin MAY promote a user
  to admin.
- **AUTH-28** Becoming admin ends the account's sessions and live login link.
  Losing admin ends nothing (roles are read on every request) but narrows the
  account's admin keys and stops the invite links it made.
- **AUTH-29** Ownership moves only from a shell (`manage transfer-owner --user-id N`),
  to an enabled admin. No web route exists for it.
- **AUTH-30** The operator (CLI, control socket) may delete, disable and revoke
  any account except that it may only *revoke* the owner, never delete or
  disable it; it may reset anyone's 2FA, the owner's included.

### Invite links (feature `invite_links`)

- **AUTH-31** An admin creates a link with a name, places (1-1000) and a
  lifetime (1-365 days). `GET /join/{credential...}` serves `index.html` with
  `Referrer-Policy: no-referrer` and spends nothing.
- **AUTH-32** Join page calls, all POST with the credential in a JSON body and
  under the same-origin rule (AUTH-46): `info` (what the link is), `match`
  (accounts this link made whose name is close to the typed one), `create`
  (new account), `claim` (sign in as a matched account).
- **AUTH-33** `create` checks the link, takes a place, creates a `user`
  account and signs it in, in one write transaction. Display name 1-80
  characters. No place left answers 409 `invite_link_full`.
- **AUTH-34** Name closeness (`match`): normalize both names (lowercase, trim,
  keep only Unicode letters and digits). Equal scores 0. If the typed name has
  at least 3 characters and either is a prefix of the other, score 1. Otherwise
  Levenshtein distance d over runes, allowed 1 (2 when the existing name has 6
  or more characters); within it score d+1, else not offered. Results sort by
  score. The page shows the match step even with no matches.
- **AUTH-35** Only accounts the link itself created, enabled and not admin, may
  be offered or claimed. Anything else answers 404 `no_such_account`.
- **AUTH-36** PIN: a person may set a 4-8 digit PIN (`POST /api/account/pin`,
  browser session only), bcrypt'd. A claim on an account with a PIN needs it:
  missing 403 `pin_needed`, wrong 403 `pin_wrong`, locked 429 `pin_locked`.
- **AUTH-37** A claim on an account with a usable password and no PIN answers
  403 `use_password`: an invite link must not walk around a password.
- **AUTH-38** A link stops working when its maker is disabled, deleted or no
  longer admin, without its row changing. Switched off (`revoke`) keeps the row;
  `delete` soft-deletes it. A link MAY be renamed, have its places and expiry
  changed (places never below the accounts already in), or be switched back
  on. A link an API key made, grew, switched on or restored is that key's and
  is switched off when the key is revoked or deleted.
- **AUTH-39** A dead or unknown link answers 404 `invite_link_invalid`.

### Passwords (feature `passwords`, switch `auth.passwords`, default off)

- **AUTH-40** The browser derives the password digest:
  PBKDF2-HMAC-SHA256, 600 000 iterations, 32 bytes, base64url without padding
  (43 characters), salt `"<install salt>:<lowercased username>"`. The install
  salt is 16 random bytes base64url, created once, stored in `meta.password_salt`,
  and public via `GET /api/login/options`. Changing the iteration count or the
  salt format breaks every stored password.
- **AUTH-41** The server bcrypts the digest and checks only its shape. Password
  rules (12-character minimum) live in the browser. Without WebCrypto (plain
  http, not localhost) the form refuses with `insecure_context` and sends nothing.
- **AUTH-42** Username: lowercased, 3-32 of `a-z0-9._-`, unique (checked inside
  the write transaction). Changing it requires the password again, in the same
  request, because the digest is salted with it.
- **AUTH-43** Setting a password needs a browser session, does not ask for the
  old one, requires a 2FA code if 2FA is on, and ends the account's other sessions.
  Clearing it (an empty digest) does the same.
- **AUTH-44** `POST /api/login/password` gives one answer for unknown name,
  wrong password, blocked or disabled account, after exactly one bcrypt (a
  dummy hash when no account matches). Wrong guesses are limited per typed name
  (5) and per address (30), each locking for 15 minutes. Login links keep
  working during a lockout.
- **AUTH-45** The owner may block one account's password
  (`POST /api/owner/users/{user_id}/password-access`); the hash and sessions stay.
  Switching `auth.passwords` off stops every password and hides the form; the
  hashes stay.

### Same-origin sign-in

- **AUTH-46** The public routes a browser POSTs before it has a session
  (`/api/login`, `/api/login/password`, `/api/login/two-factor`, `/api/join/*`)
  have no CSRF token. They MUST instead require `Content-Type: application/json`
  and `Sec-Fetch-Site` absent or `same-origin`; otherwise 403 with the message
  `login must be submitted from this site's own login page`. They count against
  `server.rate_limit_signin_max`, not the general budget.

### Two-factor (feature `two_factor`, switch `auth.two_factor`, default on)

- **AUTH-47** TOTP per RFC 6238: SHA-1, 6 digits, 30-second step, accepted one
  step either side. Each step works once: the last step used is stored and any
  step at or before it is refused. 10 recovery codes of 80 random bits each,
  stored sha256'd after normalization, each single-use.
- **AUTH-48** The TOTP secret MUST be sealed on its own with the secret key, on
  top of any record-level encryption.
- **AUTH-49** Setup: `start` returns the secret (the page draws the QR code
  from it), `confirm` takes a code proving the app has it, turns 2FA on and
  returns the recovery codes once. `confirm` also ends the account's other
  sessions: turning 2FA on is what someone does who fears another device has the
  account. `start` answers `{secret}` and replaces a setup not yet confirmed;
  `confirm` stores the code's step as the last one used, so that code cannot
  sign in. `disable` needs a valid code and ends nothing. Already on: 409
  `two_factor_on`; already off: 409 `two_factor_off`.
- **AUTH-50** Sign-in with 2FA: the first factor answers
  `{"two_factor": true, "challenge": "<id>.<secret>"}` instead of `{"ok": true}`;
  the first factor is already spent. The challenge lives 5 minutes. The page
  POSTs `{challenge, code}` to `/api/login/two-factor`. In one transaction:
  check the challenge, the account is enabled and still has 2FA, the code (TOTP
  or recovery), then delete the challenge and create the session, carrying the
  challenge's key-born and issued-by marks. Bad challenge: 400
  `challenge_invalid`. Wrong code: 403 `two_factor_wrong`, challenge stays. A
  bad challenge is answered before the lockout of AUTH-51, and the lockout
  before the code. A new challenge leaves older ones alone; they end with the
  account's sessions, or expire. A challenge can still be finished when
  `auth.two_factor` was switched off meanwhile.

  Spaces are removed from the code. Six ASCII digits are a TOTP code; anything
  else is a recovery code, uppercased and stripped of all but letters and
  digits before the sha256. A recovery code used is deleted.
- **AUTH-51** 5 wrong codes lock that account's codes (one scope's account id)
  for 15 minutes: 429 `two_factor_locked`.
- **AUTH-52** Reset by an admin follows AUTH-26/27; it also deletes the
  account's challenges and every session. Revoke access leaves 2FA alone.
- **AUTH-53** API keys never need a code.

### Guessing limits

- **AUTH-54** PINs, password names, password addresses and 2FA codes share one
  limiter shape: reserve an attempt before checking the guess, settle it after
  (failed, passed, or void). A key is refused once misses plus attempts in
  flight reach the limit, so parallel guesses cannot slip past. A pass forgives
  earlier misses. In memory, per process; at most 10 000 keys remembered.

## Wire formats

- Error body for every 4xx: `{"error": "<message>", "code": "<code>"}` (schema
  `Error` in `api.json`; general codes in `05-http.md`). Where a rule above names
  a code such as `pin_wrong`, the route sends it as the `error` value and the
  matching general `code` (`forbidden`, `conflict`, `rate_limited`, `invalid`,
  `not_found`) goes beside it.
- Sign-in reply (schema `SignIn`): `{"ok": true}` or
  `{"two_factor": true, "challenge": "<credential>"}`.
- Login link request fields: `max_uses` (int, 0 = unlimited, absent = once),
  `expires_in_minutes` (int, 0 = never, absent = default). Replies add
  `max_uses`, `unlimited`, `expires_at` (null = never), and the link URL
  `<server.public_url>/login/<credential>`.
- Revocation reply (schema `Revoked`): `{"sessions", "login_links", "api_keys", "passwords"}` counts.
- Routes: every route tagged `Sign-in`, `Account`, `Admin` (users) and
  `Invite links` in `api.json`, plus `POST /api/owner/users/{user_id}/password-access`.
- Transfer bundle (AUTH-81) `manifest.json`, format 1:

  ```json
  {
    "format": 1,
    "app": "<slug>",
    "exported_at": "<RFC 3339>",
    "account": {"id": 12, "display_name": "Dad", "role": "user",
                "username": "dad", "expires_at": null},
    "parts": [{"name": "files", "records": 3}, {"name": "boards", "records": 4}],
    "not_transferred": [{"name": "games", "reason": "shared with other players"}]
  }
  ```

  `app` is the project slug (a build constant, `09-config.md`). `account.username`
  is left out when the account has none (feature `passwords`). `parts` lists
  every part that is transferred, in registration order, with its line count.
  A line of `parts/<name>.jsonl` is the part's own record as the app keeps it,
  opened (never sealed), with its source id; the `files` part's lines are file
  records without `key`. A new optional field does not raise `format`;
  removing a field or changing what one means does.

## State and flows

Records (full fields in `02-data-model.md`): `users`, `sessions`,
`login_tokens`, `sign_in_challenges`, `invite_links`, `meta`
(`owner_user_id`, `password_salt`).

```
/login/<cred> (GET, serves page) --confirm--> POST /api/login
/join/<cred>  (GET, serves page) --> info --> match --> create | claim
POST /api/login/password
        \__________________ all three __________________/
                           |
              sign-in (AUTH-12, same tx)
              /                         \
     2FA on: challenge (5 min)      session + cookie
              |
   POST /api/login/two-factor --> session + cookie
```

## Implementation notes

| | Go | Python |
|---|---|---|
| Sign-in funnel | `models.startSignInTx` (`server/models/sign_in.go`) | `start_sign_in_tx` (`app/models/sign_in.py`) |
| Sessions | `server/models/session.go`; cookie in `server/security/security.go` | `app/models/sessions.py`; cookie in `app/core/security.py` |
| Login links | `server/models/login_token.go`, `server/routes/auth.go` | `app/models/login_tokens.py`, `app/routes/auth.py` |
| Owner rules | `server/models/owner.go` (`mayActOnTx`, `EnsureOwner`) | `app/models/users.py` |
| Copying an account's data (AUTH-55..61) | `server/models/user_data.go` (`CopyUserData`, the registry), `user_data_files.go`; `server/routes/user_data.go` | `app/models/user_data.py`; `app/routes/user_data.py` |
| View links (AUTH-62..68) | `server/models/view_link.go`; `server/routes/view_links.go`; the role cap and the hidden routes in `server/security/security.go` (`resolveSession`, `ViewLinkMayCall`) | `app/models/view_links.py`; `app/routes/view_links.py`; the same in `app/core/security.py` |
| Mirrors (AUTH-69..76) | `server/models/mirror.go` (the engine, `MirrorPart`), `mirror_files.go`; `server/routes/mirrors.go`; job `mirrors` in `server/jobs/housekeeping.go` | `app/models/mirrors.py`, `mirror_files.py`; `app/routes/mirrors.py`; job `mirrors` in `app/core/jobs.py` |
| Moving an account (AUTH-79..88) | `server/models/transfer.go` (bundle writer and reader, `ExportUserData`, `ImportUserData`), `transfer_files.go`; `server/routes/transfer.go` | `app/models/transfer.py`, `transfer_files.py`; `app/routes/transfer.py` |
| Revoke / delete | `server/models/credentials.go` | `app/models/credentials.py` |
| Invite links, PIN | `server/models/invite_link.go`, `pin.go`; `server/routes/join.go` | `app/models/invite_links.py`, `pins.py`; `app/routes/join.py` |
| Passwords | `server/models/password.go`, `server/routes/passwords.go`; browser `static/js/password.js` | `app/models/passwords.py`, `app/routes/passwords.py`; same JS |
| 2FA | `server/models/two_factor.go`, `server/routes/two_factor.go` | `app/models/two_factor.py`, `app/routes/two_factor.py` |
| Guess limiter | `server/models/attempts.go` (`AttemptGuard`) | `app/models/attempts.py` |
| Write serialization | bbolt single writer; bcrypt runs before the write tx so the writer is not held | SQLite transaction; blocking work runs in the threadpool |

## Why

- **No forgot-password flow (AUTH-14, AUTH-19, AUTH-20).** "Forgot password" is
  not a flow of its own. It is replaced by "an admin mints a new link" (or a
  reissue from a shell). That is a real trade: less code, no reset-flow attack
  surface, at the cost of needing an admin or shell access when someone loses
  their session. A project needing genuine self-service recovery -- email round
  trip, say -- has to add it; it is not part of the base model. Setting a
  password does not change this: a forgotten one is replaced by signing in with
  a new link.
- **Sessions have no denylist (AUTH-6, AUTH-11).** The cookie holds an opaque
  reference, never the user id or role. Revoking a session is deleting a row --
  no denylist, no token to outlive its welcome.
- **A link made for yourself is a reissue (AUTH-19).** Anyone already signed in
  can mint a fresh link for their own account from the account screen ("Sign in
  on another device"), which is how a second device gets in without an admin.
  It is a reissue pointed at yourself, so it behaves exactly like one. The link
  becomes an ordinary browser session, so a key that could make one would reach
  everything kept from keys (the API keys card, the owner's screens); that is
  why it is off for every key until the account switches it on (KEY-18).
- **"Live link" (AUTH-21).** A live link is one that would still let someone in:
  unused, or reusable with uses left, and unexpired. A reusable link that has
  been used is still live, so every operation in the table ends it. Used-up and
  expired links are left for `purge` (AUTH-18).
- **Reissue, revoke, disable, delete (AUTH-21).** Reissuing is for a lost
  cookie. When someone else may hold an account's credentials, revoke access
  first, then reissue -- reissuing alone leaves a stolen session signed in.
  Disable is for someone who may come back; delete is for an account that
  should not exist at all.
- **The first link is in the logs (AUTH-20).** The first-run bootstrap prints
  the initial admin link to the server's own logs, so a fresh deploy is usable
  without a separate setup step. Until that link is used, anyone who can read
  those logs can claim the first admin account -- and log access is often wider
  than deployment access (a log shipper, a shared dashboard, a support
  engineer). Use the link promptly, or keep the logs private until you have; it
  also expires after `auth.login_token_ttl_seconds`. It only fires when no
  enabled admin exists, so restarts do not keep minting admins.
- **The first link is a path, not a URL (AUTH-20).** Behind a proxy the server sees
  an internal address, and a confidently wrong URL is worse than an obviously
  partial one, so it prints a path: prepend the real scheme and host. The link is
  shown once and is not recoverable.
- **Reusable links are standing credentials (AUTH-15).** A reusable link is a
  standing credential, the way a password is: anyone who holds it is that person
  until it runs out, expires or is cancelled. Prefer a use count or an expiry
  over "any number of times, never", and cancel or reissue as soon as it may
  have gone somewhere it should not. bcrypt is still paid once per sign-in,
  never per request, and `/api/login` is on the sign-in rate budget, so reuse
  does not open a cheap way to burn CPU.
- **Why the salt is the same for everyone (AUTH-40).** The install salt is
  random, not secret, and comes from the public `GET /api/login/options`; it is
  the same for everyone because a per-user salt would need a lookup that says
  which usernames exist.
- **What browser-side hashing buys, and what it does not (AUTH-40, AUTH-41).**
  The server never sees a password: the browser derives a digest, and that
  digest is what travels and what bcrypt hashes. A leaked database cannot be
  replayed: it holds a bcrypt of the digest, not the digest. Hashing only in the
  browser would not give this -- whatever the browser sends is the password as
  far as the server is concerned, so the server has to hash it again. A
  compromised server, or a stray log, cannot expose a password someone reuses
  elsewhere; that is the whole benefit over sending the password over TLS and
  hashing on the server. **It is no substitute for HTTPS:** the digest works as
  a password on the wire, so anyone reading the traffic could replay it, or
  change the page that computes it. WebCrypto only exists on HTTPS and
  localhost, so on plain http the form refuses (`insecure_context`) rather than
  send anything. **Password rules live in the browser**, because the server
  cannot see the password: skipping the 12-character minimum only weakens your
  own account, and the server checks only that a digest has the right shape.
- **Guesses are limited per typed name (AUTH-44).** Wrong guesses are limited
  per name typed (not per account, so a lockout does not say which names are
  real) and per address. Links keep working through a lockout, so nobody can
  lock the owner out by guessing.
- **Setting a password does not ask for the old one (AUTH-43).** That is also how
  a forgotten one is replaced after signing in with a link, and a session can
  already mint itself a link.
- **Revoke access removes the password (AUTH-21).** "Nothing issued before this
  moment can act as the account" has to stay true.
- **An invite link must not walk around a password (AUTH-37).** Anyone holding
  the link can pick any name on it, so a claim on an account with a usable
  password and no PIN answers `use_password`. An account with a PIN keeps that
  path.
- **Every browser sign-in goes through 2FA (AUTH-12, AUTH-50).** It covers login
  links, invite links and passwords: otherwise any login link, including one an
  admin mints, would get around it. API keys are exempt: they are not
  interactive, and they cannot create credentials anyway. All ways end in one
  function, inside the transaction that spent the first factor, so a way of
  signing in cannot forget to ask. The first factor is already spent: a login
  link used here has lost that use even if the code never comes (a one-time link
  is gone; a reusable one counts it).
- **The TOTP secret is sealed on its own (AUTH-48, AUTH-49).** It has to be
  readable, so unlike every other credential it cannot be hashed. It is
  encrypted on its own with the secret key, on top of whatever the record gets,
  because `server.encrypt_at_rest` can be off. Turning 2FA off, or changing a
  password, needs a valid code, so a stolen session cannot remove it.
  Recovery codes are 80 random bits, so they are sha256'd like the other random
  secrets. Someone with neither phone nor recovery codes gets a reset by an
  admin, and the shell is the way back for anyone, the owner included.
- **Revoke access leaves 2FA alone (AUTH-52).** It is not a way in; reset it as
  a separate step if it is what went wrong. With `auth.two_factor` off, nobody
  is asked and the secrets stay.
- **Why an owner exists (AUTH-25).** The owner exists for a single decision the
  admin role cannot settle by itself -- who may permanently delete an admin.
  Without it, any admin can delete any other, and whoever acts first wins.
- **The act-on rule covers login links (AUTH-26).** A login link is a way in, so
  before this rule reached reissue, any admin could sign in as the owner. Acting
  on yourself goes by each route: you cannot disable, revoke or delete yourself,
  and your own login link and keys are yours. An app route that changes another
  account should apply the same rule.
- **Admins can sign in as anyone below them, so it is made visible (AUTH-26).**
  An admin can sign in as anyone below them, by resetting their two-factor and
  reissuing their link. That is how links work, so the link and the session it
  makes record the admin (`issued_by`), and the account's own log says "signed
  in with a link issued by" them. An app that keeps secrets in a session's reach
  (a keyring, say) should say so to its users and log each read.
- **Becoming admin ends sessions (AUTH-28).** Whoever holds an invite link can
  sign in as an account that joined through it, so a session already open may
  not be the person promoted. The admin keys' narrowing and the invite links the
  account made come back if the account is made an admin again.
- **A marker, not a role (AUTH-25).** The owner is one id in `meta`, not a third
  role beside admin and user. Roles are also what API keys carry and what the
  effective-role rule compares, so a third one would spread into key scoping,
  role validation, and every role check -- for something only a few account
  routes care about. Everywhere else the owner is an ordinary admin.
- **Ownership moves only from a shell (AUTH-29).** There is no web route for that
  on purpose: a compromised admin session must not be able to promote itself
  past the other admins.
- **The CLI may revoke the owner (AUTH-30).** When it is the owner's own
  credentials that leaked, someone with shell access has to be able to clean up.
  The web route refuses.
- **Ids are never reused (AUTH-22).** A deleted account's id cannot come back as
  a different person, and any stale reference to it stays a dangling id rather
  than a wrong one.
- **Deleting through an admin key is destructive (AUTH-26).** `POST
  /api/admin/users/{user_id}/delete` takes keys like disable and revoke access,
  under the same owner rules. It cannot be undone, so its MCP tool
  (`admin_delete_user`) is marked destructive and a client asks before calling
  it; disable is the reversible version.
- **How a group joins (AUTH-34, AUTH-36).** A name close to one that already
  joined through the link is offered back ("is one of these you?"); picking it
  signs in as that account, which is how the same person gets in on their next
  device with no admin involved. The page shows this step even with no matches,
  because a typo would otherwise use up a place. A PIN closes the obvious hole
  in that: anyone holding the link can pick anyone who joined through it, so a
  person can set a PIN and it is then asked for. It is not a password: nothing
  but the invite-link claim checks it.
- **Switching a link off is not switching off its accounts (AUTH-38).** Neither
  disabling the link nor deleting it touches the accounts it made or their
  sessions; disable or revoke those per account as usual.
- **What a leaked invite link costs (AUTH-31 to AUTH-36).** Anyone holding it can
  join, up to the places left, and can sign in as any account it created that
  has no PIN. That is the trade for "one link in a group chat". Keep the places
  and the lifetime close to the group's real size, switch a link off once
  everyone is in, and tell people to set a PIN if the chat is large or public.
- **An invite link can be edited, unlike an API key (AUTH-38).** An expired link
  can be extended and a switched-off one switched back on, because a link owns
  the accounts that joined through it and is how they sign back in on a new
  device, so a replacement would lock them out. Switching back on asks first,
  since the same link works again for anyone holding it. Places cannot drop
  below the people already in. Neither edit helps a link whose maker has lost
  their admin rights.
- **Why credentials are shaped `<id>.<secret>` (AUTH-1, AUTH-3).** Storing only a
  hash of a credential is standard -- it means a stolen database cannot be
  replayed. But a *salted* hash like bcrypt cannot be looked up: you would have
  to fetch every candidate row and bcrypt-compare each one, which hands anyone a
  trivial way to pin the CPU with garbage tokens. Splitting the credential fixes
  that: the id is the storage key, so lookup is one fetch, and exactly one hash
  comparison follows. The two halves then use different hashes on purpose. Login
  links use bcrypt: they are checked once per sign-in through a link (a reusable
  link is still one check per sign-in, never per request, and sign-ins have
  their own rate budget), so bcrypt's deliberate slowness costs a single request
  and buys real resistance. Sessions, API keys and invite links use sha256:
  sessions and keys are checked on every authenticated request, and an invite
  link's secret is 24 random bytes, not a person's choice. Against a long random
  secret there is nothing to brute force, so a fast hash is correct -- bcrypt
  there would just be a self-inflicted latency tax. Comparisons are constant-time
  (AUTH-4), so the check does not leak, via timing, how many leading characters
  matched.
- **A session in use extends itself (AUTH-9).** The same write that records last
  seen moves the end to `auth.session_ttl_seconds` from now, so only an idle
  session ends at that age. Someone without a password would otherwise have to
  ask an admin for a new link every two weeks. `auth.session_max_age_seconds` is
  the limit, counted from signing in, so a stolen cookie cannot be kept alive
  forever. The cookie has its own expiry, so the response to a request that
  extended the session sends it again; a route that sets the cookie itself
  (logging out, switching account) wins. Set the two equal for a session that
  ends at a fixed age: a short limit costs an admin's time, because someone whose
  session ends needs a new link.
- **A cacheable reply does not renew the session (AUTH-9, HTTP-32).** Dropping
  only the cookie would waste the renewal: the record's end has moved, nothing
  moves it again for 15 minutes, and the browser keeps the old expiry. Leaving
  the record alone too means the next page or API reply renews both, with no
  "cookie still owed" to store. An image is never the only sign of a person: the
  page that asked for it makes requests of its own.
- **A streamed reply may skip renewing (AUTH-9).** What feeds the stream may hold
  a read transaction until the reply is sent, and in some databases (bolt) a
  write can wait for that read to end, which never comes: the reply is waiting
  for the write. The next ordinary reply renews.
- **Last seen is not written by a stream (AUTH-9).** A stream re-checking its
  session is not the person being there, so only a real request moves last seen.
- **Session records are best effort (AUTH-13).** The address and browser are
  written just after the session is made, because every way of signing in ends
  there and the transaction that makes it has no request to read; failing to
  write them never fails the sign-in, they are optional so an older session
  still loads, and the address is the one from sign-in and is not updated.
  Session lists name only the fields they mean to show, so the secret's hash and
  the CSRF token cannot reach a response through a change to the record. A key
  has no device of its own, so nothing in its list is current and ending the
  other sessions signs every browser out.
- **This device cannot be ended from the list (AUTH-13).** It is refused with a
  400, because ending it here would leave the browser holding a dead cookie;
  signing out does that properly. Ending a session is never undoable: it is the
  button for a lost phone, so it asks first and stays done, like revoking a key.
- **An admin's view of sessions follows the ladder (AUTH-13, AUTH-26).** An admin
  can look at someone's sessions and end one device from the Sessions button on
  the Users screen, where revoke access would end everything. An admin key works
  too, and it is how ProjectPortal reads an account's devices to match people
  across apps. Addresses go to the owner and to service accounts (the owner's
  portal) only; the activity log keeps them from other admins too.
- **Turning invite links off.** Someone who only ever signed in through an invite
  link needs a login link while `auth.invite_links` is off.
- **A part moves only when the app says how (AUTH-87).** A record that points
  at another, or at other people, cannot be guessed into a new database, so a
  custom part needs its own export and import. Until it has them the rest of
  the account still moves and the reply names what stayed, rather than the
  whole move waiting for the slowest part.
- **Bytes first, records second (AUTH-81, AUTH-84).** File bytes are the bulk
  of a bundle. Sealing them into staging before the transaction opens keeps
  bbolt's single writer free for the minutes a large upload takes; the records
  that follow are small.
- **Import into an existing account (AUTH-85).** The person may already have an
  account in the other instance. Importing into it merges; a new account is one
  ordinary create away, which keeps the role and owner ladder in the routes that
  already enforce it.
