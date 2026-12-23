---
name: rust-webserver
description: Scaffold a new security-hardened Rust web server on axum + tokio with redb storage, link-based login (no open signup -- admins hand out login links -- one-time by default, or reusable a set number of times or until they expire -- or one multi-use invite link a whole group chat can join through), optional password login the owner switches on, optional two-factor sign-in, encrypted file uploads, every database record encrypted at rest (one redb file per instance), API keys that reuse the admin/user roles, an MCP endpoint, webhooks, always-fresh gzip'd static assets, all UI text in a language.yaml file, a hardened Alpine Dockerfile + docker/run.sh with no docker-compose, a scripts/build.sh that cross-compiles single-file portable binaries, scripts/run.sh and scripts/login.sh that report the real URL, paths and state, one config/config.yaml that configures the server, Docker and the build (nothing reads environment variables), and one state directory convention (~/.config/APP/) holding the control database and one directory per isolated instance (tenant: its own database, files and log). Every feature is switched on by default, so ProjectPortal's Manage project can do everything there; one is left out only when the user asks. Use this whenever the user wants to start a website, web app, internal tool, dashboard, or API from scratch in Rust -- trigger on "build me a Rust webserver", "new axum app", "axum app with logins", "Rust backend with logins", "scaffold a Rust web project with Docker", "I need a small internal tool in Rust", or any Rust web project that needs auth and static file serving rather than a bare handler. Also trigger when someone wants to add a route, model, migration, job or webhook event to an app built from it.
---

# Rust webserver scaffolder

This scaffolds one specific, opinionated kind of project: an axum app whose
only real jobs are proving who is logged in, storing data in redb files (one
per instance), and serving the HTML/JS/CSS that is the actual application.

The opinions below are already decided. Do not re-litigate them with the
user; build on them.

- **The spec decides behaviour.** What the server does is in
  `../webserver-spec/SPEC.md` and `../webserver-spec/spec/`, as numbered rules.
  This template is built from that spec and is not a port of the Go one. This
  file says how to scaffold and extend it, and does not repeat the rules.
  Where the template differs from the spec, `references/deviations.md` says
  so.
- **Rust 1.95, edition 2024, axum 0.8.** A workspace of the `server` binary
  and a `macros` crate that holds `#[route]` and `#[schema]`. The binary is
  `server`; `target/debug/server` for a local build.
- **A route is a function with an attribute.** `#[route("POST /api/x", ...)]`
  on `fn(c: &Ctx, input: In) -> Result<Out>`, with `#[schema]` types for the
  input and the output. One declaration gives the route, the OpenAPI document,
  the MCP tool, the bulk twin and the reference files. Handlers run on
  blocking threads, so they may call the store and bcrypt directly.
- **redb, with every record sealed.** One file per database, with an
  exclusive lock. Records are encrypted with the key in `secret.key`
  (spec 02, 07).
- **The binary is also the CLI.** `server manage`, `server config`,
  `server health` and `server version` (spec 11, CLI-1). Because redb admits
  one process, `manage` asks the running server over a control socket.
- **One config file.** `config/config.yaml` over the embedded
  `config/defaults.yaml`. Nothing reads environment variables (spec 09).
- **Link-based login, no signup.** Whoever runs the server mints login links;
  the first start prints the owner's (spec 03).
- **Every feature is on by default**, and one is cut out only when the user
  asks (Step 1b).
- **Instances.** One container holds a control database and any number of
  isolated instances (spec 14).

## When this template does not fit

- The app must serve many users who sign up for themselves. There is no
  signup page by design.
- The app is a static site or a single endpoint. Use a plain axum handler.
- The app needs a SQL database, or several processes writing to one
  database. redb is one process, one file.
- The app must be built without a Rust toolchain on the build machine and
  also without Docker. `scripts/build.sh` needs `cargo` and `cargo-zigbuild`.
- You want Go or Python. Use `go-webserver` or `python-webserver`.

## Step 1: Confirm the basics

Ask only what you cannot decide:

1. **Project name.** `{{PROJECT_NAME}}` becomes this in the template, and
   `{{PROJECT_SLUG}}` becomes its lower-case, hyphenated form. The slug names
   the Docker container, the cookie (`<slug>_session`), the binary of
   `scripts/build.sh` and the state folder `~/.config/<slug>/`.
2. **Where to put it.** The target directory.
3. **Which features.** The default is all of them.
4. **A repository URL**, if there is one. It is stored as
   `app.repo` in `config/defaults.yaml`, where links to files in the repository are built from it.

## Step 1b: Choose the features

All of these are on unless the user says otherwise: pass `--features all`. A feature that is left
off is cut out of the project: its files, its routes, its screens and its
tests are removed, not just switched off.

| Feature | What it adds | Needs |
|---|---|---|
| `files` | File uploads, sealed piece by piece, never on disk in the clear | |
| `api_keys` | API keys with the admin and user roles. Always on | |
| `mcp` | `POST /mcp`, the routes as tools for an agent | `api_keys` |
| `webhooks` | Signed event delivery to URLs the admin lists | |
| `invite_links` | One multi-use link a group can join through | |
| `passwords` | Password login the owner can switch on | |
| `two_factor` | TOTP sign-in with recovery codes | |
| `metrics` | `GET /metrics`: counters and a histogram as text | `api_keys` |
| `backups` | The scheduled backup job. Manual backup and restore are core | |

Pieces that have no switch can also be cut with `--without`: `logs`,
`sessions`, `jobs`, `maintenance`, `settings`, `appearance`, `shortcuts`,
`openapi`, `about`.

`api_keys` stays on whatever is asked, because ProjectPortal reaches every app
through a key (see "Portal contract").

## Step 2: Scaffold

```bash
python3 ~/.claude/skills/rust-webserver/scripts/scaffold.py <target> "<name>" \
  --features all [--without logs,about] [--prune ... | none] \
  [--repo URL] [--port N] [--tests | --no-tests]
```

`--features` is `all`, the default from Step 1b, or the comma-separated list the
user left, or `none`. Always pass it: without it the script uses the switches in
`defaults.yaml`, where backups, metrics and passwords are off.

It copies `assets/template/`, then `../webserver-frontend/template/` on top
(the static files and `config/language.yaml`, shared by every webserver
skill), fills in the placeholders, removes what the chosen features do not
need, and writes the project's own files:

- `config/config.yaml` with a random port from 20000 to 39999 and
  `server.cookie_name` set to `<slug>_session`;
- `config/secret.key`, 64 hex characters, mode 0600;
- `config/config.example.yaml`, the same keys with comments;
- `.skill-origin.yaml`, which names this skill and its commit, so that
  `webserver-upgrade` knows where the app came from.

It does not run cargo, build, start a server or create a user.

**Tests.** The template's test files are left out unless `--tests` is given,
or `~/.claude/skills/config.yaml` says `tests: true`. A request's own words win
("with tests" or "no tests"). `src/contract_tests.rs` is always kept, because
it keeps the reference files in `config/` current. Tests that sit in a file of
their own (`#[cfg(test)] mod x;`) are removed without `--tests`. An inline
`mod tests { }` stays.

**Feature markers.** The template carries markers that `scripts/prune.py` cuts
by. They are described in `references/architecture.md`. Every marker is
removed from every scaffolded project, so a project reads as plain code.

### What you get

```
Cargo.toml  Cargo.lock  rustfmt.toml  .gitignore  .dockerignore  .gitattributes
macros/            the #[route] and #[schema] proc macros
src/
  main.rs          dispatch: server | manage | config | health | version
  server.rs        start, first-run banner, graceful stop
  app.rs           everything a request may need
  http/            the request pipeline, Ctx, the route table, responses
  routes/          one file per area, each route a function with #[route]
  models/          records and the rules on them
  security/        who is asking, and what they may do
  db/              the store, buckets, migrations
  config/          the settings, validation, `config` subcommands
  jobs/  logs/  live/  backup/  instances/  apidoc/  brand/  assets/
  mcp.rs  metrics.rs  maintenance.rs  rotate.rs  errors.rs  features.rs ...
config/            defaults.yaml, config.example.yaml, and the generated
                   api.json, api.md, mcp.json, mcp.md
static/  config/language.yaml   from webserver-frontend
docker/            Dockerfile and the scripts below
scripts/           run.sh, login.sh, build.sh, api_docs.sh, contract_check.sh,
                   check_themes.js (and run.bat, login.bat for Windows)
misc/vendor.sh     download a browser library into static/vendor/
```

The full layout, and what each module is for, is in
`references/architecture.md`.

## Step 3: Build the actual app on top

The rule: **application code goes in new files, and the template's files are
changed only where an app has to hook in.** That is what lets
`webserver-upgrade` bring later template fixes into the app with a clean
merge.

- **Code is spaced one way:** a space inside every bracket and on both sides of
  a comma -- `f( a , b )`, `rows[ 0 ]` -- while an empty pair stays closed.
  A level of indentation is one tab, in HTML, CSS and shell scripts too.
  Write it however it comes out, then run `python3 ~/.claude/skills/restyle.py
  <file or folder>`: it changes only the spaces between tokens and the indentation. `rustfmt.toml`
  switches `cargo fmt` off, because it would undo the spacing.
- **Routes.** One file per area in `src/routes/`, added to `src/routes/mod.rs`
  with `mod x;`. Write `#[route(...)]` and `#[schema]` types. Never write a
  JSON shape by hand twice. `references/architecture.md` has a complete
  example.
- **Records.** A model file in `src/models/` with a bucket in `src/db/mod.rs`.
  Every rule that has to hold on every path to a record goes in the model, and
  never in the route.
- **What an account keeps.** List the app's record kinds in `app_parts()` in
  `src/models/user_data.rs`. Copy, mirror, export, import and "leave" all walk
  that list, so a kind listed there follows an account everywhere.
- **Changing stored data.** Append a `Migration` to `INSTANCE_MIGRATIONS` or
  `CONTROL_MIGRATIONS` in `src/db/mod.rs`. A step that has shipped is never
  edited, moved or removed.
- **Background work.** A job in `src/jobs/builtin.rs`.
- **Activity log.** `c.audit(kind, message, json)` in a handler.
- **Webhook events.** A constant in `src/models/webhooks.rs`, emitted inside
  the writing transaction.
- **Settings.** A key in `config/defaults.yaml` with an apply tag, a field in
  the `settings!` macro in `src/config/mod.rs`, and a check in
  `src/config/validate.rs`. `references/configuration.md` has the steps.
- **Screens and text.** The browser side is `../webserver-frontend/`.
  `references/frontend.md` and `references/ui.md` say how an app builds on it.
  Every user-facing string goes in `config/language.yaml`.
- **Reference files.** After any change to a route, run `scripts/api_docs.sh`.
  It writes `config/api.json`, `api.md`, `mcp.json` and `mcp.md`. The test
  `the_reference_files_are_current` in `src/contract_tests.rs` fails until it
  has been run.
- **A new feature switch.** A `feature = "x"` on the routes, an arm in
  `src/features.rs`, a `[live]` setting, and `x_enabled` in `/api/me`. See
  `references/architecture.md`, "A new feature".
- **Do not add what the spec forbids.** No second way to read the database, no
  secret in a URL, no route that skips `#[route]`, no environment variable.

## Step 4: Run it and verify the login flow

```bash
cd <target>
scripts/run.sh          # builds with cargo, starts in the foreground
scripts/login.sh        # in another terminal: prints a login link
```

`scripts/run.sh` prints the URL, the config and secret paths, the app
directory, the database, the static and language files and the control
socket, then `Ready: <url>`. Running it again from another terminal stops the
copy this checkout started and starts a fresh one. `scripts/run.sh stop`
stops it. With arguments it is a one-off and leaves the running server alone:

```bash
scripts/run.sh manage list-users
scripts/run.sh config check
```

The first start of a fresh install prints the owner's login link between
lines of hyphens, headed `LOGIN LINK -- first-run`. `scripts/login.sh` mints a
new one on demand: `[user-id]`, `--new "Name"`, `--admin`, `--viewer`,
`--list`, `--uses N`, `--expires D`, `--docker`, `--local`, `--no-start` and
`--background`.

Over plain `http://` on localhost the session cookie needs
`server.secure_cookies: false` in `config/config.yaml`. `scripts/run.sh` says
so, and says which line, when it sees the mismatch.

`references/verify.md` is the full hand walkthrough. For the template itself,
`scripts/run.sh` and `scripts/login.sh` inside the skill's `assets/template/`
stamp and run a demo project ("Rust Webserver Demo", port 18463), cached under
`$XDG_CACHE_HOME` or `~/.cache`.

## Step 5: Ship it with Docker

```bash
docker/run.sh
```

It builds the image, reads `config/config.yaml` through it, creates the config
and key on a first run and stops for review, then starts the container with a
read-only filesystem, no capabilities, resource limits and a health check.
`references/docker-and-deployment.md` has the scripts, the layout of the
container and what to back up. For a single file instead of a container,
`scripts/build.sh` cross-builds portable binaries into `build.output_dir`.

Ordinary updates to a deployed app are `docker/update.sh`.

## Portal contract

ProjectPortal runs every app in its catalog from outside, so every app built
from this template speaks one contract. **The binding wire format is "The
portal contract" in `../webserver-spec/spec/11-ops.md`** (PORTAL-1 onwards,
with the routes it points to in `spec/03-auth.md`, `spec/04-api-keys-mcp.md`
and `spec/14-instances.md`).

- `GET /api/me` answers `"contract": 4`. That is `PORTAL_CONTRACT` in
  `src/routes/account.rs`, which `webserver-upgrade status` reads.
  `capabilities()` in the same file lists the parts that are on.
- The routes are in `src/routes/portal.rs`, `user_data.rs`, `mirrors.rs`,
  `transfer.rs` and `account_move.rs`; their rules are in `src/models/`.
- `scripts/contract_check.sh <base_url>` checks a live app with GET requests
  only. It reads the key on stdin.
- A change to the contract is made in every template and in the spec at once,
  and the version goes up.

## Reference files

Start with the spec for *what* the server does; the files after it are the
Rust *how*.

- `../webserver-spec/SPEC.md`: the language-neutral spec, shared with the
  other webserver skills.
- `references/architecture.md`: the module map, the request pipeline, and how
  to add a route, a model, a migration, a job, an activity-log entry, a webhook
  event, a feature and a test. Read before changing the template's structure.
- `references/configuration.md`: where `config.yaml` is found, how it is read
  and checked, apply tags, the `config` subcommands, the app directory layout
  and how to add a setting.
- `references/docker-and-deployment.md`: the scripts in `docker/`, the
  container's layout and limits, the control socket, backups and key
  rotation, `scripts/build.sh`, and the `manage` commands.
- `references/deviations.md`: where this template differs from the spec or
  from the Go and Python templates.
- `references/verify.md`: the hand walkthrough for Step 4.
- `references/ui.md`: the generated icon and accent, and what a screen needs
  before it is done.
- `references/frontend.md`: the frontend contract and what is Rust-specific
  about serving it.
- `../webserver-spec/guides/deploy-cloudflare.md`: running behind Cloudflare
  (`references/deploy-cloudflare.md` points to it).
- `DESIGN.md`: why the template is built the way it is, and the gaps that
  were found while building it.
- `UPGRADING.md`: what changed in the template, for `webserver-upgrade`.
