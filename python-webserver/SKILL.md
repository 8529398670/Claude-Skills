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

**What the server does is in the spec.** `../webserver-spec/SPEC.md` and its
`spec/` chapters describe every behavior, once, for both webserver skills:
numbered rules, wire formats and the tests that hold them. This file says only
what is specific to Python and this template: paths, commands, idioms, and how
to build on it. When you need to know *what* something does, read the spec
chapter named; when you need *how* in Python, read on here and in `references/`.
Where Python or one of its libraries cannot do what the spec asks,
`references/deviations.md` says what the template does instead.

- **Links first, no signup form.** Admins hand out login links; invite links
  let a group chat join. Passwords and two-factor are options. (`spec/03-auth.md`)
- **Every account can mint API keys at its own role, and the same keys speak
  MCP at `/mcp`.** A key never outranks its account. (`spec/04-api-keys-mcp.md`)
- **Roles are viewer < user < admin, plus `instance_admin` inside an instance.**
  The first admin is the owner, a marker, not a role. (`spec/03-auth.md`,
  `spec/14-instances.md`)
- **Instances: isolated tenants in one server, always on.** The credential
  picks the instance (`<scope>.<id>.<secret>`), never the URL, a header or the
  body. Code reads the request's own database, `get_store( request )`, never a
  global handle; jobs run once per scope; in-memory state is keyed by scope.
  (`spec/14-instances.md`)
- **Every record is encrypted at rest in SQLite, one file per instance.**
  Models store JSON records through one layer (`app/core/db.py`), so none can
  forget to. (`spec/02-data-model.md`, `spec/07-crypto.md`)
- **Files are encrypted, logs are encrypted and owner-only, webhooks go
  through a signed outbox, jobs run from one registry.** (`spec/06-files.md`,
  `spec/08-background.md`)
- **Every feature is on by default**, so ProjectPortal's Manage project can do
  everything; one is left out only when the user asks. (`spec/01-overview.md`)
- **The server stays thin.** Business logic and rendering belong in
  `static/js/`. The Python side is auth, storage, and file serving. Resist
  adding server-side templating.
- **Everything is modular.** One concern per file under `app/`. When
  something grows, add a module -- never let a file become the monolith the
  layout exists to prevent. (`spec/12-structure.md`)
- **No build step, ever.** Plain browser JS and CSS. No npm, no bundler, no
  transpiler, no JSX. Libraries are vendored into `static/vendor/`, never
  pulled from a CDN. (`spec/10-frontend.md`)
- **All UI text lives in `config/language.yaml`.** No user-facing string is
  hardcoded in HTML or JS.
- **Bootstrap 5 + Bootstrap Icons, light mode by default, mobile first.** The
  hard UI rules are kept by a test; see "Hard rules" in `references/frontend.md`.
- **An API reference written from the code.** Each route is declared once as a
  typed `@route` handler; its msgspec types check the request and are the MCP
  tool's schema. `scripts/api_docs.sh` writes `config/api.json`, `mcp.json`,
  `api.md` and `mcp.md`; nobody edits them by hand. (`spec/05-http.md`)
- **Live screens without polling:**
  `request.app.state.changes.tell( scope , "topic" )` on the server,
  `Changes.watch( "topic" , ... )` on the page. (`spec/08-background.md`,
  "Live updates")
- **One `config/config.yaml` configures everything** -- the server and the
  Docker container. Nothing reads environment variables. The scripts ask the
  app for their values (`python -m app config shell server|docker`). The
  database key is `config/secret.key`, never in the YAML. Settings change while
  the server runs. (`spec/09-config.md`)
- **One directory holds all state:** `~/.config/<slug>/` (or `server.app_dir`;
  `/app/data` in the container). Never write state relative to the working
  directory.
- **Docker, never compose.** One hardened Alpine image, one `docker/run.sh`.
- **`scripts/run.sh` just makes it run**, and says what is really happening;
  **`scripts/login.sh`** prints a login link for the owner from whichever
  deployment is live. Inside the skill's own `assets/template/` they run a demo
  copy on http://127.0.0.1:18492. (`spec/11-ops.md`)
- **One entry point.** `python -m app` is the server, and the same command is
  the admin CLI (`python -m app manage ...`), the config tool, the
  healthcheck, and `version`.
- **ProjectPortal manages every app from outside** through the portal
  contract (v4): see "Portal contract" below.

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
admin users, the config secret), the checks that the API docs and MCP tools
match the routes (`test_api_docs.py`, `test_mcp_parity.py`), and their support
modules. The list is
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
`static/` and `config/language.yaml` are not in it: the skills share them from
`../webserver-frontend/template/`, which `scaffold.py` copies in after the template.
Change them there, and add the entry to `../webserver-frontend/UPGRADING.md`.
Run `python3 ../restyle.py` after changing the template's code;
the spec tests fail while it is not spaced.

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

To change the port later, run `scripts/run.sh config port 23456` for your own
or `scripts/run.sh config port random` for a new free one. That one command
sets the server and Docker ports together, in `config.yaml`, `defaults.yaml`,
`config.example.yaml` and `.skill-origin.yaml`.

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
    tests/                    # all with --tests, else the security tests; stdlib unittest: python -m unittest discover app/tests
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
    login.sh, login.bat       # the owner's login link, from whatever is live;
                              # login.sh 3, --new "Grace" [--admin], --list
                              # (starts the server right there if nothing is)
    api_docs.sh               # rewrites config/api.json, mcp.json, api.md and mcp.md
    contract_check.sh         # checks a live app against the portal contract (key on stdin)
    lib.sh                    # shared by run.sh and login.sh (sourced)
  docker/
    Dockerfile                # built with the project root as context
    build.sh, run.sh          # build the image; build + run the container
    restore.sh, rotate-key.sh # put a backup back; move to a new secret key
    login.sh                  # login links from the container: owner, 3, --new "Grace", --list
    lib.sh                    # shared by both (sourced)
  misc/vendor.sh              # downloads a library into static/vendor/
  .gitignore, .gitattributes, .dockerignore   # .dockerignore: what the build context leaves out
```

## Step 3: Build the actual app on top

This is the part specific to what the user asked for, so use judgment --
but stay consistent with the patterns already there:

- **Python is spaced like the Go template:** a space inside every bracket and
  on both sides of every comma -- `f( a , b )`, `rows[ 0 ]`, `{ "a": 1 }`,
  `dict[ str , int ]` -- while an empty pair stays closed (`f()`, `[]`) and a
  keyword argument or default keeps a tight `=` (`f( a , key=1 )`). A level
  of indentation is one tab, in HTML, CSS, JavaScript and shell scripts too.
  Write it however it comes out, then run
  `python3 ~/.claude/skills/restyle.py <file or folder>`: it changes only the
  spaces between tokens and the indentation, never strings or f-strings.
- **A feature that was left off and turns out to be needed** is already in the
  project. Switch it on (Settings, or `scripts/run.sh config set files.enabled
  true`). Never rebuild something the template has, and never scaffold again to
  get it. Switching one off again keeps its data.
- **New screens** are a `<section class="view" data-view="name"
  data-path="/area/name">` in `index.html` holding one card per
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
- **A feature the owner can switch off** (OVR-10) gets a `[live]` `enabled`
  key (see "New settings"), a `Guard` in `FEATURE_GUARDS`
  (`app/routes/__init__.py`) shaped like `RequireFiles` in `files.py` (404
  while off, read per request), `feature="name"` on its routes, and a
  `name_enabled` field on `/api/me` (`account.py`) that the screen's script
  checks before showing itself, as `files.js` does.
- **Route tests**, when the app has tests, subclass `RoutesTestCase` in
  `app/tests/route_support.py`: a real app over one instance (`self.store`,
  `self.iid`) and its accounts (`self.owner`, `self.admin`, `self.user`, each
  with a `*_cookie`), with `self.sign_in(id)`, `self.send(client, path, ...)`
  and `self.call(method, path, cookie=..., key=...)`. `self.admin_key` and
  `self.user_key` both belong to the owner, at those roles; a test of what one
  user's key cannot see issues its own with `api_keys.issue_api_key`. The
  module's docstring lists the rest. Run them with
  `python -m unittest discover app/tests`.
- **Write a route handler as a plain `def`.** The router runs it in a worker
  thread, so it calls the store and bcrypt directly; MCP and bulk routes must
  be plain. Only a handler that streams or reads a raw body is `async def`
  (`files.py`), and there every database or bcrypt call goes through
  `await run(fn, ...)` (from `app/routes/helpers.py`): a direct call from
  async code stalls every other request while it waits.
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
  `update_value`, which is atomic. A record with a random id gets
  `encryption.url_token(12)` (DATA-8); times are `utc_now()`, stored with
  `to_iso` and read with `from_iso` (`app.models`, DATA-9).
- **Records each person owns, that admins can also see** (notes, playlists)
  copy the Files shape (FILE-16 to FILE-18 in `../webserver-spec/spec/06-files.md`,
  `app/routes/files.py`): the owner's routes see only their own records, an
  `/api/admin/...` listing adds the owner's name, and an admin key may list
  but not change other people's records.
- **Data a person keeps** (their playlists, notes, settings) is registered
  for the portal's copy (`POST /api/admin/users/{id}/copy-from`, AUTH-55 in
  `../webserver-spec/spec/03-auth.md`) in the model's own module, so
  "Duplicate a person" copies it. Records with `user_id` and `name` take one
  call (`user_field`, `name_field` and `name_max` name other fields, such as
  `title`); records that point at other records get a copy function of their
  own, which finds an earlier part's copies in the id map; records shared
  between people (a game, a conversation) are registered as not copied, with
  the reason. Parts run in registration order, after the template's own:

  ```python
  from app.models.user_data import register_user_data , register_user_data_not_copied , register_user_data_records

  register_user_data_records( "playlists" , BUCKET_PLAYLISTS )
  register_user_data( "entries" , copy_entries )  # reads ids.get("playlists", old)
  register_user_data_not_copied( "games" , "shared with other players" )
  ```

  Mirrors use the same parts: a `register_user_data_records` part is
  mirrored with nothing more. A part with its own copy function is mirrored
  only when it is registered with `mirror=` (a `MirrorPart` from
  `app.models.mirrors`: `fields`, `list`, `write`, `delete`;
  `sync.other(part, id)` finds the other side's copy of a record it points
  at); otherwise pass `not_mirrored="reason"`.

  Moving an account to another instance or server (`POST
  /api/admin/users/{id}/export` and `/import`, capability `account_transfer`,
  AUTH-79 to AUTH-88, and within one container `POST
  /api/owner/instances/{iid}/users/{id}/move`, capability `account_move`,
  INST-42) uses the same parts too: a `register_user_data_records`
  part moves with nothing more. A part with its own copy function moves only
  when it is also registered with `export=` (write each record with
  `out.write`) and `import_=` (read them back from the reader, new ids,
  references through the id map); until then it is listed in
  `not_transferred` as "not transferable yet". `app/models/transfer.py` has
  the bundle format and its checks. Deleting the source afterwards with
  `{"moved": true}` (AUTH-89) runs each part's `left=`, which removes what
  its export carried; the records helper's parts and the template's own have
  one, and a custom part without it keeps its records past the delete.

  `app/models/user_data.py` has the types, and the skill's own `UPGRADING.md` a whole copy
  function and a whole export / import pair. The module that registers must
  be imported at startup (a model a route module imports is). Leaving a kind
  of record unregistered means a duplicate or a move starts without it.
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
  -- if the server reads it -- a field on `Config` filled in by
  `build_config()` (and in `live_config` for a `[live]` key; the steps are in
  `references/configuration.md`, "Adding a setting").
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
  next to the others in `housekeeping.register`, or in `build_app` after the
  notifier is made when the job must call `notifier.tell( instance.iid , "topic" )`.
  A job over the app's own data visits each active instance with
  `manager.each(visit)` (the shape is under "Background jobs" in
  `references/architecture.md`); one every database needs, control.db
  included, is wrapped in `housekeeping.per_scope(manager, fn)`. One failing
  does not stop the rest. `fn` is an ordinary synchronous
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
- **A screen that stays live** needs no stream of its own: call
  `request.app.state.changes.tell( scope_from(request) or "" , "topic" )`
  after the change is saved and `Changes.watch( "topic" , ... )` on the page
  (LIVE-8). `tell` is safe from any thread: a plain-`def` route or a job.
- **Other live data** (a log tail, progress) is a `sse.Hub` on `app.state`, created in `build_app` and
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

Then walk through `references/verify.md`: sign in with the first link, then
check the key ceiling, `/mcp`, the delete rules, invite links, passwords and
two-factor, instances, logs, Settings and backups. Each check there says what it
proves. The test suite covers the same rules
(`spec/13-conformance.md` maps rules to tests), but click through the flow at
least once before handing it over.

## Step 5: Ship it with Docker

```bash
cd <target-dir>
docker/run.sh                  # build, run, wait until healthy, print the URL
docker/restore.sh <file> [key] # put a backup back
docker/rotate-key.sh --yes     # move to a new secret key
docker/restart.sh              # restart it, no rebuild, wait until healthy
docker/logs.sh                 # follow its log (any docker logs flags)
docker/update.sh               # git pull (master/main, fast-forward), then docker/run.sh
docker/login.sh                # a fresh owner login link from the container
docker/login.sh --new "Grace"  # a new normal account and its link (--admin for an admin)
docker/login.sh --list         # every account, to find someone's id; docker/login.sh 3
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
contract. **The binding wire format is "The portal contract" in
`../webserver-spec/spec/11-ops.md`** (PORTAL-1 onwards, with the routes it
points to in `spec/03-auth.md`, `spec/04-api-keys-mcp.md` and
`spec/14-instances.md`). ProjectPortal's `CROSS_PROJECT.md` points here, and
this section points there.

- `GET /api/me` answers `"contract": 4`: `PORTAL_CONTRACT` in
  `app/routes/account.py`, which `webserver-upgrade status` reads.
  `capabilities()` in the same file lists the parts that are on.
- The rules and routes are `app/models/portal.py` and `app/routes/portal.py`;
  the data routes the portal calls are `app/routes/user_data.py` (copy),
  `mirrors.py`, `transfer.py` (an account moved between instances or
  servers as a bundle, capability `account_transfer`, whose import is the one
  body `server.body_limit_bytes` does not hold; `transfer.max_bytes` does),
  and `account_move.py` (the same move between two instances of this
  container in one control call, capability `account_move`, INST-42 to
  INST-46).
- `app/tests/test_portal_conformance.py` runs every contract route four ways
  (the portal's key, a user key, a viewer key, the owner and another admin),
  and `test_error_codes.py` walks the route table for codes. Keep both as they
  are in every app; `test_portal_contract.py` and `test_portal_account.py` hold
  the rest. `scripts/contract_check.sh <base_url>` checks a live app,
  read-only, with the key on stdin.
- A change to the contract is made in both templates and the spec at once,
  and the version goes up.

## Reference files

Start with the spec for *what* the server does; the files after it are the
Python *how*.

- `../webserver-spec/SPEC.md` -- the language-neutral spec, shared with the
  go-webserver skill: numbered rules, wire formats, the module map and the
  conformance tests, one chapter per area in `../webserver-spec/spec/`. Read it
  to understand a behavior, port the server, or check a change; update it in the
  same change as the template.
- `references/deviations.md` -- where Python, Starlette or SQLite make this
  template depart from the spec, or reach its result another way. When the spec
  asks for something this stack cannot do cleanly, add an entry there in the
  same change.
- `references/verify.md` -- the hand walkthrough for Step 4.
- `../webserver-spec/guides/deploy-cloudflare.md` -- running behind Cloudflare:
  Tunnel or proxied DNS, the `trust_proxy` settings for each, and the dashboard
  settings that break or expose the app.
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
