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
  the new `Max-Age`.
- **AUTH-10** Signing in on a browser that already holds a session MUST delete
  that old session record server-side, not only replace the cookie.
- **AUTH-11** Signing out (`POST /api/logout`) deletes the session record and
  clears the cookie (overwrite with empty value, `Max-Age=-1`, same attributes).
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
  one live link; issuing a new one deletes the old.
- **AUTH-15** Options, the same at every door (UI, API, MCP, CLI, scripts):
  - uses: once (default), N in 1-1000, or unlimited (`max_uses: 0`);
  - expiry: `expires_in_minutes`, 0 for never, at most 365 days; left out, a
    once link lasts `auth.login_token_ttl_seconds` (30 min) and any other
    `auth.multi_use_login_token_ttl_seconds` (7 days).
  Out-of-range values are refused with 400.
- **AUTH-16** `GET /login/{credential...}` MUST only serve `index.html` with
  `Referrer-Policy: no-referrer`; it spends nothing. The page shows a confirm
  step (and warns when it would switch accounts), then POSTs the credential to
  `POST /api/login`.
- **AUTH-17** Redeeming: trim whitespace and `/` from the credential; run the
  bcrypt comparison first, outside any write transaction; then in one write
  transaction re-check the link still has a use left and is unexpired, check the
  account is enabled, count the use (`uses++`, `used_at = now`), and run the
  sign-in of AUTH-12. Two requests racing for the last use MUST NOT both succeed.
  Any failure answers 400 `invalid login link`.
- **AUTH-18** Used-up and expired links are kept until `purge`, which drops
  expired rows, and used-up rows that never expire 30 days after their last use.
  Redeeming one still answers 400 `invalid login link` (AUTH-5); the server does
  not tell a used link from an unknown one.
- **AUTH-19** Anyone signed in by browser may mint a link for their own account
  (`POST /api/account/login-link`) and cancel it. This route MUST refuse API keys
  and has no MCP tool.
- **AUTH-20** First-run bootstrap: when no enabled admin exists at startup, the
  server creates an admin (who becomes owner) and prints a one-time login link
  for it to its own log. It never fires while an enabled admin exists.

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
  returns the recovery codes once. `disable` needs a valid code. Already on: 409
  `two_factor_on`; already off: 409 `two_factor_off`.
- **AUTH-50** Sign-in with 2FA: the first factor answers
  `{"two_factor": true, "challenge": "<id>.<secret>"}` instead of `{"ok": true}`;
  the first factor is already spent. The challenge lives 5 minutes. The page
  POSTs `{challenge, code}` to `/api/login/two-factor`. In one transaction:
  check the challenge, the account is enabled and still has 2FA, the code (TOTP
  or recovery), then delete the challenge and create the session, carrying the
  challenge's key-born and issued-by marks. Bad challenge: 400
  `challenge_invalid`. Wrong code: 403 `two_factor_wrong`, challenge stays.
- **AUTH-51** 5 wrong codes lock that account's codes for 15 minutes: 429
  `two_factor_locked`.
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
| Revoke / delete | `server/models/credentials.go` | `app/models/credentials.py` |
| Invite links, PIN | `server/models/invite_link.go`, `pin.go`; `server/routes/join.go` | `app/models/invite_links.py`, `pins.py`; `app/routes/join.py` |
| Passwords | `server/models/password.go`, `server/routes/passwords.go`; browser `static/js/password.js` | `app/models/passwords.py`, `app/routes/passwords.py`; same JS |
| 2FA | `server/models/two_factor.go`, `server/routes/two_factor.go` | `app/models/two_factor.py`, `app/routes/two_factor.py` |
| Guess limiter | `server/models/attempts.go` (`AttemptGuard`) | `app/models/attempts.py` |
| Write serialization | bbolt single writer; bcrypt runs before the write tx so the writer is not held | SQLite transaction; blocking work runs in the threadpool |

## Why

- Two-step login links, no forgot-password flow: `references/architecture.md`
  "Auth model: links first".
- Reusable links as standing credentials: "Reusable login links".
- Browser-side password hashing and its limits: "Passwords: an option the owner switches on".
- One funnel for 2FA: "Two-factor sign-in".
- Owner as a marker, not a role: "The owner, and deleting accounts".
- Leaked invite link cost, PINs: "Invite links: one link for a group".
- `<id>.<secret>` shape: "Why credentials are shaped `<id>.<secret>`".
