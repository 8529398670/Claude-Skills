---
name: python-webserver
description: Scaffold a new security-hardened Python web server on Starlette + uvicorn with link-based login (no open signup -- admins hand out login links -- one-time by default, or reusable a set number of times or until they expire -- or one multi-use invite link a whole group chat can join through), optional password login the owner switches on, optional two-factor sign-in, encrypted file uploads, every database record encrypted at rest in SQLite (one file per instance), API keys that reuse the admin/user roles, always-fresh gzip'd static assets, all UI text in a language.yaml file, a hardened Alpine Dockerfile + docker/run.sh with no docker-compose, scripts/run.sh and scripts/login.sh that report the real URL, paths and state, one config/config.yaml that configures the server and the Docker container (nothing reads environment variables), and one state directory convention (~/.config/APP/) holding the control database and one directory per isolated instance (tenant: its own database, files and log). Every feature is switched on by default, so ProjectPortal's Manage project can do everything there; one is left out only when the user asks. Use this whenever the user wants to start a website, web app, internal tool, dashboard, or API from scratch in Python -- trigger on "build me a webserver/website/web app", "new Starlette app", "Python backend with logins", "I need a simple internal tool with logins", "set up a Python backend with an admin panel", "scaffold a new app with Docker", or "I don't want a signup page, just let me create accounts myself". Also use it when asked to add a login system, an admin panel, invite links, API keys or programmatic/machine access, encrypted storage, or Docker packaging to a Python web project that has none -- trigger on "a link I can drop in our group chat so everyone can join", "let a script call my Python API", "API tokens with admin and read-only levels", "how do I authenticate a cron job against my app", "service account for CI", "add an MCP server/endpoint", "let Claude (Code) use my app", "add password login", or "add 2FA / two-factor / TOTP". Do NOT use it for a one-off script, a data pipeline, a CLI tool, or a project that already has its own auth/serving stack the user wants extended in its own style. This is the Python counterpart to the `go-webserver` skill -- pick that one whenever Go, golang, or Fiber is mentioned, or when the user needs one self-contained executable with no runtime at all.
---

# Python webserver scaffolder

This scaffolds one specific, opinionated kind of project: a Starlette app
whose only real jobs are proving who is logged in, storing data in SQLite
files (one per instance), and serving the HTML/JS/CSS that is the actual application.

The opinions below are already decided. Do not re-litigate them with the
user unless they raise one -- ask only about what is specific to *their*
project.

- **Links first, no signup form.** On first boot the server mints a
  random one-time login link and prints it to its own logs. Opening it
  shows a sign-in page; confirming there logs you in as admin and sets a
  secure cookie (opening alone spends nothing, so link previews cannot burn
  it). Admins mint more links for more people, and anyone signed in can
  mint a fresh one for their own account to sign in on another device.
  A link works once by default; whoever makes it can let it work up to N
  times or any number of times, until a chosen expiry or never, and cancel
  it later. That, plus the invite links below, is how every account starts.
- **Passwords are an option, off by default.** With `auth.passwords` on,
  someone already signed in can set a username and password. The owner
  switches it on in Settings and can block one account. The browser hashes
  the password (PBKDF2) and the server bcrypts that, so the server never sees
  it -- but HTTPS is still required, because the hash works as a password on
  the wire.
- **Two-factor sign-in, for whoever wants it.** An authenticator-app code plus
  recovery codes, asked for on every browser sign-in: password, login link and
  invite link alike. API keys are exempt. `auth.two_factor` is the owner's
  switch, on by default.
- **File uploads, encrypted.** Everyone gets a Files screen with progress, resume
  and undoable delete; only the uploader and admins can open a file. Files arrive in
  pieces under the normal body limit, each sealed as it arrives with the file's own
  key, so rotating the secret key touches no file data. `files.enabled` switches it.
- **Invite links for groups.** An admin can also make one multi-use link
  (`/join/<id>.<secret>`) to post in a group chat: each person types their
  name and joins as a `user`, up to a set number of places, until it expires
  or is switched off. Typing a name close to one that already joined through
  the same link offers "is this you?", which is how that person signs in on
  their next device; a person can set a PIN so nobody else holding the link
  can pick their name. Links die with their maker's admin rights, and
  one an admin key made dies with that key. `auth.invite_links`
  switches them and PINs.
- **Every account can mint API keys, at its own permission level.** A key
  carries the same admin/user/viewer role a person does -- one permission
  model, not two -- sent as `Authorization: Bearer <key>`. A key can never
  outrank the account that owns it. It cannot mint keys unless the owner, from
  a browser session, lets one of the owner's own admin keys do so ("Key
  minting" on the API keys card), or the key of a service account
  (ProjectPortal's own, made by **Connect** on the Account screen (in control too) or
  `manage portal-connect`); every key it mints records it, is capped at its
  account's role, and is revoked with it, down the whole chain. Any key can
  rotate its own secret. An admin
  key can create accounts and hand out login and invite links. A key makes a login link for
  its own account only once that account switched it on for that key, from a
  browser session ("Sign-in links" on the API keys card); its links work once,
  for 15 minutes. Off, the default, a key never turns itself into a session.
  Every link records the key
  that made it, and revoking or deleting the key voids the ones still unused.
  That is what lets a cron job, a CI pipeline, or a sidecar call the app.
- **The same keys speak MCP at `/mcp`.** An agent such as Claude Code uses the
  app through a key, at that key's role: admin tools are invisible to a
  user-scoped key, a browser session is refused, and no tool manages API
  keys. Agents can create accounts, hand out login and invite links and sign
  devices out. Every route a key may call has a tool (a test holds them
  to it), file bytes go over the HTTP routes, and `config/mcp.json` lists the
  tools for anyone wiring an agent up. Stateless JSON-RPC over POST, written by
  hand -- no SDK, no SSE, no sessions. `server.mcp: false` removes it.
- **Webhooks tell other systems what happened.** The owner adds endpoints on a
  Webhooks screen (in each instance, as its seat). Events go through a durable outbox, signed with HMAC-SHA256 and
  retried with backoff, and an endpoint can only be a public `https` address, checked
  again on the address actually dialled. `webhooks.enabled` switches it.
- **Failures look right.** A browser gets a styled error page, and scripts keep their
  JSON. Every list in the API is paged, and nothing here is meant for search engines:
  `robots.txt` and an `X-Robots-Tag` header on every response say so.
- **A viewer role, and accounts that expire.** `viewer` ranks below `user`
  (and `instance_admin` ranks above `admin`, inside an instance):
  its sessions and keys may read and nothing else (one middleware answers 403
  `view_only`), and the page hides what it could not do. An admin can give an
  account an expiry; past it the account counts as disabled at once, and
  housekeeping disables it and revokes its access. `/api/me` reports
  `contract` and `capabilities` (see "Portal contract" below, v4).
- **The first admin is the owner.** Any admin can permanently delete an
  ordinary user; only the owner can delete, disable, sign out, or hand a
  login link or key for another admin, and nobody can do any of that to the
  owner from the web. Ownership is a marker,
  not a third role, and moves only from a shell (`manage transfer-owner`).
  The owner's own account lives in control (`control.db`) and has a seat in
  every instance (below). Deleting an account takes its sessions, links, and
  keys with it; an admin key may do it, and its MCP tool is marked destructive.
- **Instances: isolated tenants in one server.** One server hosts several
  instances of the app. Each is a closed world with its own database,
  accounts, keys, files and activity log, sealed under its own key, and
  nothing inside one can tell another exists. Instances are always on: a
  server with one instance behaves as it did before, and the only addition is
  the owner's **Instances** screen (create, rename, limits, sign-in overrides,
  instance admins, archive and restore, download, Open).
  - **The credential picks the instance.** Every credential is
    `<scope>.<id>.<secret>`, with the scope an `iid` or `c` for control (the
    owner's own account). Never the URL, a header or the body.
  - **Roles.** The owner holds a seat in each instance: an admin with no
    password, PIN, two-factor or login link of its own, reached with Open.
    `instance_admin` is appointed by the owner only and acts on `admin` and
    below inside one instance. Settings, backups, webhooks, the portal
    connection and other instances stay the owner's.
  - **Code reads the request's own database.** `get_store(request)`, never a
    global handle. Jobs run once per scope, and in-memory state is keyed by
    scope.
  - **State.** `control.db` plus `instances/<iid>/{app.db,storage,logs}`
    under the app dir. Backups are format 2 (control and every instance); one
    instance exports on its own and goes back with `manage restore-instance`.
    A pre-instance app moves into one instance on its first start.
  - **Config:** `instances.*` in `config.yaml` (two-factor for the owner,
    purge delay, open-database cap, default limits).

  See "Instances" in `references/architecture.md` for the design, and "Portal
  contract" below for what the portal sees (control keys, `scope`,
  `portal_key`).
- **Every record is encrypted at rest.** SQLite is the file, but models store
  JSON records through one layer (`app/core/db.py`) that XChaCha-encrypts
  each one with the key of the instance it belongs to (derived from the secret key). No model has to remember to; none can forget.
- **The server stays thin.** Business logic and rendering belong in
  `static/js/`. The Python side is auth, storage, and file serving. Resist
  adding server-side templating.
- **Everything is modular.** One concern per file under `app/`. When
  something grows, add a module -- never let a file become the monolith the
  layout exists to prevent.
- **No build step, ever.** Plain browser JS and CSS. No npm, no bundler, no
  transpiler, no JSX. Third-party libraries are downloaded once into
  `static/vendor/` and served from there, never pulled from a CDN at runtime.
- **All UI text lives in `config/language.yaml`.** No user-facing string is
  hardcoded in HTML or JS.
- **Bootstrap 5 + Bootstrap Icons, light mode by default.** Vendored in
  `static/vendor/`; a sidebar of screens, one shown at a time. Hard rules,
  kept by a test: Bootstrap's grid (`.row` / `.col-*`), utilities and
  components for everything they cover; mobile first (the phone is the base,
  wider screens only add); a table takes the most room on its screen unless
  there is a good reason; Bootstrap Icons unless none fits; URLs are nested
  paths (`/admin/users`), never `#screen` or `?key=` on a page. See "Hard
  rules" in `references/frontend.md`.
- **Docker, never compose.** One hardened Alpine image, one `docker/run.sh`.
- **`scripts/run.sh` just makes it run** outside Docker, from the
  checkout: it stops the copy it started last and starts a fresh one in the
  foreground (creating or updating `.venv` first), and says what is really
  happening -- the URL, config file, app dir, whether the database is new,
  which process holds the port if it is taken -- then `Ready: <url>` once it
  answers. With arguments it is the admin CLI instead and leaves the running
  server alone (`scripts/run.sh manage list-users`). **`scripts/login.sh`**
  prints a clickable login link for the owner (user 1) from whichever
  deployment is live -- the local server or the docker container -- and says
  which, then exits. With neither running it prints the link and starts the
  local server right there in the foreground, so Ctrl-C stops it; on a first
  start the server prints the owner's link itself. `--no-start` only writes
  the link into the database, and `--background` starts the server detached
  (log in `.run/server.log`, `scripts/run.sh stop` stops it) and exits, which
  is the one to use from a non-interactive shell, where the foreground start
  would never return. `run.bat` / `login.bat` are the same
  on Windows.
  Run inside the skill's own `assets/template/`, they stamp a demo project
  into `~/.cache/python-webserver-demo/` (via `scripts/demo.py`) and runs
  that, so the template can be tried without scaffolding anything. The demo
  always listens on http://127.0.0.1:18492, so its browser tab stays signed in
  from one run to the next.
- **One entry point.** `python -m app` is the server, and the same command is
  the admin CLI (`python -m app manage ...`), the config tool, the
  healthcheck, and `version`.
- **One `config/config.yaml` configures everything** -- the server and the Docker
  container (image name, ports, mounts, resource limits). Nothing reads
  environment variables: not the Python code, not the scripts, and the
  container gets no `-e` flags and the image no `ENV`. The scripts ask the
  app for their values (`python -m app config shell server|docker`), so there is one
  YAML parser and one set of validation rules, and an unknown key is an error
  rather than a silently ignored typo. It holds no secret: the key that
  encrypts the database is in `config/secret.key` beside it (0600, gitignored,
  never baked into an image, mounted read-only into the container).
- **Settings change while the server runs.** The owner gets a **Settings**
  screen: config.yaml as a form, one field per key, with the help text taken
  from the comments in `defaults.yaml` and a badge saying when a change takes
  effect -- **Live** (at once), **Restart**, or **Scripts** (read by
  `docker/run.sh`). Saving rewrites only the changed values in place, so every
  comment in the file survives, and is refused if the file changed since it
  was loaded. The server also polls config.yaml every two seconds and applies
  a hand edit (or `python -m app config set key value`); an edit that does not
  validate is reported and ignored, and the server keeps running on the last
  good version. Each key's apply mode is a `[live]` / `[restart]` /
  `[scripts]` tag in `defaults.yaml`'s comments.
- **Everything is logged, and only the owner reads it.** Every request
  (who, from where, what, status, time), every sign-in and admin action, and
  what people do on the page (screens, clicks, form submits by field name,
  undo/redo, JS errors, failed calls, device details at sign-in) go to an
  activity log, one file per UTC day, encrypted with the database's key: the
  control log in `<app dir>/logs/` and each instance's in its own
  `instances/<iid>/logs/`. The owner gets a **Logs** screen (an instance admin
  reads only their own instance's): one collapsible block
  per day, a search box with `kind:` `user:` `status:5xx` filters, live
  tail, download, delete. Other admins, API keys and the signed out get 404.
  Retention is `logs:` in config.yaml (days kept, total size with oldest-day
  recycling, part size, gzip after N days), applied hourly. Login links, key
  secrets, PINs, passwords, codes and anything typed are never written.
- **Background work is a job.** `purge`, `prune-logs` and `backup` are registered
  in one place, run once per scope (control, then each active instance), due times live in the database so a restart neither repeats nor
  skips them, and the owner's **Jobs** screen shows how each last went and can
  start one. An exception is that job's failure, never the server's.
- **People can see and end their own sessions.** The Account screen lists each
  device with where it signed in from, and ends any of them but this one.
- **Every request has a reference.** 16 hex characters in `X-Request-ID`, on
  the log line, and in a 5xx body, so a quoted reference finds the line that
  says why. `/api/ready` answers "can this instance serve" for a load balancer,
  and `/metrics` is Prometheus text for an admin API key, off by default.
- **Maintenance mode.** `server.maintenance` is `none`, `read_only` or `full`,
  applied live from Settings. Everyone but the owner's browser session gets a
  503 with `Retry-After`: a page in a browser, JSON for a script.
- **An API reference written from the code.** Each route is declared once,
  as a typed handler (`@route`) beside its code: a summary, who may call it,
  and the msgspec types of what it takes and gives back, with the limits and
  400 messages in `Annotated[..., Meta(...)]`. Those types also parse and
  check every request before the handler runs, and are the input schema of
  the route's MCP tool. `scripts/api_docs.sh` writes
  `config/api.json`, `config/mcp.json`, `config/api.md` and
  `config/mcp.md` (the routes and the tools as tables) from those and the registered MCP tools. Nobody edits them by hand: a
  test fails while one is out of date, or a route has no docs, and every reply
  the route tests see is checked against its docs. `GET /api/api.json`
  hands the spec to anyone signed in. The API keys and MCP cards link to the tables too: the repository's copy when `app.repo` is set, else the server's own `/docs/api` and `/docs/mcp` pages, which render them.
- **Live screens.** A screen stays up to date with what others do, with no
  polling: the server calls `request.app.state.changes.tell( scope , "jobs" )`
  where something changes, and the page says `Changes.watch( "jobs" , { screen ,
  refresh } )`. The server sends only the topic's name, a nudge, and the screen
  reads its list again the way it always does. One stream per tab
  (`GET /api/changes`) carries every topic, and it closes while the tab is
  hidden. The Jobs screen is the worked example.
- **Live updates are server-sent events, by hand.** A hub with a client cap, a
  small dropping queue per client, a heartbeat and an auth re-check every 15
  seconds. Live screens and the Logs screen's live tail run on it, and a stop
  ends open streams first so they never delay it.
- **One directory holds all state.** `control.db` and, per instance,
  `instances/<iid>/` (`app.db`, `storage/`, `logs/`) live in
  `~/.config/<slug>/` (move it with `server.app_dir`; the container always
  uses `/app/data`). Never write state relative to the working directory.

## When this template does not fit

Say so rather than scaffolding the wrong thing:

- A CLI tool, a data pipeline, a worker, or a library with no HTTP surface.
- A project that already has its own framework, router, auth, or
  deployment style the user wants extended -- extend that instead of
  introducing a second incompatible pattern.
- A need for real self-service signup or OAuth/SSO. This template's whole
  point is avoiding those; passwords here are something a person adds after
  signing in with a link, not a way to register. If the user wants one, say so
  and adapt deliberately rather than quietly shipping magic links anyway.
  The same goes for machine access: the built-in API keys are bearer
  credentials tied to an account, not OAuth client credentials, JWTs, or
  per-endpoint scopes. If someone needs third-party apps to authorise against
  their app, that is a different system -- say so rather than stretching
  these.
- Something that needs SQL queries or joins over its data. Encrypted records
  cannot be queried; models look records up by key and scan the rest, which
  is fine for an internal tool and wrong for a reporting app. Either turn off
  `server.encrypt_at_rest` and give that data real tables (deliberately --
  see `references/architecture.md`), or use Postgres.
- Several servers on several hosts sharing one database. SQLite is a local
  file: one host, any number of local processes. Past that, Postgres.
- One self-contained executable that runs with no Python installed. Python
  cannot produce that portably; `go-webserver` exists for it.

## Step 1: Confirm the basics

You need three things before scaffolding:

1. **Project name** -- becomes the page title, the default `language.yaml`
   title, and (slugified) the Docker image/container name and the state
   directory `~/.config/<slug>/`.
2. **Target directory** -- the scaffold refuses to write into a non-empty
   directory rather than risk clobbering existing work.
3. **What the app actually does** -- enough to plan where features go
   (new route modules? new buckets? new pages?), even if you build them in
   a later pass.

## Step 1b: Choose the features

**Everything is on by default.** Pass `--features all` unless the user asks to
leave something out. Every app sits in ProjectPortal's catalog, and the portal's
Manage project tab can only do what the app has: an app scaffolded without
`invite_links`, for example, shows "Can't do from here: invite links" there.
Turning everything on is how a new app shows "Manage project: everything".

Do not interview the user about this, and do not trim the list because the app
seems not to need a part. Leave a feature out only when the user says so ("no
webhooks", "no file uploads", "a minimal app"). Then pass the rest by name, and say
in one line what was left out and that one `add-feature` run of the
`webserver-upgrade` skill brings it back. A feature left out is **cut out**: no
code, no screen, no routes, no settings.

What each one is:

| Feature | What it is for: the app... |
|---|---|
| `files` | lets people upload, attach, or share documents, images, or data |
| `api_keys` | **always on**: ProjectPortal manages every app through a key (see "Portal contract"); also what scripts, cron, CI and other services use |
| `mcp` | should be usable by Claude or another agent (brings `api_keys`) |
| `webhooks` | has to tell another system when something happens |
| `invite_links` | is joined by a group: "a link for our chat", a class, a team, a club (includes PINs) |
| `passwords` | has people who want to come back without asking for a new link |
| `two_factor` | has real accounts: anyone besides the owner, or anything reachable from the internet |
| `metrics` | is watched by Prometheus, Grafana, or similar (brings `api_keys`) |
| `backups` | holds data worth keeping in a long-lived deployment and should back itself up on a schedule |

`api_keys` can never be left out, even when asked: the portal's Connect card,
service account and contract routes are all part of it, so `scaffold.py` adds it
even to `--features none`.

Sign-in links, session cookies, users, and `manage backup` and `manage restore` are
the core, in every project: `backups` is only the schedule, because a project should
never be without a way to back up by hand. The
activity log (`logs`), the devices list (`sessions`), the Jobs screen (`jobs`),
`maintenance`, the Settings screen (`settings`), `appearance`, `shortcuts` and the
API spec (`openapi`) and the About screen (`about`) come with every project too.
Cut one with `--without` only when the user asks for a smaller app.
Instances are not a feature: they are always on, and cannot be cut.

Say "Features: all" in one line (or what was left out, at the user's request) and
go straight on to scaffolding. The user can correct you at any point, and doing so
needs no rescaffold.

## Step 2: Scaffold

Run the bundled script rather than retyping files -- it does the copy and
placeholder substitution consistently and will not overwrite a non-empty
directory:

```bash
python3 <skill_dir>/scripts/scaffold.py <target-dir> "<project-name>" --features all [--repo URL] [--tests|--no-tests]
```

**Tests are off by default.** A new app gets none of the template's tests
unless the user asks for them ("with tests") or `~/.claude/skills/config.yaml`
says `tests: true`. Pass `--tests` or `--no-tests` when the request says which;
leave both out to take the config's default. Don't add tests to the app on your
own initiative either. The choice is stamped as `tests:` in `.skill-origin.yaml`.
Without tests, `app/tests/` keeps only the security and sign-in tests
(sessions, login and invite links, passwords, attempts, rate limit, API keys,
admin users, the config secret) and their support modules. The list is
`KEEP_WITHOUT_TESTS` in `scripts/prune.py`.


`--repo` is where the source will live, e.g. `https://github.com/you/app` (an ssh
remote like `git@github.com:you/app.git` works too). Pass it whenever the user names
a repository or a GitHub account. It becomes `app.repo`, which the API keys card and
the About screen link to (`<repo>/blob/HEAD/config/api.json` for the API
reference). Left out, it stays empty and can be set later in Settings.

This copies `assets/template/`, replacing `{{PROJECT_NAME}}` and
`{{PROJECT_SLUG}}`, and writes the project's `config/config.yaml` (the
documented defaults, mode 0600), `config/secret.key` (a freshly generated key,
mode 0600), and `config/config.example.yaml` (the same defaults, for
committing). It installs
nothing, starts nothing, and creates no users -- so nothing happens on the
network or on disk that the user did not ask for.

`scaffold.py` also writes `.skill-origin.yaml`: the skill commit, name, port and
features this project started from. Commit it. The `webserver-upgrade` skill uses
it to bring later template changes into the project.

When you change `assets/template/`, add an entry to `UPGRADING.md` in this skill.

`--features` is `all` (the default from Step 1b), the list the user left after naming what to leave out, comma-separated, or `none`. It sets
those switches in `config/defaults.yaml`, so `config.yaml`, the example, and a fresh
clone all agree, and cuts the rest out with `scripts/prune.py`. `--without` cuts other
parts too. A feature that needs another brings it along and says so, an unknown name
stops before anything is written, and the summary prints what is on and what was left
out. What was cut is recorded under `pruned:` in `.skill-origin.yaml`.

The template carries markers saying which code belongs to which part: the top of
`scripts/prune.py` explains them. New code that belongs to one part needs one, and
`webserver-upgrade/scripts/check_features.py` proves the template still builds and
passes its tests with every part alone and every part removed.

Each project also gets **its own port and its own session cookie name**:
`scaffold.py` picks a random free port in 20000-39999 for `server.port` and
`docker.host_port` (it prints it -- use that wherever this file says
`<port>`), and `server.cookie_name` is `<slug>_session`. Both are needed:
browsers share cookies across every port on `localhost`, so two projects
that both used `session` would keep signing each other out no matter which
ports they ran on. Do not reset either to a shared value.

### What you get

```
<target-dir>/
  config/
    config.yaml               # THE config: server, docker -- no secret
                              #   (written by scaffold.py; gitignored, 0600;
                              #   editable live from the Settings screen)
    secret.key                # the key that encrypts the database (written by
                              #   scaffold.py; gitignored, 0600) -- back it up
    api.json                  # the API reference, as OpenAPI 3.1
    mcp.json                  # the MCP tools
    api.md                    # every route, as tables to read
    mcp.md                    # every MCP tool, as tables to read;
                              #   scripts/api_docs.sh writes all four from the code
    config.example.yaml       # every default -- commit this; a fresh clone
                              #   copies it to config/config.yaml
                              #   (`python -m app config example` regenerates it)
    defaults.yaml             # every config key, documented and tagged
                              #   [live] / [restart] / [scripts] -- the defaults
    example_header.yaml       # the note config.example.yaml starts with
    language.yaml             # every user-facing string in the app
  app/
    requirements.txt          # pinned; every dependency ships Alpine wheels
    __main__.py               # `python -m app` dispatch: serve | manage |
                              #   config | health | version
    main.py                   # wiring only: config, assets, db, routes, uvicorn
    manage.py                 # the admin CLI (opens the database directly)
    core/
      config.py               # locate, strict-parse, validate, resolve paths/URL
      config_secret.py        # secret.key, and moving an old key out
      config_live.py          # the running config, Settings saves, and the
                              #   2-second watcher -- one validate-then-apply
      yaml_edit.py            # rewrite one value, keep the comments
      config_schema.py        # keys, types, help, [live] tags
      config_command.py       # `config init|example|secret|migrate|check|set|
                              #   shell server|docker`
      layout.py               # the container image's pinned paths
      encryption.py           # the ONLY module that touches crypto
      db.py                   # SQLite record store, encrypt-on-write, and the
                              #   schema version and the list of migrations
      backup.py               # `manage backup` / `restore`, and the schedule
      instances.py            # registry, pool of open databases, the per-instance
                              #   root keys; instances_migrate.py: a pre-instance
                              #   app moves into one instance
      instance_export.py      # one instance out; restore_instance.py: and back
      rotate.py               # `manage rotate-key`: re-encrypt onto a new key
      server_lock.py          # how restore and rotate know a server is running
      security.py             # sessions + API keys -> one Actor and the request's
                              #   own Store, the control allowlist, guards
                              #   (incl. RequireAPIKey for /mcp, RequireOwner
                              #   for the logs), CSRF
      middleware.py           # CSP + security headers, rate limit (static files
                              #   exempt, sign-in has its own budget), JSON errors
      logs.py                 # the activity log: entries, redaction, the
                              #   rotating writer thread, read/search/prune
      request_log.py          # one activity-log entry per request
      request_id.py           # X-Request-ID, made here for every request
      metrics.py              # /metrics: the counters and their middleware
      jobs.py                 # background jobs: the registry and the tick
      housekeeping.py         # the template's jobs: purge, prune-logs, backup
      sse.py                  # server-sent events: format, hub, EventStream
      changes.py              # live screens: Notifier.tell( scope , topic ), GET /api/changes
      webhooks.py             # the outbox's sender, signing, and the address guard
      error_page.py           # the page a browser gets when a page load fails
      graceful.py             # starting uvicorn, and stopping in the right order
      static_files.py         # gzip'd text revalidated by ETag every load, long-cached images
      live_reload.py          # server.live_reload: tells open pages about a change to static/
      assets.py               # configured static dir/language file, or bundled
      language.py             # loads language.yaml, serves it as JSON
      bootstrap.py            # first-run admin + printing links as full URLs
      healthcheck.py          # `health`, the container HEALTHCHECK
      maintenance.py          # server.maintenance: what each mode leaves open
    models/                   # users.py, sessions.py, login_tokens.py, api_keys.py,
                              #   invite_links.py, pins.py, passwords.py,
                              #   two_factor.py, sign_in.py, attempts.py, jobs.py,
                              #   webhooks.py, files.py
    mcp/                      # protocol.py: the /mcp JSON-RPC protocol
                              # registry.py: Tool, mcp_tool, Refusal
    routes/                   # __init__.py (the route list, from the declarations)
                              #   + one module per group, each handler with its
                              #   @route(...); mcp_tools.py (the tools' calls),
                              #   logs.py (the owner's log API, page events, audit()),
                              #   owner_instances.py and instance_limits.py (the
                              #   owner's Instances routes, limits, overrides),
                              #   sessions.py, jobs.py, webhooks.py and metrics.py
    tests/                    # only with --tests; stdlib unittest: python -m unittest discover app/tests
  static/
    index.html                # placeholder account + admin UI, fully data-i18n'd;
                              #   Bootstrap navbar + sidebar, one screen per view, toasts
    css/style.css             # overrides on top of Bootstrap: color tokens, shell
    js/theme.js               # themes and their worked-out colors, applied before first paint
    js/themes_editor.js       # Appearance screen: own themes, admin defaults, color pickers
    js/nav.js                 # sidebar: shows the screen the URL's path names
    js/undo.js                # Ctrl+Z / Ctrl+Y history every screen records into
    js/shortcuts.js           # every shortcut; the per-user Shortcuts screen
    js/track.js               # sends what people do on the page to the log
    js/logs.js                # the owner's Logs screen
    js/jobs.js                # the owner's Jobs screen (live, through changes.js)
    js/instances.js           # the owner's Instances screen, Open, and the seat's way back
    js/sessions.js            # the Account screen's list of sessions
    js/fresh.js               # asks again on coming back to a tab; moves the page onto a new build
    js/changes.js             # live screens: Changes.watch( topic , { screen , refresh } )
    js/live.js                # server.live_reload: a stylesheet swaps in, any other change reloads
    js/qr.js                  # QR codes for 2FA and for login and invite links
    js/login_links.js         # how often and how long a login link works
    js/mcp.js                 # the MCP card: a key and setup for Claude and others
    js/dom.js, i18n.js, api.js, app.js, keys.js, files.js,
      join.js, pin.js, invites.js   # invite links: join page, PIN, admin panel
      password.js, two_factor.js    # password form and card; 2FA step and card
    vendor/                   # self-hosted libs: Bootstrap 5, Bootstrap Icons (see its README)
  scripts/
    run.sh, run.bat           # local run: (re)starts the server; with args, the CLI
    login.sh, login.bat       # the owner's login link, from whatever is live
                              # (starts the server right there if nothing is)
    api_docs.sh               # rewrites config/api.json, mcp.json, api.md and mcp.md
    contract_check.sh         # checks a live app against the portal contract (key on stdin)
    lib.sh                    # shared by run.sh and login.sh (sourced)
  docker/
    Dockerfile                # built with the project root as context
    build.sh, run.sh          # build the image; build + run the container
    restore.sh, rotate-key.sh # put a backup back; move to a new secret key
    lib.sh                    # shared by both (sourced)
  misc/vendor.sh              # downloads a library into static/vendor/
  .gitignore, .gitattributes, .dockerignore   # .dockerignore: what the build context leaves out
```

## Step 3: Build the actual app on top

This is the part specific to what the user asked for, so use judgment --
but stay consistent with the patterns already there:

- **A feature that was left off and turns out to be needed** is already in the
  project. Switch it on (Settings, or `scripts/run.sh config set files.enabled
  true`). Never rebuild something the template has, and never scaffold again to
  get it. Switching one off again keeps its data.
- **New screens** are a `<section class="view" data-view="name"
  data-path="/area/name">` in `index.html` holding a heading and one card per
  job, plus a sidebar link to that path (see `references/frontend.md`). A form and the list it fills are two
  cards. Never divide a card with `<hr>`. Settings for your own account are a
  new card on Account, not a new screen.
  Give each its own file in `static/js/` with its own `init()`, included
  from the HTML. Do not keep appending to `app.js` -- `keys.js` is the
  worked example.
- **Read `references/ui.md` before the first screen.** The app already has
  its own icon and color (`app.accent`, `app.initials`; a logo goes in
  `static/icon.png`), and every corner, shadow, gap and transition is a token
  in `style.css`. New CSS uses the tokens, never a hex color, a px radius or a
  shadow of its own, so a new screen matches the rest and follows the theme.
- **New user actions are undoable.** Anything that changes what the page
  shows or stores goes through `Undo.run( { label , do , undo } )` (or
  `Undo.record` once it has happened), so Ctrl+Z / Ctrl+Y cover it. Deletes
  and other changes not obvious on screen add `toast: true` (a toast with an
  Undo button); a form calls `Undo.saved( form )` after saving. Deletes are
  soft and restorable on the server, so they need no confirm dialog; revokes,
  logout and issuing a link or key stay out. See "Undo and redo" in
  `references/frontend.md`.
- **New text** goes in `config/language.yaml` and is referenced with
  `data-i18n="section.key"` (or `data-i18n-attr="placeholder:section.key"`).
  Never hardcode a user-facing string in HTML or JS. A missing or empty
  key hides its element -- that is the documented way to switch a label or
  a section off.
- **Handlers reach the database through the request, never a global.** Use
  `get_store(request)` (`app/routes/helpers.py`): it is the database of the
  instance the credential names, and a request bound to none answers 500
  rather than fall back to another. Functions that touch records take the
  `Store` as an argument, and nothing app-side keeps one at module level. A
  public route that reads a credential from its body binds first from that
  credential. Caches, live hubs and rooms that hold instance data are keyed by
  scope. The control scope reaches only the routes listed in
  `security.control_allowed`; a route the app adds answers a control
  credential 404 until it is listed there, which is correct for anything that
  needs instance data. See "Instances" in `references/architecture.md`.
- **New endpoints** get a new module in `app/routes/`, added to `MODULES` in
  `app/routes/__init__.py`, with each route declared by its `@route(...)`.
  Protection comes from the declaration (see "A new route"): no `role=` and no
  `access=PUBLIC` is anyone signed in, so it cannot be silently forgotten, and
  each route gets its own guards. The static catch-all stays last; it matches
  everything after it.
- **Never call the database or bcrypt directly from an async handler.** They
  are synchronous; call them as `await run(fn, ...)` (from
  `app/routes/helpers.py`), which runs them in a worker thread. A direct call
  stalls every other request while it waits.
- **Default new features to "any signed-in user."** Admin status in this
  template means "can decide who gets in," not "can use more features."
  Only gate something on admin if the user specifically asks. If a feature
  needs to list other people, use the existing `GET /api/team` rather than
  the admin-only user list.
- **API keys need no per-feature work.** A key authenticates as its owner at
  its own role, so a route behind `RequireLogin` is reachable by any key and
  one behind `RequireAdmin` only by an admin-scoped key. Read permission
  through `actor_from(request)` (`actor.role`, `actor.is_admin`) rather than
  `actor.user.role`, which is the account's role and ignores a key that
  deliberately carries less. Add `RequireSession` to a route only when it
  must be browser-only, the way key management and your own password, PIN and
  two-factor are -- and to any new route that mints an API key. A new route
  that hands out a way in (a link, a code) records `actor.key_id` on it and
  voids it in `login_tokens.void_links_minted_by_key`, so revoking the key
  still ends it.
- **Every action is an API action and an MCP tool.** Whatever a person can do
  on a screen, a key can do over HTTP and an agent through `/mcp` -- except
  managing API keys, setting your own password, PIN or two-factor, reaching
  other people's files and the owner's screens, which need a browser session
  (`RequireSession`). So a feature's routes take API keys by
  default, and each one a key may call gets a tool made from the route itself
  (`mcp="name"` in its `@route(...)`). A route with no use to an agent (file bytes: MCP
  messages are JSON, and clients cap their size) gets `mcp_http="<why>"` in its
  `@route(...)` instead, and its tool hands back the address -- `files_start_upload`
  and `files_download_url` are the pattern. `app/tests/test_mcp_parity.py`
  fails until every key route is covered, and until each route's documented
  access matches what its guards really do. Then run `scripts/api_docs.sh`, which
  rewrites `config/mcp.json` (committed, linked from the MCP card as the MCP
  reference) with the rest of the API reference; `test_api_docs.py` fails
  while it is stale.
- **A new MCP tool** is `mcp="x"` in its route's `@route(...)`, with
  `read_only=True` / `destructive=True` as they apply, each tool line ending
  `# feature:mcp`. Its title is the route's summary (` (admin)` is added for an
  admin-only tool) and its description the route's description, then
  `mcp_note="..."` for words only the tool needs (other tools' names,
  `login_url`): one text, written once. `mcp_title`/`mcp_description` replace
  them only where a browser and an agent get different things
  (`files_download_url`). The tool runs the route's own handler (so
  make it a plain function, not a coroutine), the two doors share one set of
  rules and refuse in the same words, and its arguments are the route's
  request type, checked the same way: there is no schema to write. Give
  `call=` only to add to the reply (`call=with_login_url` adds `login_url`).
  `admin_only` is on by default for a `role=ADMIN` route; set
  `read_only`/`destructive` honestly, since clients use them to decide when to
  ask the person first.
- **A bulk version of a route** is `bulk=True` in its `@route(...)`, on a
  line of its own (not a `# feature:mcp` one). The table then mounts
  `POST /api/bulk/...` (the path less its `{params}`; `bulk_path=` for
  another) behind the same guards, plus the tool `<tool>_bulk`. It takes
  `{"items": [...], "shared": {...}}`, up to 100 items, runs the route's own
  handler once per item, and answers how each went (`BulkReply`).
  Use it where someone changes many of a thing at once: delete, restore,
  archive, move, label, disable. `@route` refuses it on a GET, a route with no
  `{id}`, a raw body, a tool with `call=` and a coroutine handler. See
  `app/apidocs/bulk.py`.
- **Log what matters, never what is secret.** Requests and page activity are
  logged for free. A new action worth an audit line (something changed,
  someone was let in or refused) calls
  `audit(request, KIND_ADMIN, "thing deleted", {"thing_id": thing_id})` (from
  `app.routes.logs`) where it succeeds -- ids and names in the detail, never a
  credential, a body or a typed value. It never blocks, so no `await run`.
  Part of the page that should not be tracked (it shows secrets, or reading
  it would fill the log) gets `data-no-track`.
- **New data** gets a bucket constant in `app/core/db.py` (added to
  `BUCKETS` so its table is created at startup) and a new module in
  `app/models/` with a dataclass and plain functions, matching `users.py`. Go
  through `store.put`/`get`/`all`/`update_value`/`delete_where` -- that is
  what keeps at-rest encryption automatic instead of something each model
  must remember. Anything that edits an existing record goes through
  `update_value`, which is atomic.
- **Data a person keeps** (their playlists, notes, settings) is registered
  for the portal's copy (`copy-from`, above) in the model's own module, so
  "Duplicate a person" copies it. Records with `user_id` and `name` take one
  call; records that point at other records get a copy function of their
  own, which finds an earlier part's copies in the id map; records shared
  between people (a game, a conversation) are registered as not copied, with
  the reason. Parts run in registration order, after the template's own:

  ```python
  from app.models.user_data import register_user_data, register_user_data_not_copied, register_user_data_records

  register_user_data_records("playlists", BUCKET_PLAYLISTS)
  register_user_data("entries", copy_entries)  # reads ids.get("playlists", old)
  register_user_data_not_copied("games", "shared with other players")
  ```

  Mirrors use the same parts: a `register_user_data_records` part is
  mirrored with nothing more. A part with its own copy function is mirrored
  only when it is registered with `mirror=` (a `MirrorPart` from
  `app.models.mirrors`: `fields`, `list`, `write`, `delete`;
  `sync.other(part, id)` finds the other side's copy of a record it points
  at); otherwise pass `not_mirrored="reason"`.

  `app/models/user_data.py` has the types, and `UPGRADING.md` a whole copy
  function. The module that registers must be imported at startup (a model
  a route module imports is). Leaving a kind of record unregistered means a
  duplicate starts without it.
- **A change to a stored record's shape** (a field renamed, split, or given a
  new meaning) gets a step at the end of `MIGRATIONS` in `app/core/db.py`, once
  the app has data anyone cares about. A new optional field or a new bucket
  needs nothing. `architecture.md` has the rules and an example.
- **User uploads** already have a home: build on `app/models/files.py` rather than writing
  a route that takes a body. Add a field to the record for what the file belongs to,
  and check it in `app/routes/files.py`.
- **New files on disk** go under the store's `storage_dir`
  (`<app dir>/instances/<iid>/storage/`), never a path relative to the
  working directory -- that changes depending on
  how the process was started, and would land outside what users back up.
- **New settings** get a key in `config/defaults.yaml` (with its default
  and a comment), a field on the matching section dataclass in
  `app/core/config.py`, a check in `validate()` if the value can be wrong, and
  -- if the server reads it -- a field on `Config` filled in by `load()`.
  Strict decoding means a key missing from the dataclass is rejected, so the
  two cannot drift silently. Never read `os.environ`, and never make
  a script read an environment variable instead -- add the value to
  `config shell` in `app/core/config_command.py`. See
  `references/configuration.md`.
- **Never import a crypto module outside `app/core/encryption.py`.** Add a
  function there instead. One file to audit is the entire point.
- **Never build HTML from strings containing user data.** Use `Dom.el`
  with `text:`, which is why that helper exists.
- **Nothing moves under the reader.** After a press, the page stays where it
  was. Build the new content first and put it in with `Dom.swap`; never clear a
  container and fill it after an `await`. Update the pressed control in place
  rather than rebuilding it. Scroll only through `Dom.reveal`. See "Nothing moves
  under the reader" in `references/frontend.md`.
- **Adding a library?** Run `misc/vendor.sh <url>` and reference
  `/vendor/<file>`. A `<script src>` pointing at a CDN is blocked by the
  Content-Security-Policy -- that is the policy working. Vendor the file
  rather than loosening the CSP.
- **New admin CLI commands** go in `app/manage.py` (a command that acts on
  accounts takes `--instance <iid|c>` like the others), calling the same model
  functions the routes use, so a rule (disabling kills sessions and pending
  links, the key ceiling) holds whichever door a change comes through. An
  operation that touches several buckets at once goes in one
  `store.transaction()`, the way `app/models/credentials.py` does.
- **New work on a schedule** is a job: `registry.register("name", 3600, fn)`
  next to the others in `housekeeping.register`. A job that touches app data is
  wrapped in `housekeeping.per_scope(manager, fn)`, so it runs once for control
  and once for each active instance with that instance's store, and one
  failing does not stop the rest. `fn` is an ordinary synchronous
  function, runs in a worker thread, and returns `(note, error)`: a few words
  for the Jobs screen and why it failed, empty if it did not. Raising counts as
  failing. Never start your own `asyncio` loop or thread for this: a job gets
  no overlaps, a due time that survives restarts, a place on the Jobs screen
  and a series in `/metrics` for nothing. It can be cut off when the server
  stops, so make it safe to run again from the start. `app/core/jobs.py`.
- **A new event** goes in the list in `app/models/webhooks.py`, and is sent with
  `request.app.state.webhooks.emit(name, data)` where the thing happens. Ids and names only in
  `data`, since it leaves the server, and never rename one once it has shipped.
- **A new route** is one declaration, next to its code: a request type (a
  `app.apidocs.Request` Struct), a reply type (a `Reply` Struct), and the handler
  `@route("POST /api/things/{thing_id}/rename", summary=..., tag=..., access=..., role=..., feature=..., errors=(...))`
  `def x(request: Request, body: XRequest) -> XReply:`. Each `{param}` is a `PATH` field. The
  guards follow from the declaration: the feature's switch (`FEATURE_GUARDS`), then
  `RequireLogin`, `RequireAdmin`, `RequireOwner` (`role=OWNER`, session-only too) or
  `RequireAPIKey`, then `RequireSession` for `SESSION_ONLY`; `use=[...]` adds Guard classes.
  `errors=` is only what the handler itself answers: the guards' and the request checks'
  statuses are added. A field marked `Annotated[int, PATH]` or `Annotated[str, QUERY]` comes from
  the URL, any other from the JSON body; `Meta(min_length=1, max_length=80)`, `Literal[...]`,
  `Meta(ge=0)`, `Meta(description=...)` and `Meta(extra={"error": "the 400 it answers"})` say
  the rest (`app/apidocs/reflect.py` lists them), a default makes it optional and `T | None`
  may be null. The framework refuses a bad request before the handler runs (malformed JSON, a
  missing csrf_token, an unknown field, a value that breaks a limit) and encodes the reply; the
  handler returns the reply or raises `Refused`. `admin.py` is the worked example. Then run
  `scripts/api_docs.sh`. `test_mcp_parity.py` fails until it has an MCP tool or an
  `mcp_http` reason (see above), and any route test when a reply has a field the docs lack
  or lacks one they promise. A route that changes something must not be a GET, or
  `read_only` maintenance will not stop it. One that sends bytes or a stream returns its
  Response, with `reply_type=...`.
- **Don't narrow account routes to the owner.** A route about one account (create, reissue a
  login link, role, expiry, disable, revoke access, delete, its keys, or an app's own
  per-account switch) is `role=ADMIN` and checks the ladder: `users.may_act_on` before it
  starts, or `users.may_act_on_tx` inside the write, mapped with `act_on_refusals`. Any admin
  then runs ordinary and viewer accounts, nobody touches the owner's, and only the owner
  touches another admin's. ProjectPortal works through an admin account of its own, never
  the owner's, so an owner-only guard on these routes locks it out: Rook (go-webserver) did
  that, and the portal got a bare 403 until its account routes moved to a ladder guard
  (`RequireAccountAdmin`). The owner guard (`role=OWNER`) is for what is the owner's alone,
  across the app: settings, everyone's keys, logs, webhooks.
  `app/tests/test_portal_conformance.py` fails when an account route stops doing this.
- **A new list route** takes a request based on `Page` (with `dir: Dir = ""` last, after
  its own `sort` Literal), answers a reply based on `Paged`, filled by `cut_page` or
  `sorted_page`, and its screen uses `Pager.load`: a plain `forEach` would stop at the
  first page.
- **A new page with a path of its own** needs a route before the catch-all, as
  `serve_login_page` has. There is no `index.html` fallback, so an unknown path is a 404.
- **New live data** is a `sse.Hub` on `app.state`, created in `build_app` and
  closed from the `on_stop` that `serve` passes to `graceful.run`, and a route that does what
  `logs.stream_log_changes` does: `hub.join()` (503 when it says `None`), then
  `sse.EventStream(hub, client, allowed, ...)`. `allowed` is the check to repeat
  every 15 seconds, and it is required, because a stream outlives the guard that
  let it in. Publish with `hub.publish(sse.event("name", data))`, or
  `sse.publish_from_thread` from a worker thread. Send "this changed" and let the
  page fetch, rather than a second copy of a read path. See "Live updates" in
  `references/architecture.md`, and `docker-and-deployment.md` for proxies.
- **A 500 you decide on** is `server_error(request, "what went wrong")`, never a
  bare status: the cause is what the log line shows when someone quotes the
  reference.
- **New work for another process** -- a cron job, an importer, a sidecar --
  can run `python -m app manage ...`-style code against the same databases
  (`control.db` and each instance's `app.db`): SQLite's WAL mode allows it
  alongside the live server. Go through the model
  functions, never raw SQL, so the rules and the encryption still apply.

## Step 4: Run it and verify the login flow

Do not scaffold and hand it over unverified. Actually exercise the flow:

```bash
cd <target-dir>
# in config/config.yaml: server.secure_cookies: false   (plain http on localhost only)
scripts/run.sh
scripts/login.sh   # from another terminal: a fresh owner login link
scripts/api_docs.sh  # the API reference, for the parts this project kept
```

(`scripts/api_docs.sh` uses the `.venv` that `scripts/run.sh` makes. Run it once
in a project scaffolded without some parts: until then its API reference still
lists them, and `test_api_docs.py` says so in an app with tests.)

(`scripts/login.sh` on its own also works: with no server running it prints
a link and starts one in that terminal, where Ctrl-C stops it. Add
`--background` to detach it instead.)

`scaffold.py` already wrote `config/config.yaml` and `config/secret.key`.
`scripts/run.sh` creates `.venv` and installs `app/requirements.txt` when needed (again
whenever that file changes), stops the server it started last
(`.run/server.pid`), and runs `python -m app` in the foreground, reading that
file. Run it again after a Python change. Before starting it prints the
resolved URL, config file, app dir, database (new or existing), and whether
static/ and language come from disk; it refuses to start -- naming the
process -- when something else holds the port, warns when `secure_cookies` is
on for a plain `http://` URL, and prints `Ready: <url>` once the server
answers. `scripts/run.sh config shell server` prints those same resolved
values, `scripts/run.sh manage paths` reports them too, and
`scripts/run.sh config check` validates the file. Any arguments make `run.sh`
a one-off: it runs `python -m app` with them and leaves the running server
alone. On Windows, `scripts\run.bat` does the same.

On a fresh database the server prints a one-time login link. Confirm, by
actually doing it:

- opening the printed `/login/<credential>` shows a sign-in page, and
  pressing the button logs you in and sets a cookie,
- `/api/me` reports the admin account,
- the admin panel creates a user and produces a working link for them,
- using the first link a second time fails (single-use), and so does a link
  replaced by "New link",
- a link made with **Works: 3 times** signs in three times and refuses the
  fourth; the user's row shows "Link: 2 of 3 used" in between, and
  **Cancel link** stops one made with **Any number of times / Never**,
- a POST without a `csrf_token` is rejected with 403 -- logout included.

Then exercise the API keys, because the interesting property is the ceiling
and it is the kind of thing that silently stops holding:

```bash
# in the UI: create one "user" key and one "admin" key, then
curl -H "Authorization: Bearer <admin key>" localhost:<port>/api/admin/users   # 200
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/admin/users   # 403
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/me            # role: user
```

The third line is the one worth reading: an admin who mints a user-scoped key
gets `"role":"user"` back, because the effective role is the lower of the two.
Also confirm a non-admin is refused when asking for an admin key, that a key
cannot mint a key (403, session required), that an admin key gets 201 from
`POST /api/admin/users` with a working `login_path`, that the admin's
keys get 403 from `POST /api/account/login-link` until "Sign-in links" is
switched on for them (then a link that works once), and that revoking a key kills it on the next request
and voids the unused link it made. `python -m app manage list-keys` works from a shell, with
the server running or not.

Then `/mcp` with the same two keys:

```bash
MCP='Content-Type: application/json'
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <user key>" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'                  # no admin_* tools
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <admin key>" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"admin_list_users","arguments":{}}}'
curl -s -o /dev/null -w '%{http_code}\n' -X POST localhost:<port>/mcp -d '{}'   # 401
```

A signed-in browser posting to `/mcp` gets 403, `GET /mcp` gets 405, and
`admin_set_user_disabled` on your own account or the owner comes back with
`isError: true`. To use it from Claude Code:
`claude mcp add --scope user --transport http <name> http://localhost:<port>/mcp --header "Authorization: Bearer <key>"`.

Then the delete rules, because they are permission checks that only show up
when someone is refused. Create a second admin B and a user C, sign B in, and
confirm: B can delete C (`POST /api/admin/users/<id>/delete`), B gets 403
deleting another admin or the owner, the owner can delete an admin, nobody can
delete themselves (400), an admin key may delete under the same rules, and B
gets 403 disabling or revoking the owner. A key's owner can
delete it (`POST /api/keys/<id>/delete`) and it gets 401 on the next request;
deleting an account kills its keys too. `manage list-users` marks the owner.

Then the invite links, because they are the one public way to create an
account. In the admin panel make a link with 2 places and open it in a
private window:

- the page asks for a name and nothing is created until you press "Join as
  ..."; you land signed in as a `user`,
- a second private window typing a close spelling ("alise" for "Alice") is
  offered Alice and can sign in as her -- set a PIN as Alice and that same
  step now asks for it, and 5 wrong PINs give 429 `pin_locked`,
- a third new name gets 409 `invite_link_full`, but a returning name still
  signs in,
- an admin is never offered, and a wrong secret, an expired link, or a
  switched-off one all answer 404 `invite_link_invalid`,
- an admin API key gets 201 from `POST /api/admin/invite-links`, and the link
  stops working once that key is revoked, while `POST /api/account/pin` still
  gets 403 (a PIN is a credential of your own), and
- `python -m app manage create-invite --user-id 1 --label "Test"` prints a
  working `/join/...` path.

Then passwords and 2FA, because the point of them is what they refuse. Turn on
`auth.passwords` in **Settings**, and on a user's account set a password:

- the signed-out page now has a password form, and the network panel shows only
  `password_digest` in the request, never the password,
- a wrong password, an unknown name and a blocked account all answer 400
  `invalid_login`; five tries at one name give 429 `login_locked`,
- turn on **Two-factor** and sign in again by password, by a new login link,
  and by an invite link: each asks for the code before it signs anyone in,
- a used code or recovery code is refused the second time,
- an invite-link claim on an account with a password and no PIN answers 403
  `use_password`, and
- `auth.passwords: false` makes `/api/login/password` answer 404, and turning
  it back on restores the password.

Then the logs, because the point of them is that nobody but the owner sees
them and nothing secret is in them:

- signed in as the owner, **Logs** is in the sidebar; today is open and
  shows your sign-in (`Sign-in`), the requests behind it, and `Page` entries
  for the screens you opened and buttons you clicked,
- `status:4xx`, `kind:auth,admin`, `user:<name>` and free words narrow the
  list; a day folds and unfolds; clicking a row shows its JSON,
- signed in as a second admin there is no Logs entry, and
  `curl -b <their cookie> /api/owner/logs/days` is 404 -- as is any API key,
  the owner's admin key included, and a signed-out request,
- with `server.encrypt_at_rest: false`, `grep` the login link's secret in
  `<app dir>/logs/*.jsonl`: it is not there (the path is `/login/…`),
- `scripts/run.sh manage logs` lists the days and
  `scripts/run.sh manage logs --day <today> --q kind:auth` prints entries, and
- "Prune now" with `logs.retention_days: 1` removes an older day file
  (copy today's to an older date to have one) and never today.

Then instances, because their point is what one cannot see of another. Turn on
two-factor for the owner first (`instances.owner_two_factor_required` refuses a
second instance until it is on, 403 `two_factor_needed`). On the Instances
screen create a second instance (its first admin's link is shown once), then:

- `scripts/run.sh manage list-instances` shows both, and `/api/me` for each
  says its own `scope`, with `instance.name` only for the owner's seat,
- Open signs the owner in as the seat of that instance (a hand-off: the
  control session ends), the seat has no password, PIN or two-factor
  (409 `owner_seat`), and **Back to Instances** returns,
- an account made in one instance is not in the other's Users list, the same
  username can exist in both, and a key or link from one answers 401 in the
  other (it names its scope),
- an `instance_admin` (appointed from the screen) acts on `admin` and below,
  gets 404 from `/api/owner/settings` and the Instances routes, and reads only
  its own instance's Logs,
- a limit set to 1 account answers 409 `instance_full` on the next account,
- Archive makes that instance's credentials fail like any bad one, and
  Restore brings it back unchanged,
- Download gives a `.tar.gz`, and `scripts/run.sh manage restore-instance
  --from <file> --yes` puts it back while the other instance keeps serving, and
- a control key (Connect in control) lists, creates and renames instances and
  appoints their instance admins, gets 404 from everything else, and create
  answers `portal_key`, whose account may reissue the new instance admin's
  login link.

Then what runs without anyone asking. The route tests in `app/tests` (with
`--tests`) cover the refusals; these need a real server:

- **Jobs** shows `purge` and the others as having run moments after the first
  start, and restarting within a few seconds does not run them again,
- with two sessions signed in, the Account screen lists both, ending the other
  gets it 401 on its next request, and no undo is offered,
- with two sessions signed in, ending one from the other and then clicking
  anything in the ended one lands on the signed-out page saying why, not on a
  banner reading "not authenticated",
- the Appearance screen switches the theme (without `appearance`, the navbar's
  button switches Default between light and dark, signed in and signed out, and with it there is
  no navbar button); a fresh browser opens light whatever the system is set to,
  and a choice survives a reload and follows the account to another browser;
  new, duplicate, rename and delete work and undo; a fine-tune color set
  unreadable is flagged and Reset brings back the readable one; an admin's
  change on "Defaults for everyone" reaches a user who has not changed their
  own list, and not one who has,
- double-clicking **Create login link** makes one account,
- **QR code** beside a login or invite link shows a code that scans to that link,
  and a new link hides the old code,
- dropping files on the Files screen uploads them, Cancel leaves nothing behind,
  and the bar under the upload field shows what is used of the quota,
- with `server.announcement` set, the banner shows within five minutes of coming
  back to an open tab; dismissing it sticks, and a changed message comes back,
- **Sessions** on a user's row lists their devices and can end one; another admin
  sees no addresses, and only the owner reaches the owner's,
- a failed webhook delivery has a **Resend** button that adds a new row and leaves
  the failed one listed,
- with `server.maintenance: full`, a browser that is not the owner gets the
  maintenance page and the owner's session still works, and an admin can make a
  key for a user on All keys that the user sees as made by them,
- `/api/api.json` is 401 signed out and 200 signed in,
- `/api/ready` is 200; with `metrics.enabled` on, `/metrics` is 401 anonymous,
  403 for a browser or a user key, and 200 for an admin key,
- a forced 500 shows a reference, and that reference pasted into the Logs search
  finds a line with a message,
- **Live** on the Logs screen makes no calls while the server is idle, shows a
  new request in about two seconds, and turns itself off within 15 seconds of
  that session being revoked, and
- SIGTERM with Live open exits in under two seconds.

Then the Settings screen, because it writes a file the server runs on
(`app/tests/test_settings_routes.py` covers the routes, and needs `httpx2`, which
Starlette's test client now uses; without it every route test file is skipped,
so install it before trusting a run):

- signed in as the owner, **Settings** is in the sidebar; another admin and
  any API key get 404 from `/api/owner/settings`, and the response never
  contains the key in `config/secret.key`,
- changing `server.rate_limit_max` and saving applies at once, and
  `git diff --no-index config/defaults.yaml config/config.yaml` shows only
  that value changed -- every comment kept,
- changing `server.port` shows "Saved. The server keeps running with ..."
  until `scripts/run.sh` restarts it on the new port,
- editing `config.yaml` by hand (or `scripts/run.sh config set logs.echo
  false`) is picked up within a few seconds, and a hand edit made while the
  form is open makes its Save answer "changed while you were editing" instead
  of overwriting it,
- `server.port: 0` written by hand is reported on the Settings screen and the
  log, and the server keeps running; Ctrl+Z after a save puts the old values
  back, and
- a `config.yaml` with `server.secret_key` in it (an older project) has the
  key moved into `secret.key` by the next `scripts/run.sh`, which says so, and
  the existing accounts still sign in.

`server.secure_cookies: false` matters locally: a `Secure` cookie is
silently dropped over plain http, so login appears to succeed and then does
nothing. That symptom is almost always this setting. Set it back to `true`
for anything served over https.

## Step 5: Ship it with Docker

```bash
cd <target-dir>
docker/run.sh                  # build, run, wait until healthy, print the URL
docker/restore.sh <file> [key] # put a backup back
docker/rotate-key.sh --yes     # move to a new secret key
docker/restart.sh              # restart it, no rebuild, wait until healthy
docker/logs.sh                 # follow its log (any docker logs flags)
docker/update.sh               # git pull (master/main, fast-forward), then docker/run.sh
scripts/login.sh --docker      # a fresh owner login link from the container
```

Every flag on the `docker run` comes from the `docker:` section of
`config/config.yaml` (plus `server.port` for the container side of the
published port), and the container reads the same file, mounted writable at
`/app/config/config.yaml` so the Settings screen can save it (in place --
the previous version goes to `<data_dir>/config.yaml.bak`), with
`config/secret.key` mounted read-only beside it. Inside the container the
`docker:` keys are read-only on the Settings screen -- they decide what
`docker/run.sh` mounts and chowns on the host, so they are edited there. `docker/run.sh` waits for the healthcheck, prints
`Ready: <url>` (or the container's last log lines if it fails), and on a fresh
database prints the owner's first login link straight from the log. On a fresh
clone there is no `config/config.yaml` (it is gitignored), so the first
`docker/run.sh` writes it and a new `secret.key`, and
stops, asking for a review of `server.secure_cookies`,
`server.trusted_proxies` (the Docker bridge gateway cloudflared connects from), and the published port before anything
starts.

This is where the real hardening lives: read-only root filesystem, all
capabilities dropped, no-new-privileges, non-root fixed uid, memory, CPU and
pid limits, restart policy. Use it for anything internet-facing or
long-running.

Before starting anything, `docker/run.sh` also proves the container can read
`secret.key` and `config.yaml` and write the data directory, and that both are really the
host's files -- a project outside the paths the Docker VM shares (colima
shares only your home directory) is refused with a clear message instead of
silently keeping its database inside the VM. Where the platform enforces host
file modes (colima's sshfs mounts), it prints the exact `chgrp`/`chown` to run.

The image and container names are `docker.image` and `docker.container`,
which default to the slug of the project name (Docker rejects uppercase
repository names); `scaffold.py` prints it.

To check backups, run `manage backup` with the server up (format 2: `control.db`
and every instance), stop it, and run `manage restore --from <file> --yes`. Tell the user a backup leaves `secret.key`
out unless they pass `--include-key`, and that it cannot be read without that key.

Day to day, account management belongs in the admin panel. The CLI is for
when nobody can get in, and works against the live container:

```bash
docker exec -it <project-slug> python -m app manage list-instances
docker exec -it <project-slug> python -m app manage list-users --instance <iid>
docker exec -it <project-slug> python -m app manage reissue-login --user-id 1
docker exec -it <project-slug> python -m app manage create-key --user-id 1 --name "CI" --role admin --days 90
docker exec -it <project-slug> python -m app manage delete-user --user-id 3 --yes
docker exec -it <project-slug> python -m app manage transfer-owner --user-id 2
docker exec -it <project-slug> python -m app manage create-invite --user-id 1 --label "Book club" --uses 20 --days 14
docker exec -it <project-slug> python -m app manage backup    # safe while it runs
docker/restore.sh data/backups/backup-<time>.tar.gz           # stops it, restores, starts it
docker exec -it <project-slug> python -m app manage restore-instance --from instance-<iid>.tar.gz --yes  # one instance; others keep serving
docker exec -it <project-slug> python -m app manage migrate-instances --dry-run  # plan the move of a pre-instance app
docker/rotate-key.sh --yes                                    # new secret key, same data
docker exec -it <project-slug> python -m app version
```

Report the login link back to the user -- they need it to get in, it is
shown once, and it is not recoverable.
`references/docker-and-deployment.md` covers the hardening flags, the TLS
expectations, running without Docker, and secret-key handling.

## Portal contract

ProjectPortal (`~/WORKSPACE/PROJECTS/ProjectPortal`) runs every app in its
catalog from outside, so every app built from this template speaks one
contract. **This section is the binding wire format.** The go-webserver and
python-webserver skills carry the same text, and ProjectPortal's
`CROSS_PROJECT.md` points here. Field names and codes are exact. A change is
made in both templates at once, and the version goes up.

The portal still never holds the owner's key. It works through a **service
account** of its own: the owner makes it with **Connect** on the Account
screen (in control or an instance), or with `manage portal-connect`. That keeps the owner's account out of
automation, and the logs say "ProjectPortal did this". Revoking the account's
keys cuts the portal off and takes everything it made with it. The owner may
let that service account make one-time login links for the owner
(`owner_sign_in`), so the portal's Join and Open sign the owner in as
themselves. It is off unless the owner switches it on, and only the owner can.
The cost: whoever takes over the portal gets the same way in.
`auth.portal: false` in config.yaml shuts the portal out while the server
runs: its routes answer 404, every service account's key stops being
believed, and `service_accounts`, `owner_sign_in` and
`instance_admin_sign_in` drop out of `capabilities`. Nothing is deleted, so
`true` lets the same key back in. Other API keys are not affected.

**Version.** `GET /api/me` answers `"contract": 4`. That is
`portalContract` / `PORTAL_CONTRACT`, and `webserver-upgrade status` reads it.
A v3 portal ignores the new fields, and its key keeps working after the app
moves to instances (see "Instances").

**Capabilities.** `/api/me` lists `capabilities`, each only while that part is
on. The portal turns each part on only when it is listed:

| Capability | Part |
|---|---|
| `viewer_role` | the viewer role (v2) |
| `account_expiry` | accounts that expire (v2) |
| `key_minting` | a key the owner allows makes keys for other accounts (v2) |
| `invite_links` | invite links, while switched on (v2) |
| `key_sign_in` | `POST /api/account/login-link` takes a key with `may_sign_in` (v2) |
| `service_accounts` | the portal's own account, Connect, `kind` on accounts |
| `key_grants` | `/api/me` says what the calling key may do |
| `error_codes` | every 4xx carries a `code` (always listed) |
| `key_rotation` | `POST /api/keys/self/rotate` |
| `admin_sessions` | `GET /api/admin/users/{id}/sessions`, while the `sessions` feature is in |
| `owner_sign_in` | `POST /api/portal/owner-login-link`: the owner may let the service account make one-time login links for the owner |
| `user_theme` | `POST /api/admin/users/{id}/theme`, while the `appearance` feature is in |
| `instances` | isolated instances: `scope` and `instance` on `/api/me`, and a control key that lists, creates and renames instances and appoints their instance admins (v4) |
| `instance_admin_sign_in` | the service account a control key made in an instance may reissue its instance admins' login links; listed while `instances` and API keys are on |
| `user_data_copy` | `POST /api/admin/users/{id}/copy-from`: copy one account's data to another in the same database (always listed) |
| `view_links` | `/api/admin/users/{id}/view-links`: read-only links that open an account with no sign-in (always listed) |
| `user_data_mirror` | `/api/admin/mirrors`: one account's data kept copied into another, one-way or two-way (always listed) |

**What `/api/me` says about the caller.**
- `owner` (bool) is the same as `is_owner`.
- `kind` is `"person"` or `"service"`, or `"owner"` for the owner's seat in
  an instance.
- `scope` is `"c"` for control (the owner's own account, and a control key),
  or the instance's `iid`. Inside an instance, `instance` is `{"id"}`, with
  `"name"` added only for the owner's seat.
- `role` and `account_role` may be `instance_admin`, which ranks above
  `admin` inside one instance.
- `skill` and `skill_commit` say which template and commit the app came from.
  They are read from `.skill-origin.yaml` when the app is built, and left out
  without that file.
- For an API key only, `/api/me` adds
  `"key": {"id", "name", "role", "may_mint_keys", "may_sign_in", "expires_at"}`.
  `expires_at` is left out when the key never expires.

**The routes.** "Admin key" below means an admin-role key, or an admin session.

| Call | Key | Answer |
|---|---|---|
| `GET /api/health` | none | up/down |
| `GET /api/me` | any | as above |
| `GET /api/admin/users` | admin | rows add `kind` |
| `POST /api/admin/users` | admin | `user_id`, `login_path`. `kind: "service"` is refused |
| `POST /api/admin/users/{id}/reissue-login`, `/role`, `/expiry`, `/disabled`, `/revoke-access`, `/delete` | admin, with the ladder | as in v2 |
| `GET /api/admin/users/{id}/sessions` | admin, with the ladder | `{"sessions": [{"id", "created_at", "last_seen_at", "ip", "user_agent", "label"}]}`; see "Devices" |
| `POST /api/admin/users/{id}/theme` | admin, with the ladder | `{"theme": Theme}` gives `{"ok": true, "theme_id": "..."}`; see "Shared theme" |
| `GET` / `POST /api/admin/users/{id}/keys` | admin with `may_mint_keys`, with the ladder | key rows / the new key and its `credential` |
| `POST /api/admin/keys/{key_id}/revoke` | admin with `may_mint_keys` | `{"ok": true}` |
| `POST /api/keys/self/rotate` | any key, viewers too | `{"credential": "..."}` |
| `POST /api/keys/{key_id}/rotate` | the owner's session, the owner's own key | `{"credential": "..."}` |
| `GET /api/owner/portal` | the owner's session | `{"accounts": [{"id", "display_name", "signs_in_owner", "keys": [...]}]}` |
| `POST /api/owner/portal/connect` | the owner's session | `{name?, days: 1-365, owner_sign_in?}` gives `201` and the key with its `credential` |
| `POST /api/owner/portal/disconnect` | the owner's session | `{user_id}` gives `{"ok": true, "revoked": n}` |
| `POST /api/owner/portal/owner-sign-in` | the owner's session | `{user_id, on}` gives `{"ok": true}`; `404` unless `user_id` is a service account |
| `POST /api/portal/owner-login-link` | a service account's admin key only | the usual login link reply (`login_path`, `expires_at`, ...) plus `user_id`, the owner's id; `403` `forbidden` until the owner switched it on |
| `GET /api/owner/instances` | a control key, or the owner's control session | `{"instances": [{iid, name, status, accounts, limits, auth_overrides, created_at, archived_at}], "legacy_credentials", "legacy_instance"?}` |
| `POST /api/owner/instances` | a control key, or the owner's control session | `{name, admin_name?}` gives `201` and `{"iid", "admin_user_id", "login_path", ..., "portal_key"?}`; see "Instances" |
| `POST /api/owner/instances/{iid}/rename` | a control key, or the owner's control session | `{name}` gives `{"ok": true}`; `404` for no such instance, `410` `instance_purged` |
| `POST /api/owner/instances/{iid}/admins` | a control key, or the owner's control session | `{user_id, on}` gives `{"ok": true}`: `on: true` makes the account `instance_admin`, `false` an admin again. `403` `service_account` for a service account, `404` for no such account or instance, `409` for the seat, `503` `instance_offline` with `Retry-After` while it is restored |

**The ladder: account routes are any admin's.** Nobody acts on the owner's
account. Only the owner acts on another admin's, and a service account counts
as an admin. Any admin runs ordinary and viewer accounts. Never narrow these
routes to the owner (see "Don't narrow account routes to the owner" in Step 3).

**Devices** (`admin_sessions`). An account's signed-in sessions, newest first,
for matching one person's accounts across apps. Times are RFC 3339.
`last_seen_at`, `ip`, `user_agent` and `label` are left out when unknown or
empty. Rows also carry `current` and `expires_at`, and the reply is paged like
every list (`limit`, `offset`, `total`, `next`). Nothing secret is in a row.
`ip` goes to the owner and to service accounts only; any other admin gets rows
without it. A viewer key gets `not_admin`, as on every admin read.

**Shared theme** (`user_theme`). The portal puts the theme a person picked
there on their account in each app. `theme` is the `Theme` schema in
`config/api.json`, checked as `POST /api/account/themes` checks a list's
themes (`400` otherwise). The app starts from the list the account sees now:
its own, else the admin's defaults, else the built-in themes. It replaces the
theme with the same `id` or adds it at the end (`400` once there are 40),
saves that as the account's own list, and makes it the account's pick. The
server does not know the built-in themes, so for an account that followed
them it saves the one theme with `themes_builtins: -1`, and the browser adds
every built-in theme to it. The audit log names the actor, as on every admin
action.

**Owner sign-in** (`owner_sign_in`). Listed while API keys are on. The owner
switches it on per service account: the switch on the Connect form, or the
account's switch in the card's status list (`POST /api/owner/portal/owner-sign-in`),
and Connect may set it with `owner_sign_in`. It is off until then. While it is
on, `POST /api/portal/owner-login-link` answers a login link for the owner that
works once and for 15 minutes, with `user_id` set to the owner's id here. A
person's key, an account that is not a service account, an account the owner
has not allowed, and a disabled one all get `403` `forbidden` (no new code).
The link is made with the key's lineage, so revoking the key voids it and signs
out what it signed in. Two-factor sign-in still asks the owner for a code. It
changes nothing else about a service account: it still cannot be signed into.

**Service accounts.**
- A service account is an admin, and never the owner: `transfer-owner` refuses it.
- It is never signed into (the one link it makes is the owner's, under
  `owner_sign_in`). Login links, sign-in, its key's Sign-in links switch,
  two-factor setup and role changes all refuse it with `service_account`. It has
  keys only.
- The owner, from a browser session, may switch `may_mint_keys` on for one of
  the owner's own admin keys, or for a service account's admin key.
- A minted key is capped at its account's role, never gets `may_mint_keys` or
  `may_sign_in`, and dies with the key that made it, down the chain. It never
  outlives that key either: its `expires_at` is brought forward to the
  parent's, at minting and on any later expiry change.
- A browser session opened by a key's login link answers to that key. It ends
  when the key is revoked or expires. Every key, login link and invite link it
  makes records the key as `minted_by_key`. It is refused with `session_only`
  when it tries to set a password, a PIN or two-factor, or to rotate a key.
- `reissue-login` on the caller's own account, through a key, follows
  `POST /api/account/login-link`'s rules. Nobody sets their own account
  expiry.

**Instances** (`instances`). One app holds separate instances, each with its
own accounts, keys, sessions, files and log; nobody in one can see another.
Every credential names its scope: `<scope>.<id>.<secret>`. Ids repeat across
instances, so the portal keys what it stores by app and scope. The owner's
own account lives in control (scope `c`). Inside each instance the owner is
that instance's seat (`kind: "owner"`): an admin with no password, PIN,
two-factor or login link of its own (`409` `owner_seat`), reached from the
Instances screen.
- **Two kinds of portal key.** Connect from the owner's control session makes
  a **control key**: a service account in control whose admin key may call
  `GET` and `POST /api/owner/instances`, and nothing that needs an instance
  (`404` `not_found`). Connect from inside an instance (the owner's seat, after
  Open) makes that instance's key, and every route above works there as
  before instances. A control key never acts inside an instance; no header
  picks one.
- **Creating an instance.** With a control key, `POST /api/owner/instances`
  also answers `portal_key`: the new key's row and `credential`, shown only
  now, for a service account of the calling account's name made inside the
  new instance. It may make keys and expires with the calling key. Use it for
  everything inside that instance. `login_path` is the first instance admin's
  one-use link, to hand to that person. That service account is marked as
  made by control, and starts with `owner_sign_in` on: a control key is the
  owner's own delegation. An account Connect makes keeps `owner_sign_in` off
  until the owner switches it on.
- **Instance admins' links** (`instance_admin_sign_in`). Only the seat acts
  on an `instance_admin`, with one exception: the service account a control
  key made in that instance may call
  `POST /api/admin/users/{id}/reissue-login` on one of its instance admins,
  as often as needed, so Open works for a group's admin every time. It may do
  nothing else to an instance admin: `/role`, `/expiry`, `/disabled`,
  `/revoke-access`, `/reset-two-factor`, `/delete`, `/rename`, its sessions
  and keys all answer `403` `owner_required`, as before. Any other caller
  reissuing an instance admin's link (a Connect-made service account, an
  admin, another instance admin) gets `403` `owner_required`; a disabled
  control-made account is refused like any disabled one. The log entry
  carries the usual actor fields.
- **Moving an app instance between groups.** A control key may rename an
  instance (`POST /api/owner/instances/{iid}/rename`) and appoint or remove
  its instance admins (`POST /api/owner/instances/{iid}/admins`, by account
  id, acting as the seat). To make a new group's admin the instance admin,
  make their account with the instance's own key (`POST /api/admin/users`),
  appoint it with the control key, then reissue their link with the instance
  key. A service account is never appointed (`403` `service_account`).
- **Two-factor first.** While `instances.owner_two_factor_required` is on (the
  default), Connect in control and a second instance both answer `403`
  `two_factor_needed` until the owner has two-factor sign-in on; a key's
  create is held to the owner's two-factor, not its own account's.
- **The rest is the owner's.** Archive, restore, limits, sign-in overrides,
  the accounts list, storage, export and Open stay with the owner's browser
  session, and answer a control key `404`.
- **Moved apps.** An app from before instances moves into one instance on
  first start. Its old two-part keys, links and cookies keep working in that
  instance while legacy credentials are on, so a v3 portal's key keeps
  working until the owner turns them off on the Instances screen; then the
  portal needs that instance's new key.

**Copying a person's data** (`user_data_copy`). What "Duplicate a person"
and "Import data from someone" call after making the account:

```
POST /api/admin/users/{to}/copy-from   { "from_user_id": 12, "on_name_clash": "suffix", "dry_run": false }
-> 200 { "dry_run": false,
         "parts": [ { "name": "files", "copied": 3, "merged": 0, "skipped": 0, "clashes": [] }, ... ],
         "not_copied": [ { "name": "games", "reason": "shared with other players" } ] }
```

- An admin session, an admin key or the portal's service account key (role
  ADMIN; MCP tool `admin_copy_user_data`).
- `on_name_clash`: `suffix` (default) copies a record whose name the target
  already has with " (from *source's name*)" added, cut to the field's limit;
  `merge` puts its items into the target's record of that name where the
  part supports it (elsewhere it is `suffix`); `skip` leaves it out.
  `clashes` lists the clashing names, at most 50.
- `400` for the same account or a bad `on_name_clash`; `404` when either
  account is missing; `409` `conflict` when either is the owner, an owner
  seat or a service account; `403` `owner_required` / `owner_protected` when
  the owner rule refuses either account, as reissue-login.
- One transaction: every part or none. A dry run answers the same and
  writes nothing. A real one logs `user data copied` with the actor fields and
  sends the webhook event `user.data_copied` (`from_user_id`, `to_user_id`,
  each part's counts).
- The template copies the account's themes and shortcuts (only to an account
  with none of its own) and, with `files`, each file as a new record with a
  new id and a new file key, its bytes sealed again. Never copied: sessions,
  API keys, login and invite links, webhooks, password, PIN, two-factor.
- `parts` and `not_copied` are always arrays, in registration order. What
  the app keeps for a person is the app's to register (below, "New data").

**View links** (`view_links`). A link that opens one account read-only for
whoever holds it, with no account or sign-in of their own:

```
POST /api/admin/users/{id}/view-links   { "label": "for Mum", "max_uses": 0, "expires_in_minutes": 10080 }
-> 200 { "view_path": "/view/<credential>", "link": { "id": "...", "live": true, ... } }
GET  /api/admin/users/{id}/view-links             -> { "links": [ ... ] }
POST /api/admin/users/{id}/view-links/{link_id}/revoke   -> { "link": { ... }, "ended": 2 }
```

- Admins (the owner rule applies) and the portal's key; MCP tools
  `admin_create_view_link` (with `view_url`), `admin_list_view_links`,
  `admin_revoke_view_link`. A person makes their own on the Account screen
  (`/api/account/view-links`, browser session only).
- Defaults: any number of visits, 7 days; `expires_in_minutes: 0` never
  expires. An account may hold many. The path is shown once.
- Two choices per link, both off by default: `show_banner` (the visitor
  sees a "Viewing ... (read only)" banner with Stop viewing; off, nothing
  says it is a view) and `auto_open` (the page opens the view with no
  button press; needs `max_uses: 0`, else 400).
- Opening `/view/<credential>` asks to confirm (unless `auto_open`, and no
  one is signed in to their own account there), then the browser holds a
  session for that account capped at `viewer`: it reads what the person
  sees, changes nothing, and cannot read their sessions, keys, links,
  password, PIN or two-factor (403 `view_only`). No two-factor code is asked.
  `/api/me` carries `viewing`, and the page shows a "Viewing" banner only
  for a `show_banner` link.
- Revoking ends its views at once; expiry ends them on their next request;
  revoking all of an account's credentials revokes its view links.

**Mirrors** (`user_data_mirror`). One account's data kept copied into
another, and the copies current, so one account can gather what several
others make:

```
POST /api/admin/mirrors   { "from_user_id": 12, "to_user_id": 30, "two_way": false, "on_name_clash": "suffix" }
-> 200 { "mirror": { "id": 1, "last_report": [ { "name": "files", "copied": 3, "updated": 0, "deleted": 0, "conflicts": 0, "skipped": 0 } ],
                     "not_mirrored": [ { "name": "themes", "reason": "..." } ], "last_error": "", ... } }
GET  /api/admin/mirrors?user_id=30
POST /api/admin/mirrors/{mirror_id}/sync
POST /api/admin/mirrors/{mirror_id}/delete   { "remove_copies": false } -> { "ok": true, "removed": 0 }
```

- Admins and the portal's key, with copy-from's refusals for both accounts,
  plus `409` when the two already have a mirror. MCP tools
  `admin_create_mirror`, `admin_list_mirrors`, `admin_sync_mirror`,
  `admin_delete_mirror`. The people are not told.
- The parts are copy-from's. Records with `user_id` and `name` and files are
  mirrored; themes and shortcuts are not (each account keeps its own).
- New records, changes and deletes follow within about a minute (job
  `mirrors`, every 30 seconds); `sync` runs one now. One-way, the target's
  edits to a copy last until the original changes, and a copy it deletes
  stays deleted. Two-way, both sides' records go both ways; when a record
  changed on both, the later `updated_at` wins (the source without one).
- Records that arrived through a mirror are never mirrored onward, so
  mirrors do not chain or loop: gather several accounts with one mirror
  from each.
- Deleting a mirror keeps the copies unless `remove_copies`. Webhook events
  `mirror.created` and `mirror.deleted`; a sync sends none.

**Rotation.** The old secret stops working at once. The key's id, name, role,
grants, lineage and `expires_at` stay as they are, so what it made keeps
working. Rotation never extends the expiry.

**Refusals.** Every 4xx answers `{"error": "<sentence>", "code": "<code>"}`,
plus `"field"` on a 400 about one field. Show `error`, and branch on `code`.
`error` keeps its old text where clients matched it: `view_only`,
`key_minting_off`, and `forbidden` for a non-admin.

| code | when |
|---|---|
| `not_authenticated` | 401: no credential, or a bad one |
| `not_admin` | the route needs an admin |
| `view_only` | a viewer writing |
| `session_only` | an API key on a browser-only route |
| `owner_required` | the ladder: only the owner does this (to an admin) |
| `owner_protected` | the ladder: nobody does this to the owner |
| `key_minting_off` | the calling key may not make keys |
| `service_account` | a sign-in action on a service account |
| `not_found` | no such account, key, link or route; and the owner's routes, to anyone else |
| `invalid` | a bad request, 405 and 413 included |
| `conflict` | a 409 |
| `rate_limited` | a 429 |
| `forbidden` | any other 403: a bad csrf token, a cross-origin call |
| `maintenance` | a 503: the app is in maintenance mode |
| `instance_full` | 409: the instance is at its account limit |
| `instance_quota` | 413: the instance is at its storage limit |
| `instance_offline` | 503: the instance is being restored; try again after `Retry-After`. Sent as a 503, never folded into a 500 |
| `instance_purged` | 410: the instance was deleted for good |
| `owner_seat` | 409: a password, PIN, two-factor or login link for the owner's seat |
| `two_factor_needed` | 403: the owner needs two-factor sign-in first |

**Who did it.** Every admin action's log entry carries `actor_user_id` and
`actor_name` in its detail. When the action came through a key, it also carries
`actor_key_id` and `actor_key_name`. Webhook payloads carry the same four fields
as `"actor"`. The Logs screen shows "*name* · key *keyname*".

**Keeping to it.** `app/tests/test_portal_conformance.py` runs every contract route four
ways: with the portal's key, with a user key, with a viewer key, and on the owner
and another admin. Keep that file as it is in every app. `app/tests/test_error_codes.py` walks the whole route table for codes. Against a live app,
`scripts/contract_check.sh <base_url>` reads the key from stdin and makes only
GET calls. It prints one PASS, WARN or FAIL line per part of the contract.

## Reference files

Read these when the task goes past "scaffold and build features":

- `../webserver-spec/SPEC.md` -- the language-neutral spec of what this server
  does, shared with the other webserver skill: numbered rules, wire formats, the
  module map and the conformance tests. Read it to build an equivalent server
  without the template, to port it, or to check a behavior change; update it in
  the same change as the template.

- `references/architecture.md` -- instances (layout on disk, scopes and
  credentials, the control scope and control keys, the owner seat and
  `instance_admin`, limits, per-scope jobs and logs, backups, export and
  `restore-instance`, moving a pre-instance app), the auth model, passwords and what hashing
  them in the browser does and does not buy, two-factor sign-in, invite links (who they
  can create and sign in as, the PIN, and what a leaked one costs), how API
  keys mirror the admin/user roles and why a key can neither outrank its owner nor mint
  another key, the owner account and who may delete whom, why credentials are
  shaped `<scope>.<id>.<secret>`, the `/mcp` endpoint and what it deliberately leaves
  out, background jobs, sessions, request IDs and metrics, live updates, the
  order of a clean stop, which crypto is used where and why, encrypted
  records in SQLite and what they cost, why there is no control socket, the
  threadpool rule, the static caching policy, and the known limits. Read
  before changing the template's structure rather than building on it.
- `references/deploy-cloudflare.md` -- running behind Cloudflare: Tunnel or
  proxied DNS, the `trust_proxy` settings for each, and the dashboard settings
  (caching, Rocket Loader, rate limits, challenges) that break or expose the app.
- `references/configuration.md` -- the single `config.yaml`: where it is
  found, how it is validated, `secret.key` and the migration out of older
  config files, changing settings while the server runs (the Settings screen,
  the watcher, apply-mode tags, the in-place editor and its limits), the app
  directory convention, storage for application files, the `instances.*`
  keys, the container's pinned layout, and what to back up. Read before adding a
  setting or writing a file anywhere.
- `references/docker-and-deployment.md` -- what each Dockerfile and
  `docker/run.sh` choice is protecting against, how the scripts read
  `config.yaml` through the image, TLS/reverse-proxy expectations, the secret
  key, backups, stopping, health vs readiness and a scrape setup, streams
  through a proxy, operating the container, and running without Docker.
- `references/ui.md` -- how the app looks: the generated icon and accent
  (`app.accent`, `app.initials`, a logo in `static/icon.png`), the shape,
  depth, space and motion tokens, the style1 and style2 looks, and what a screen needs
  before it is done. Read before adding any screen, card, dialog or page.
- `references/frontend.md` -- the language.yaml contract in detail, the
  no-build-step rule and how to vendor a library, the JS file conventions,
  Bootstrap, the sidebar/screen shell, the owner's Instances screen, and the
  light-mode CSS structure.
