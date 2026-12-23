# 04. API keys and MCP

## Purpose

Give programs a way in that is not a browser. An **API key** is a long-lived
bearer credential that acts as one account, never above that account's role. The
**MCP endpoint** (`POST /mcp`) lets an AI agent drive the same server through
tools, using one of those keys. Both are optional features (`auth.api_keys`,
`server.mcp`); with them off the server behaves as if they never existed.
Browser sign-in is `03-auth.md`; the HTTP layer they sit behind is
`05-http.md`.

## Rules

### Format and presenting a key

- **KEY-1** A key's credential MUST be `<id>.<secret>` (AUTH-1): `id` is 12
  random bytes and `secret` 32 random bytes, each base64url without padding.
  Only sha256 hex of the secret is stored. The full credential is shown once,
  when the key is made or rotated, and can never be read back.
- **KEY-2** A key is presented only as `Authorization: Bearer <id>.<secret>`.
  The header is split on whitespace into exactly two parts; the scheme is
  case-insensitive. A key in a query string, cookie or body MUST NOT work.
- **KEY-3** Any `Authorization` header at all is an attempt at a key. If it is
  malformed or wrong the request MUST be treated as signed out; it MUST NOT fall
  back to the session cookie. (A script that sends a bad key must not silently
  act as a browser that happens to share its cookie jar.)
- **KEY-4** A failed key lookup answers like any failed credential (AUTH-5):
  malformed, unknown, wrong secret, revoked, expired, deleted and
  owner-disabled all look the same.
- **KEY-5** A key is live while the row exists, the secret matches, it is not
  revoked, not deleted, not past `expires_at`, and its account is live (exists,
  not disabled, not expired). `last_used_at` is written at most once per 15
  minutes.

### Roles and the ceiling

- **KEY-6** A key has a role (`admin`, `user`, `viewer`). The role a request
  acts with is `NarrowRole(account role, key role)`: the lower of the two,
  recomputed on every request, never stored. A key made as admin for an account
  later demoted to user acts as user. An invalid stored key role MUST fail
  closed: it acts as `viewer`.
- **KEY-7** Issuing a key with a role above the owner of the key's account
  (the account's own role) MUST fail 403. The mint route (KEY-20) instead caps
  the role to the target account's role.
- **KEY-8** Viewer keys are first-class: they may read, may rotate themselves
  (KEY-17), and may call the tools a viewer may call (MCP-16). Everything else
  is `403 view_only` (HTTP-12).

### Making and keeping keys

- **KEY-9** Name is trimmed, 1-80 characters. `expires_in_days`: absent or null
  uses `auth.api_key_ttl_seconds` (default 7776000, 90 days); `0` means never; `N`
  means N days, at most 3650. Anything else is 400
  `expires_in_days must be 0 (never) or up to 3650`.
- **KEY-10** An account MAY hold at most 25 live keys (`APIKeyMaxPerUser`); the
  26th is refused 400 `you already have the maximum number of live API keys -- revoke one first`. At most 100 rows are kept per account: when issuing
  would pass 100, the oldest dead rows (revoked, expired, deleted) are dropped
  first.
- **KEY-11** Lifecycle operations, all session-only (KEY-24) on the owner's own
  keys (`/api/keys/...`) and for admins on any account's keys
  (`/api/admin/keys/...`): **rename**, **expiry** (change `expires_at`), **revoke**
  (permanent), **delete** (soft; restorable for the restore window, 10
  minutes, then purged), **restore** (undo a delete), **rotate** (KEY-16). Dead
  keys (revoked, expired, deleted) MUST NOT have their expiry changed, be
  rotated, or be switched on for sign-in or minting.
- **KEY-12** Revoked and expired rows are purged 30 days after they die; deleted
  rows when their restore window ends.
- **KEY-13** The ladder (`03-auth.md`, the owner): nobody acts on the owner's
  keys but the owner, and only the owner acts on another admin's keys. This
  covers rename, expiry, delete, restore, revoke and making a key for someone
  else. Refusals use `owner_protected` or `owner_required` (HTTP-17).
- **KEY-14** A key MUST be able to say what it is (`GET /api/me`: `api_key_id`,
  `api_key_name`, and `key {id, name, role, may_mint_keys, may_sign_in,
  expires_at}`) and MUST NOT be able to read any other key's credential. A key
  never sees `csrf_token`.
- **KEY-15** Lists of keys never carry a secret or hash. A row carries `id`,
  `user_id`, `display_name` (the owning account), `name`, `role`, `created_at`,
  `created_by`, `created_by_name`, `last_used_at`, `expires_at`, `revoked`,
  `revoked_at`, `expired`, `live`, `may_sign_in`, `may_mint_keys`,
  `minted_by_key` and `agent_key` (KEY-31). Creating a key (and minting one) replies with that row plus
  `credential`; rotating replies `{credential}` only.

### Rotation

- **KEY-16** Rotating a key replaces its secret and nothing else: id, name,
  role, rights, lineage and expiry are unchanged. It MUST NOT extend expiry. The
  new credential is shown once; the old one stops working at once.
- **KEY-17** `POST /api/keys/self/rotate` (KEY_ONLY) lets a key rotate itself,
  including a viewer key. A key-born session (KEY-22) MUST NOT rotate a key
  (403 `session_only`).

### Rights a key may hold

- **KEY-18** `may_sign_in` (default off): the key may make a login link for the
  account it acts as, through `POST /api/account/login-link`. Only that account
  switches it on, from a browser session (`POST /api/keys/{key_id}/sign-in`).
  Not an admin for someone else, not a minted key, not a service account's key.
  A link a key makes works **once** and for at most **15 minutes**
  (`KeyLoginLinkTTL`), whatever lifetime was asked. Switching the right off
  voids the key's unused links.
- **KEY-19** `may_mint_keys` (default off): the key may make keys for other
  accounts (KEY-23). Only the **owner** switches it on
  (`POST /api/keys/{key_id}/mint-keys`), only on the owner's own admin-role key
  (or a service account's key), only on a live key, never on a minted key. A
  minted key never gets `may_mint_keys` or `may_sign_in`.
- **KEY-20** Making a key for someone else is the **mint route**,
  `POST /api/admin/users/{user_id}/keys`. It needs a browser admin session or a
  key with `may_mint_keys` (otherwise 403 `key_minting_off`). `expires_in_days`
  is required, 1 to 365. It never mints for the owner (`owner_protected`); only
  the owner mints for another admin (`owner_required`); the role is capped at
  the account's. The new key records `minted_by_key` and its expiry is capped at
  the parent's. A dead parent key mints nothing (403).
  `GET /api/admin/users/{user_id}/keys` and
  `POST /api/admin/keys/{key_id}/revoke` need the same right; a key MUST NOT
  revoke the owner's keys.
- **KEY-21** A key sees only rights it already holds: a viewer key cannot
  discover other accounts' keys; `may_mint_keys` is advertised to the key itself
  in `/api/me`.

### Lineage

- **KEY-22** Everything a request creates is stamped with its **lineage key**:
  the calling key, or, for a session opened by a key's login link, that key
  (`Session.MintedByKey`). Keys, login links and invite links made by the
  request record it. When a key is **revoked or deleted**, in one transaction
  the server: deletes unused login links it made, ends the sessions those links
  opened, deletes pending 2FA challenges, switches off invite links it made, and
  revokes every key it minted, down the chain. **Restoring** a deleted key brings
  none of that back. A key-born session also dies when the key *expires*.
  `voidWhatKeysMadeTx(account)` does the same for all of an account's keys, and
  MUST run when the account is disabled, loses admin, has access revoked, or is
  deleted.
- **KEY-23** A key-born session is refused (403 `session_only`) for setting or
  changing a password, a PIN, two-factor, and for rotating a key: a key must not
  convert itself into a permanent way in.

### Agent keys

An agent that reaches the app through MCP holds a key it cannot see: the
client keeps it. An agent key is a short-lived key the agent makes for itself,
so it can call the HTTP API directly (from a script, a VM, a bulk job) when
one tool call at a time is too slow or a route has no tool.

- **KEY-31** `POST /api/keys/self/mint` (KEY_ONLY, viewers too; MCP tool
  `mint_api_key`) makes an **agent key** for the calling key's account. Body,
  all optional: `name` (1-80 characters, default `Agent key`), `role` (default
  the calling key's effective role; a lower one may be asked for, a higher one
  is 400 `invalid` with `field: "role"`), `expires_in_minutes` (1-1440, default
  60). The new key has `agent_key: true`, `minted_by_key` = the calling key,
  `created_by` empty, and its expiry is capped at the calling key's (KEY-20).
  It never gets `may_sign_in` or `may_mint_keys`. It counts toward the
  account's live keys (KEY-10).
- **KEY-32** An agent key MUST NOT make agent keys: 403 `key_minting_off`. A
  calling key holds at most **5** live agent keys; a sixth is 400 `invalid`
  until one is revoked or expires. A dead calling key makes nothing (403).
- **KEY-33** The reply is the key row (KEY-15) plus `credential`, `base_url`
  (the address the request reached, no trailing slash), `api_doc_url` (the
  full address of `GET /api/api.md`), `revoke_url` (the full address of
  `POST /api/keys/self/revoke`) and `usage` (one sentence: send
  `Authorization: Bearer <credential>`, read the reference, revoke when done).
  Like every credential, it is shown only in this reply.
- **KEY-34** `POST /api/keys/self/revoke` (KEY_ONLY, viewers too) revokes the
  calling key, and with it everything it made (KEY-22). It has no MCP tool: over
  MCP it would end the agent's own connection.
- **KEY-35** Agent keys show in the account's key list like any key, with
  `agent_key: true` and the key that made them; the UI marks them as made
  through MCP. Revoking or deleting the parent revokes them (KEY-22).

### Which routes a key may use

- **KEY-24** A route's access level (HTTP-3) says whether a key may call it.
  SIGNED routes accept a key; SESSION_ONLY routes answer 403 `session_only`;
  KEY_ONLY routes need a key. Managing keys (list, make, rename, expiry, delete,
  restore, rotate, grant rights) is SESSION_ONLY on purpose: a stolen key cannot
  mint more or extend itself. The exceptions are the minting routes of KEY-20,
  self-rotate (KEY-17), and agent keys (KEY-31): short-lived, never stronger
  than the key that made them, and dead with it, so they give a thief nothing
  the calling key does not already give.
- **KEY-25** Keys are exempt from the CSRF check (HTTP-8): the credential is in
  the `Authorization` header, which a browser never attaches on its own, so no
  cross-site page can ride it.
- **KEY-26** `auth.api_keys` off: the `Authorization` header is not believed (KEY-3
  still applies, so such a request is signed out), existing keys stop
  authenticating while their rows survive, every key route answers 404 `api keys
  are disabled on this server`, and `/mcp` is 404. Switching it on again revives
  the keys.

### Service accounts and the portal

- **KEY-27** A **service account** (`kind=service`) is always admin, never the
  owner, and never signed into: sign-in refuses it, and login links are never
  made for it. It acts only through keys. The ladder treats it as an admin, so
  only the owner acts on it.
- **KEY-28** The **portal account** is a service account made by the owner
  (`POST /api/owner/portal/connect`, default name `ProjectPortal`) with one
  admin key that has `may_mint_keys`. `POST /api/owner/portal/disconnect` revokes
  every live key of it (and so everything those keys made, KEY-22).
  `POST /api/owner/portal/owner-sign-in` switches `signs_in_owner` on or off.
- **KEY-29** `POST /api/portal/owner-login-link` (KEY_ONLY, admin) is for a service
  account's key only, and only while the owner has switched `signs_in_owner`
  on (otherwise 403). It returns a link that signs in the **owner**, once, for at
  most 15 minutes, made through that key, so revoking the key voids it. Two-factor
  still applies to the owner.
- **KEY-37** `auth.portal` (default `true`, live) switches the portal off and
  on without touching other keys. While it is `false`: a key whose account is
  a service account is not believed (the request is anonymous, as for a
  revoked key), checked on every request right after the key is loaded; every
  `/api/owner/portal*` route and `POST /api/portal/owner-login-link` answer
  `404 not_found`, exactly as an unregistered route; `manage portal-connect`
  refuses with `ProjectPortal is switched off on this server (auth.portal:
  false)`; and `/api/me` leaves out `service_accounts`, `owner_sign_in` and
  `instance_admin_sign_in` (PORTAL-3). Nothing is deleted or revoked, so
  `true` lets the same keys back in with nothing to paste again. The portal
  is on only while both `auth.api_keys` and `auth.portal` are; a config file
  without the key takes `true`.
- **KEY-36** The portal's service account key (KEY-28), like any admin key or
  admin session, may copy one account's data to another
  (`POST /api/admin/users/{user_id}/copy-from`, capability `user_data_copy`,
  MCP tool `admin_copy_user_data`; AUTH-55 to AUTH-61). It never copies to or
  from a service account, the owner or an owner seat (409). The same key may
  make and revoke view links (AUTH-62), set up, sync and end mirrors
  (AUTH-69), and export and import an account (AUTH-79), under the same rules.
  Export and import have no MCP tools (AUTH-79).
- **KEY-30** `GET /api/owner/portal` lists service accounts with their live keys.
  All `/api/owner/portal*` routes are owner-only and SESSION_ONLY.
- **KEY-38** The service account a control key makes inside a new instance
  (`portal_key`, INST-33) is marked `made_by_control` on its user record, and
  starts with `signs_in_owner` on: a control key is the owner's own
  delegation. Only that path sets the mark; Connect never does, and accounts
  Connect makes keep `signs_in_owner` off until the owner switches it on. The
  mark lets the account reissue its instance admins' login links (INST-26,
  capability `instance_admin_sign_in`), and nothing else.

### MCP

- **MCP-1** `POST /mcp` MUST be KEY_ONLY, stateless Streamable HTTP: one JSON-RPC
  2.0 message per POST, one JSON reply. No SSE, no session id, no batches.
  `Content-Type` and `Accept` are not checked. The checks run in this order:
  the route's guards, `Origin` (MCP-5), the version header (MCP-2), then the
  message.
- **MCP-2** Supported protocol versions: `2025-11-25`, `2025-06-18`, `2025-03-26`.
  A request's `MCP-Protocol-Version` header, when present, MUST be one of them
  (otherwise 400 `unsupported MCP-Protocol-Version`, an ordinary error body and
  not JSON-RPC).
- **MCP-3** Methods: `initialize`, `ping`, `tools/list`, `tools/call`. A message
  with no `id` is a notification and gets `202` and an empty body. An unknown
  method is JSON-RPC `-32601` at HTTP 200.
- **MCP-4** Parse error: `-32700` at HTTP 400. Invalid request (including a
  batch array, a missing `jsonrpc: "2.0"`, a bad `id`): `-32600` at 400. Invalid
  params: `-32602` at 200. An `id` is a string or an integer, and is echoed
  whenever it is usable, else null. Absent or null `params` and `arguments` are
  `{}`. The messages:

  | Code | Messages |
  |---|---|
  | `-32700` | `parse error` |
  | `-32600` | `batch requests are not supported`, `invalid request`, `id must be a string or a number` |
  | `-32601` | `method not found: <method>` |
  | `-32602` | `params must be an object`, `tools/call needs a tool name`, `arguments must be an object`, `unknown tool: <name>`, `invalid arguments: <message>` |
  | `-32603` | `internal error`, at 200 |

  `invalid arguments` is for arguments that do not fit the tool at all: a wrong
  JSON type or an unknown name (HTTP-33's first two faults). A missing field or
  a value outside a limit is a refusal of the tool (MCP-9).
- **MCP-5** A cross-origin `Origin` header (its host and port differ from the
  request's `Host`, ignoring case) MUST be refused 403 `cross-origin requests are not accepted`. A
  request with no `Origin` is fine (non-browser client).
- **MCP-6** `initialize` replies `protocolVersion` (the client's if supported,
  else the newest), `capabilities: {tools: {listChanged: false}}`, and
  `serverInfo: {name: <project name>, version: <app version>}`, and
  `instructions` (MCP-18).
- **MCP-7** `tools/list` returns the tools the **acting role** may use: admin-only
  tools are hidden from non-admin keys (MCP-16 for viewers), and so are the
  tools of a feature that is switched off. Each carries
  `name`, `title`, `description`, `inputSchema` and
  `annotations: {title, readOnlyHint, destructiveHint, openWorldHint: false}`.
  The title is the route's summary, plus ` (admin)` for admin-only tools. An
  unknown or hidden tool name in `tools/call` is `-32602 unknown tool: <name>`.
- **MCP-8** `tools/call` runs the tool's route through the **same handler and
  guards** as an HTTP call by the same key, never a shortcut: same role checks,
  same feature switches, same CSRF exemption, same errors. Path parameters
  (`{user_id}`), query and body fields are all arguments of the tool; the tool
  assembles them.
- **MCP-9** A tool result is `{content: [{type: "text", text: <json>}],
  structuredContent: <json>, isError: false}`. A refusal (4xx) is the same shape
  with `isError: true` and the route's error body (`error`, `code`, and `field`
  or whatever else the route adds). An internal error is
  `{"error": "internal error"}` with `isError: true` (no detail leaks). A tool
  failing is never a JSON-RPC error.
- **MCP-10** Bulk routes (HTTP-21) get their own tool named `<tool>_bulk`
  (`items`, optional `shared`).
- **MCP-11** `destructiveHint` is true for tools that end, remove or revoke
  something; `readOnlyHint` is true for GET tools. Both come from
  `config/mcp.json` (generated).
- **MCP-12** Tools that return a login link or invite link add `login_url` or
  `join_url` (the full address), so an agent can hand it on without knowing the
  host. File tools carry no bytes: `files_start_upload` and `files_download_url`
  give the addresses an HTTP client uses with the same key.
- **MCP-13** `GET /mcp` and `DELETE /mcp` are PUBLIC and answer `405` with
  `Allow: POST`. A browser session on `POST /mcp` gets 403 `this endpoint
  requires an API key, not a signed-in session`.
- **MCP-14** `/mcp` is 404 while `server.mcp` or `auth.api_keys` is off.
- **MCP-15** **The parity rule.** Every route whose `config/api.json` security
  lists `apiKey` MUST have an MCP tool, or an `x-mcp-http` reason saying why
  not. `config/mcp.json` carries the same list as `http_only`. A test MUST fail
  when a key-callable route has neither (Go `mcp_parity_test.go`, Python
  `test_mcp_parity.py`), and when a tool names a route that does not exist or
  is not key-callable.
- **MCP-16** Viewers: `/mcp` is let through the view-only guard, and each tool
  is held to the same rule as its route (HTTP-12). A viewer's `tools/list`
  shows only tools whose method is GET plus the viewer's own sign-outs.
- **MCP-17** `config/mcp.json` is generated (`scripts/api_docs.sh`), never
  edited by hand. Keys: `auth`, `description`, `endpoint`, `http_only`,
  `protocolVersions`, `tools`, `transport`. Each tool: `name`, `title`,
  `description`, `inputSchema`, `annotations`, `adminOnly`, `route`.
- **MCP-18** `initialize` returns `instructions`: plain text a client shows the
  model before any tool. It MUST say that the tools are the app's HTTP API, one
  route each; that for bulk work, large data, or a route with no tool the agent
  may call `mint_api_key` for a key (one hour by default) and call the HTTP API
  itself, using the reference at the full address of `GET /api/api.md`; and
  that it should revoke that key when done. Addresses are built from the
  address the request reached.

## The tools

All 70 tools in `config/mcp.json`. "Min role" is the lowest effective key role
that sees the tool; "Viewer sees it" is the viewer-key rule (MCP-16).

| Tool | Route | Min role | Viewer sees it | Destructive |
|---|---|---|---|---|
| `admin_cancel_login_link` | `POST /api/admin/users/{user_id}/cancel-login-link` | admin | no | yes |
| `admin_cancel_login_link_bulk` | `POST /api/bulk/admin/users/cancel-login-link` | admin | no | yes |
| `admin_copy_user_data` | `POST /api/admin/users/{user_id}/copy-from` | admin | no | no |
| `admin_create_mirror` | `POST /api/admin/mirrors` | admin | no | no |
| `admin_create_view_link` | `POST /api/admin/users/{user_id}/view-links` | admin | no | no |
| `admin_delete_mirror` | `POST /api/admin/mirrors/{mirror_id}/delete` | admin | no | yes |
| `admin_list_mirrors` | `GET /api/admin/mirrors` | admin | no | no |
| `admin_list_view_links` | `GET /api/admin/users/{user_id}/view-links` | admin | no | no |
| `admin_revoke_view_link` | `POST /api/admin/users/{user_id}/view-links/{link_id}/revoke` | admin | no | yes |
| `admin_sync_mirror` | `POST /api/admin/mirrors/{mirror_id}/sync` | admin | no | no |
| `admin_create_invite_link` | `POST /api/admin/invite-links` | admin | no | no |
| `admin_create_user` | `POST /api/admin/users` | admin | no | no |
| `admin_delete_invite_link` | `POST /api/admin/invite-links/{link_id}/delete` | admin | no | yes |
| `admin_delete_invite_link_bulk` | `POST /api/bulk/admin/invite-links/delete` | admin | no | yes |
| `admin_delete_user` | `POST /api/admin/users/{user_id}/delete` | admin | no | yes |
| `admin_delete_user_bulk` | `POST /api/bulk/admin/users/delete` | admin | no | yes |
| `admin_get_theme_defaults` | `GET /api/admin/theme-defaults` | admin | no | no |
| `admin_list_files` | `GET /api/admin/files` | admin | no | no |
| `admin_list_invite_links` | `GET /api/admin/invite-links` | admin | no | no |
| `admin_list_user_sessions` | `GET /api/admin/users/{user_id}/sessions` | admin | no | no |
| `admin_list_users` | `GET /api/admin/users` | admin | no | no |
| `admin_reissue_login` | `POST /api/admin/users/{user_id}/reissue-login` | admin | no | no |
| `admin_rename_invite_link` | `POST /api/admin/invite-links/{link_id}/rename` | admin | no | no |
| `admin_rename_user` | `POST /api/admin/users/{user_id}/rename` | admin | no | no |
| `admin_reset_two_factor` | `POST /api/admin/users/{user_id}/reset-two-factor` | admin | no | yes |
| `admin_reset_two_factor_bulk` | `POST /api/bulk/admin/users/reset-two-factor` | admin | no | yes |
| `admin_restore_invite_link` | `POST /api/admin/invite-links/{link_id}/restore` | admin | no | no |
| `admin_restore_invite_link_bulk` | `POST /api/bulk/admin/invite-links/restore` | admin | no | no |
| `admin_revoke_access` | `POST /api/admin/users/{user_id}/revoke-access` | admin | no | yes |
| `admin_revoke_access_bulk` | `POST /api/bulk/admin/users/revoke-access` | admin | no | yes |
| `admin_revoke_invite_link` | `POST /api/admin/invite-links/{link_id}/revoke` | admin | no | yes |
| `admin_revoke_invite_link_bulk` | `POST /api/bulk/admin/invite-links/revoke` | admin | no | yes |
| `admin_revoke_user_session` | `POST /api/admin/users/{user_id}/sessions/{session_id}/revoke` | admin | no | yes |
| `admin_revoke_user_session_bulk` | `POST /api/bulk/admin/users/sessions/revoke` | admin | no | yes |
| `admin_set_invite_link_limits` | `POST /api/admin/invite-links/{link_id}/limits` | admin | no | no |
| `admin_set_theme_defaults` | `POST /api/admin/theme-defaults` | admin | no | no |
| `admin_set_user_disabled` | `POST /api/admin/users/{user_id}/disabled` | admin | no | no |
| `admin_set_user_disabled_bulk` | `POST /api/bulk/admin/users/disabled` | admin | no | no |
| `admin_set_user_expiry` | `POST /api/admin/users/{user_id}/expiry` | admin | no | no |
| `admin_set_user_role` | `POST /api/admin/users/{user_id}/role` | admin | no | no |
| `admin_set_user_role_bulk` | `POST /api/bulk/admin/users/role` | admin | no | no |
| `admin_set_user_theme` | `POST /api/admin/users/{user_id}/theme` | admin | no | no |
| `admin_storage` | `GET /api/admin/storage` | admin | no | no |
| `admin_switch_on_invite_link` | `POST /api/admin/invite-links/{link_id}/switch-on` | admin | no | no |
| `admin_switch_on_invite_link_bulk` | `POST /api/bulk/admin/invite-links/switch-on` | admin | no | no |
| `cancel_my_login_link` | `POST /api/account/login-link/cancel` | user | yes | yes |
| `create_my_login_link` | `POST /api/account/login-link` | user | no | no |
| `files_delete` | `POST /api/files/{file_id}/delete` | user | no | yes |
| `files_delete_bulk` | `POST /api/bulk/files/delete` | user | no | yes |
| `files_download_url` | `GET /api/files/{file_id}/download` | user | yes | no |
| `files_finish_upload` | `POST /api/files/{file_id}/finish` | user | no | no |
| `files_get` | `GET /api/files/{file_id}` | user | yes | no |
| `files_list` | `GET /api/files` | user | yes | no |
| `files_rename` | `POST /api/files/{file_id}/rename` | user | no | no |
| `files_restore` | `POST /api/files/{file_id}/restore` | user | no | no |
| `files_restore_bulk` | `POST /api/bulk/files/restore` | user | no | no |
| `files_start_upload` | `POST /api/files` | user | no | no |
| `label_my_session` | `POST /api/account/sessions/{session_id}/label` | user | no | no |
| `list_my_sessions` | `GET /api/account/sessions` | user | yes | no |
| `list_team` | `GET /api/team` | user | yes | no |
| `my_storage` | `GET /api/account/storage` | user | yes | no |
| `rename_account` | `POST /api/account/rename` | user | no | no |
| `revoke_my_other_sessions` | `POST /api/account/sessions/revoke-others` | user | yes | yes |
| `revoke_my_session` | `POST /api/account/sessions/{session_id}/revoke` | user | yes | yes |
| `revoke_my_session_bulk` | `POST /api/bulk/account/sessions/revoke` | user | no | yes |
| `mint_api_key` | `POST /api/keys/self/mint` | viewer | yes | no |
| `set_shortcuts` | `POST /api/account/shortcuts` | user | no | no |
| `set_theme` | `POST /api/account/theme` | user | no | no |
| `set_themes` | `POST /api/account/themes` | user | no | no |
| `whoami` | `GET /api/me` | user | yes | no |


Routes a key may call that have **no tool** (`http_only`, each with a reason in
`x-mcp-http`):

| Route | Why |
|---|---|
| `GET /api/admin/users/{user_id}/keys` | manages API keys |
| `POST /api/admin/users/{user_id}/keys` | makes an API key |
| `POST /api/admin/keys/{key_id}/revoke` | manages API keys |
| `POST /api/keys/self/rotate` | makes a key credential |
| `POST /api/keys/self/revoke` | would end the MCP connection's own key |
| `POST /api/portal/owner-login-link` | a way in as the owner is never an agent's tool |
| `POST /api/files/{file_id}/chunks/{index}` | file bytes do not fit JSON messages |
| `POST /api/admin/users/{user_id}/export`, `POST /api/admin/users/{user_id}/import` | a transfer bundle is a binary stream (AUTH-79) |
| `GET /api/api.json`, `GET /api/api.md` | the API reference itself |
| `GET /api/mcp.json`, `GET /api/mcp.md` | the MCP reference itself |
| `GET /metrics` | scraped over HTTP |
| `POST /api/logout` | a key has no session to end |
| `POST /api/logs/events` | the browser's own activity reports |
| `POST /mcp` | the endpoint itself |

## Wire formats

```
Authorization: Bearer <id>.<secret>

POST /api/keys                  { "csrf_token", "name", "role"?, "expires_in_days"? }  -> 201
  reply: the key row (KEY-15) plus "credential": "<id>.<secret>" 

POST /api/admin/users/{user_id}/keys   { "name", "role"?, "expires_in_days": 1..365 }  -> 201
  reply: same shape; the new key has "minted_by_key" set when a key made it

POST /api/keys/self/rotate      {}   -> { "credential": "<new>" }

POST /api/keys/self/mint        { "name"?, "role"?, "expires_in_minutes"?: 1..1440 }  -> 201
  reply: the key row with "agent_key": true, plus "credential", "base_url",
         "api_doc_url", "revoke_url", "usage"

POST /api/keys/self/revoke      {}   -> { "ok": true }

POST /mcp   {"jsonrpc":"2.0","id":1,"method":"tools/call",
             "params":{"name":"files_list","arguments":{"limit":10}}}
  -> 200 {"jsonrpc":"2.0","id":1,"result":{
            "content":[{"type":"text","text":"{...}"}],
            "structuredContent":{...},"isError":false}}
```

## State and flows

```
 owner (browser) --switches on--> key.may_mint_keys / key.may_sign_in
 key A (admin, may_mint_keys)
   |-- POST /api/admin/users/N/keys --> key B (minted_by_key = A, expiry <= A's)
   |-- POST /api/account/login-link --> link L (once, <= 15 min, minted_by_key = A)
   |-- POST /api/keys/self/mint     --> agent key G (<= 24 h, <= A's expiry, at most 5 live)
   |                                        '--> session S (lineage = A)
 revoke or delete A  ==>  delete L, end S, revoke B and G (and B's children...)
```

## Implementation notes

| | Go | Python |
|---|---|---|
| Key model and lifecycle | `server/models/api_key.go` | `app/models/api_keys.py` |
| Key routes | `server/routes/api_keys.go` | `app/routes/api_keys.py` |
| Voiding what keys made | `VoidLinksMintedByKeyTx` (`server/models/login_token.go`), `voidWhatKeysMadeTx` | `revoke_minted_tx`, `void_what_keys_made_tx` |
| Portal | `server/models/portal.go`, `server/routes/portal.go` | `app/models/portal.py`, `app/routes/admin.py` |
| MCP endpoint | `server/mcp/{mcp,registry,route}.go`, `server/routes/mcp_*.go` | `app/mcp/{protocol,registry,manifest}.py`, `app/routes/mcp_*.py` |
| Parity test | `server/routes/mcp_parity_test.go` | `tests/test_mcp_parity.py` |
| Turning sign-in on for dead / minted / service key | checks minted, then service, then dead | checks dead, then minted, then service |
| Key list rows | names the owner (`display_name`) | adds `created_by_name` |
| Agent keys (KEY-31..34), MCP instructions (MCP-18) | `MintAgentKey`, `agentKeyAllowedTx`; `mintAgentKey`, `revokeSelf`; `mcpInstructions` (`server/routes/mcp_tools.go`) | `mint_agent_key`, `agent_key_allowed_tx`; `mint_self_agent_key`, `revoke_self`; `instructions` (`app/routes/mcp_tools.py`) |

## Why

- **One permission model, not two (KEY-6).** A key carries a role from the same
  set users do, so an admin-scoped key can do exactly what an admin can do in
  the UI, and a user-scoped key exactly what a non-admin can. There is no
  separate scope language to invent, document, and keep in step with the role
  checks as the app grows. The server resolves both doors into one actor, so a
  route handler never knows which was used. A feature added under "any signed-in
  user" is reachable by any key, and one gated on admin only by an admin-scoped
  key held by an admin: there is nothing extra to declare per feature.
- **A key can never outrank its owner (KEY-6, KEY-7).** The role on a key is a
  request, and it is bounded twice: when it is minted, for every path (the HTTP
  API, the control socket, the CLI) so none can forget the rule, and on every
  request. The second check is not redundant. It is what makes demotion work: if
  an admin mints an admin key and later becomes an ordinary user, the stored row
  still says admin and every request that key makes is treated as a user.
  `/api/me` reports the effective role as `role` and the account's as
  `account_role`, for the same reason -- a client should not believe it has
  permission the server will refuse to act on.
- **Why a key request skips the CSRF check (KEY-25).** CSRF exists because a
  cookie is *ambient*: the browser attaches it to requests some other site
  caused. Nothing attaches an `Authorization` header on its own, so a forged
  cross-site request carries no key and there is nothing to forge with.
  Requiring a token would mean every script had to fetch one first, for no gain.
- **A key's sign-in right is off by default (KEY-18).** The link becomes an
  ordinary browser session, which can do everything kept from keys, so without
  the switch a leaked key would turn itself into a session. A key's link works
  once and for at most 15 minutes, whatever it asked for. Switching the right
  off voids the key's unused links. Only the key's own account switches it on,
  not an admin, not even the owner.
- **Provenance keeps revoking meaningful (KEY-22).** Every login link and invite
  link records the key that made it, and an invite link a key grows, switches on
  or restores becomes that key's too. What an admin's key made carries the right
  the admin had then, so it ends with that right: disabling the account, or
  taking its admin role away, voids what every key it holds made.
- **Shown once, and an expiry unless asked otherwise (KEY-1, KEY-9).** Only the
  hash is stored, so a lost key is revoked or deleted and replaced, never
  recovered. Expiry is bounded by default (`auth.api_key_ttl_seconds`, 90 days)
  so a forgotten key stops being a live credential; a key with no expiry is
  available but has to be asked for (`expires_in_days: 0`).
- **Revoke keeps the row; delete removes it (KEY-11, KEY-12).** Both stop the key
  on its next request. Revoking keeps the row, marked dead, so the listing still
  answers "what existed last week"; the `purge` job drops it after 30 days.
  Deleting removes the row now (and is undoable for a short window, DATA-16).
- **A disabled account's keys are not destroyed (KEY-5).** They stop working
  immediately, because the owner is re-checked on every request, but unlike
  sessions re-enabling the account restores them. A session is a browser
  artifact and costs nothing to recreate; tearing down every integration's
  credential because someone was disabled for an afternoon is a footgun with no
  security gain, given the check already refuses the request.
- **`last_used_at` is written at most every 15 minutes (KEY-5).** "Is anything
  still using this" is the question you ask before revoking, so it is worth
  recording -- but the store has one writer at a time, and a write per
  authenticated request would put every other handler behind it.
- **The caps (KEY-10).** Any signed-in user can mint keys, so the number needs a
  bound; revoking or deleting one frees a slot. The count and the insert share
  one transaction -- counted in one and inserted in another, many concurrent
  requests at 24 keys would all pass the check. Dead keys are kept 30 days for
  the listing, but at most 100 rows per account: past that, minting a key drops
  the oldest dead ones, so mint-revoke churn cannot grow the records (or the
  per-request scans over them) without bound.
- **Name and expiry edits (KEY-11).** A name is only a label, so any admin can
  change one, on a dead key too. An expiry is stricter. It only moves on a live
  key: an edit must not bring back an expired or revoked one, so a new key is
  the way back. Changing someone else's follows the minting ladder: nobody
  touches the owner's keys, and only the owner touches another admin's. Both need
  a browser session, so a leaked key cannot extend itself.
- **A key made for someone else (KEY-20, KEY-13).** An admin can make a key that
  acts as another account, for setting up someone's integration for them
  (`POST /api/admin/users/{user_id}/keys`). A key made this way *is* that person
  to the server, so it follows the ladder deleting an account does: any admin
  can make one for an ordinary user, only the owner for another admin, and nobody
  for the owner over HTTP (a shell still can). The ordinary ceiling applies too.
  The key records `created_by`, the person it acts as sees "Created by ..." in
  their own list, and the audit entry and the `api_key.created` webhook both
  carry it. A key from before this field, or one a person made themselves, has
  none.
- **The portal never holds the owner's key (KEY-27, KEY-28).** ProjectPortal gets
  a *service account* with an admin key that may make keys and never sign-in
  links. A service account is an admin, so the ladder already keeps every admin
  but the owner off it. What makes it a service account is one rule, checked
  where every way in starts: it is never signed into. Login links, sign-in,
  sign-in links on its key, two-factor setup, becoming the owner and role changes
  all refuse it (`service_account`), and create-user refuses `kind: "service"`,
  so it cannot be made by hand either. The minting switch is the owner's alone.
- **A key can learn about itself (KEY-14).** `/api/me` answers `key`, `owner` and
  `kind`, and every refusal carries a `code`, so the portal branches on a code
  rather than on words. A key rotates its own secret; the id, grants, lineage
  and expiry stay the same, so what it made keeps working, and a leaked key that
  rotates still dies on schedule. Every admin action logs, and every webhook
  carries, the account and the key it came through.
- **Why MCP needs no CSRF token (MCP-5, MCP-13).** With no ambient cookie
  accepted there is nothing for another page to ride on, so there is no CSRF
  token to ask for -- and a cross-origin `Origin` header is refused anyway,
  which is the spec's DNS rebinding rule.
- **Hidden tools are never mentioned (MCP-7).** `tools/list` leaves admin tools
  out for a user-scoped key, and `tools/call` answers "unknown tool" for one, so
  the key is never even told they exist.
- **One set of rules (MCP-8).** A tool runs its route's own handler, after the
  same checks on its arguments, so "you cannot disable yourself", the owner
  protection and the quota hold through both doors and refuse in the same words.
- **File bytes travel over HTTP (MCP-12).** An MCP message is JSON, and clients
  cap its size, so `files_start_upload` reserves the file and answers the piece
  address, the piece size and a `curl` recipe; the agent POSTs each piece with
  the same `Authorization` header, then calls `files_finish_upload`.
  `files_download_url` answers the address to GET. The same pattern fits any
  other binary an app adds.
- **Why the transport is stateless (MCP-1).** A tool call is then an ordinary
  request -- authenticate, check, act, answer -- with no per-client state to hold
  or leak between keys. It is written by hand rather than with an SDK, because
  four methods do not justify a dependency.
- **Not an OAuth authorization server (MCP-1).** claude.ai's remote connectors
  and other clients that can only sign in through OAuth cannot use it; anything
  that can set a header can. That follows from the skills' position on OAuth
  (see "When this template does not fit" in SKILL.md).
- **`config/mcp.json` is generated (MCP-17).** `scripts/api_docs.sh` rebuilds it
  from the registered tools, and a test fails while the committed copy is stale,
  so it can be linked from GitHub and still be right. It names no features:
  scaffolding cuts a pruned feature's tools out by their route's `x-feature` in
  `api.json`. The two templates write it byte for byte the same.
- **Why agent keys exist (KEY-31).** An MCP client keeps its key out of the
  agent's sight, so everything the agent does goes one tool call at a time, and a
  route with no tool is out of reach. `mint_api_key` closes that gap, and
  `initialize` says so in its `instructions`, with this server's addresses, so an
  agent learns it before its first call.
