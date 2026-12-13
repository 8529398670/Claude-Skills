# 01. Overview

## Purpose

A small, security-hardened web server whose only jobs are proving who is
signed in, storing data, and serving the static HTML/JS/CSS that *is* the
application. It ships as a hardened container and (Go) as one portable binary.
Everything an operator configures is in one `config/config.yaml`.

## Rules

- **OVR-1** There MUST be no open signup. Every account starts from a login
  link minted by an admin (or first-run bootstrap), from an invite link, or
  from the CLI.
- **OVR-2** The server MUST stay thin: auth, storage, file serving, and the
  generic subsystems in this spec. App logic and rendering SHOULD live in the
  browser (`static/js/`). There MUST be no server-side templating of pages;
  the one page is `static/index.html`.
- **OVR-3** There MUST be no frontend build step: plain browser JS and CSS,
  third-party libraries vendored into `static/vendor/`, never loaded from a CDN
  at runtime.
- **OVR-4** Every user-facing string MUST come from `config/language.yaml`.
- **OVR-5** Nothing MUST read environment variables for configuration: not
  the server, not the scripts, not the container. `config/config.yaml` is the
  only input, plus `config/secret.key` for the one secret.
- **OVR-6** All state MUST live under the app dir (`~/.config/<slug>/` by
  default, `server.app_dir` to move it, `/app/data` in the container). Nothing
  is written relative to the working directory.
- **OVR-7** Roles are ordered `viewer` < `user` < `admin` < `instance_admin`
  (`14-instances.md`). The same roles apply to accounts and API keys. A viewer MUST be refused (403 `view_only`)
  for every request other than reads, signing out and ending its own sessions;
  one guard in front of every route does this, so app routes are covered too.
- **OVR-8** The first admin ever created is the **owner**. The owner lives in
  `control.db` above every instance and moves only from a shell. Rules:
  `03-auth.md` and `14-instances.md`.
- **OVR-8a** One server hosts one or more **instances**, each a closed world of
  accounts and data that cannot see the others (`14-instances.md`). Instances
  are always on; with one instance the server looks as it did before.
- **OVR-9** Nothing is meant for search engines: `/robots.txt` disallows all
  and every response carries `X-Robots-Tag: noindex, nofollow` (the `/docs/api` and `/docs/mcp` pages send `noindex` alone; both are still excluded by robots.txt).
- **OVR-10** A feature that is part of the project but switched off MUST
  answer 404 on its routes and hide its screens, and MUST keep its stored data
  so switching it back on restores everything.

## Features

A project is scaffolded with a set of features. A feature not chosen is **cut
out**: no code, no routes, no screens, no config keys. Code belonging to a
feature is fenced in the templates with `feature:<name>` markers
(`// >>> feature:x` ... `// <<< feature:x` blocks, or `// feature:x` on one line;
`#` in Python, YAML and shell; `<!-- -->` in HTML).

### Switchable features (part of every project by default, each with a config switch)

| Feature | Switch | Needs | What it adds |
|---|---|---|---|
| `files` | `files.enabled` | | Encrypted chunked uploads, Files screen |
| `api_keys` | `auth.api_keys` | | API keys at the account's role. **Always part of every project** (the portal needs it) |
| `mcp` | `server.mcp` | `api_keys` | `POST /mcp` JSON-RPC for agents |
| `webhooks` | `webhooks.enabled` | | Signed outbound event delivery, Webhooks screen |
| `invite_links` | `auth.invite_links` | | `/join/...` group links, PINs |
| `passwords` | `auth.passwords` (default **false**) | | Optional username + password sign-in |
| `two_factor` | `auth.two_factor` | | TOTP + recovery codes on every browser sign-in |
| `metrics` | `metrics.enabled` (default **false**) | `api_keys` | `/metrics` Prometheus text for an admin key |
| `backups` | `backups.enabled` (default **false**) | | Scheduled backups (manual backup/restore is core) |

### Pieces (no switch; present unless cut with `--without`)

`logs` (activity log, owner's Logs screen), `sessions` (devices list),
`jobs` (Jobs screen), `maintenance`, `settings` (owner's Settings screen),
`appearance` (themes), `shortcuts`, `openapi` (`/api/api.json`, docs pages),
`about` (About screen).

### Core (always present)

Users and roles, login links, session cookies, the owner rule, CSRF, rate
limits, error pages, static asset serving, `manage backup` / `manage restore`,
the config loader, the CLI, the scripts, Docker packaging.

## Where each feature is specified

| Feature / piece | Section |
|---|---|
| login links, sessions, owner, invite links, passwords, two_factor | `03-auth.md` |
| api_keys, mcp, portal | `04-api-keys-mcp.md`, `11-ops.md` |
| files | `06-files.md` |
| webhooks, logs, jobs, maintenance, metrics, backups | `08-background.md` |
| settings | `09-config.md` |
| appearance, shortcuts, about | `10-frontend.md` |
| openapi | `05-http.md` |

## Implementation notes

| | Go | Python |
|---|---|---|
| Framework | Fiber v3 | Starlette + uvicorn |
| Storage | bbolt, one file; records sealed while `server.encrypt_at_rest` is on (default) | SQLite, one file; the same switch and default |
| Ships as | container, and a portable binary with the frontend embedded (`go:embed`) | container; runs from the checkout |
| Admin CLI | the same binary, `myapp manage ...`; talks to a running server over the control socket | `python -m app manage ...`; opens the database directly (no control socket) |
| Feature markers | `//` | `#` |

## Known limits

State these to the user rather than letting them be discovered in production.

- **HTTPS is not this server's job, and nothing works safely without it.**
  Login links, session cookies, and API keys are all bearer credentials;
  `secure_cookies` only tells the browser not to send the cookie over plain
  http, it encrypts nothing. Keep the backend's plain-http port reachable only
  by the TLS proxy (`server.host: 127.0.0.1`, `docker.bind_address:
  127.0.0.1`). There is no TLS in the app: it expects a reverse proxy in front.
- **An API key is a bearer credential.** Anything holding it is that account,
  at that key's role, until the key is revoked or expires -- there is no
  second factor and no origin binding. That is what a key is for, but it means
  the admin key listing is a real answer to "what could get in right now", and
  worth looking at rather than assuming.
- **An invite link is a bearer credential for a group.** Anyone holding it
  can join until the places run out, and can sign in as any account it made
  that has no PIN.
- **A password digest is a bearer credential on the wire.** HTTPS is what
  protects it.
- **Rate limiting has three budgets, and static files have none.** Each address
  gets `server.rate_limit_max` for most requests, a separate
  `server.rate_limit_signin_max` for signing in and for the invite-link calls,
  and `server.rate_limit_upload_max` for the pieces of an upload.
  Files the page loads are not counted, because `index.html` alone pulls in
  over twenty, all `no-store`. That leaves them unlimited here: a flood of them
  costs a read and a gzip each, with no database involved, so anything exposed
  to real hostility should have a limit on the proxy in front too. The sign-in
  budget is a backstop, and the per-account and per-address attempt counters
  are what actually stop guessing. Everyone behind one office network shares an
  address, so a group joining together can hit it: raise
  `rate_limit_signin_max` for that rather than the general budget.
- **Rate limiting counts by IP, not by key.** A key called from many hosts is
  not throttled as one caller, and several keys behind one NAT share a budget.
  The limiter runs before the request is authenticated, which is what keeps an
  unauthenticated flood cheap to refuse; keying it on the actor would mean
  doing the database lookup first.
- **The attempt limits and the PIN lockout are in memory**, like the rate
  limiter: a restart clears them, and with several processes each keeps its own
  count.
- **Losing the secret key loses the data** when at-rest encryption is on. It
  is in the secret key file, which `manage backup` leaves out on purpose: keep a
  copy somewhere safe, apart from your backups.
- **Rotating the key re-wraps file keys, not file data.** Someone holding the old
  secret key and an old copy of the database can still open files from that time.
  If both have leaked, rotating is not enough: the files have to be uploaded again.
- **A backup's database and files are not from one instant.** A record without
  its file answers 404, and a file without a record is removed by the `files` job
  a day later.
- **Backups hold every file, in full.** Scheduled backups are full copies on the
  same disk, so `backups.keep: 7` means about seven times the storage. Lower it, or
  copy backups elsewhere, before uploads get large.
- **Sessions in backups.** Backups hold each session's IP address and user
  agent, for as long as the backups are kept.
- **Nothing stops an upload on a nearly full disk.** The quota is per account, so a
  full disk shows up as a failed piece. An admin sees what is free under the
  everyone's files switch, from `GET /api/admin/storage`, but nothing acts on it.
  Set `files.quota_bytes_per_user` with the disk in mind.
- **An abandoned upload holds its quota.** The Files screen gives up its own failed
  uploads, but one left by a closed tab counts until the `files` job removes it.
- **A download cannot resume.** There is no Range support, so an interrupted
  download starts again.
- **A webhook can arrive twice, or late.** Delivery is at least once and in no
  guaranteed order, and a new event can wait up to a minute behind a run already
  going. Six failures over about fifteen hours and it is given up on, until the
  owner presses **Resend** on the Webhooks screen. That queues a new delivery with
  the same body, so its `id` still names one event for a receiver that keeps track,
  while `X-Webhook-Delivery` is new. The job works through deliveries one at a time, so a
  receiver that hangs costs `webhooks.timeout_seconds` each, at most 50 a run.
- **`manage` does not fire webhooks.** Only the HTTP routes and MCP tools do.
- **Log search is a scan.** Listing days reads every line once per file and
  caches the counts; a search, or a page of a day, reads the day's lines
  again, decrypting each. Fine for the thousands-to-low-millions of lines a
  small app makes; past that, ship the downloaded JSON lines to a real log
  store instead of growing this one.
- **The log can drop lines under load** rather than slow requests down (the
  count shows on the Logs screen), and a 429 from the rate limiter is not
  logged at all -- the limiter runs first, so a flood stays cheap.
- **A reference does not always find a line.** A 5xx on a path the request log
  skips (the log's own routes, `/metrics`), or from something outside it
  (the actor loader, the rate limiter), has its `request_id` on stdout only.
- **The log records personal data** -- IP addresses, user agents, what each
  person clicked. Tell the people using the app, and keep `retention_days`
  no longer than needed.
- **`language.yaml` is public.** It is served to anyone at `/api/language`,
  signed in or not, because signed-out pages need text too. Never put
  anything sensitive in it.
- **Jobs run only in the server process,** and only there: `manage` commands do
  not start them, and a stopped server runs nothing.
- **A live hub does not span processes.** Live streams are memory in one
  process, so with several processes an event reaches only the clients of the
  process that made it, and `/metrics` counts only its own requests.
- **Outside Docker there is no sandbox.** A bare process or portable build runs
  with the user's own permissions -- none of Docker's read-only filesystem,
  dropped capabilities, or pid limits apply. Fine for development, an internal
  box or a demo; not what should face the internet. Say this rather than
  letting someone assume it is as protected as the container.

## Why

- **No signup, links first (OVR-1).** An admin minting a new link replaces the
  forgot-password flow: less code and no reset-flow attack surface, at the cost
  of needing an admin or shell access when someone loses their session; the
  full reasoning is in `03-auth.md` Why.
- **Why the server holds so little app logic (OVR-2).** The goal is that the
  server does auth, storage, and file serving -- not rendering pages or owning UI
  state. It serves whatever is in `static/` unmodified except for gzip, and
  exposes the minimum JSON API to make the auth model usable from a browser. How
  the admin panel looks lives in `static/js/`. When adding features, put new
  server logic in new files (one concern per file) and keep rendering in
  `static/`. The layout exists to prevent a monolith; adding to the wrong file is
  how you get one anyway.
- **Search engines are told to stay out, twice (OVR-9).** These are private apps,
  so `robots.txt` disallows everything, which also stops polite crawlers fetching
  a login link that ends up somewhere public, and every response carries
  `X-Robots-Tag: noindex, nofollow`. Neither is a lock. A crawler that obeys
  `robots.txt` never fetches a page, so it never sees the header, and it can still
  list a bare address that someone linked publicly. Keeping a page private is the
  sign-in's job.
- Everything on by default: SKILL.md "Step 1b" (ProjectPortal can only manage
  what an app has).

- **What a switch does while it is off.** `invite_links`: the Invite links screen
  and PIN card are hidden, `/join` and every invite route answer 404, the MCP
  invite tools are unlisted, and links and PINs stay. `passwords`: the form is
  hidden, no password works, the hashes stay. `two_factor`: not offered or asked
  for, the secrets stay. `metrics` and `mcp`: the route answers 404 (both need
  `api_keys`). `webhooks`: queued deliveries wait. Nothing is deleted, so
  switching back on brings everything back.
