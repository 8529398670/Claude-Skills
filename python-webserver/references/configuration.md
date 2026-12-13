# Configuration and state

Two rules underpin this: **one `config.yaml` configures everything**, and
**everything the app persists lives in a single directory**. Read this before
adding a setting or writing a file anywhere.

What each setting does, its default and its apply mode, how the file is found,
loaded, validated, reloaded and edited, and what lives in the app dir are in
[`09-config.md`](../../webserver-spec/spec/09-config.md) (rules CFG-1 to CFG-52
and the key table). This file holds what is specific to the Python template:
where the code is, the commands, and how to add a setting.

## Contents

- [One file, no environment variables](#one-file-no-environment-variables)
- [Where config.yaml is found](#where-configyaml-is-found)
- [Defaults and strict validation](#defaults-and-strict-validation)
- [How the scripts read it](#how-the-scripts-read-it)
- [The secret key](#the-secret-key)
- [Changing settings while the server runs](#changing-settings-while-the-server-runs)
- [Feature switches](#feature-switches)
- [The app directory](#the-app-directory)
- [Why one directory, and why ~/.config](#why-one-directory-and-why-config)
- [Reaching the database from another process](#reaching-the-database-from-another-process)
- [Storage for application files](#storage-for-application-files)
- [The activity log's settings](#the-activity-logs-settings)
- [In containers](#in-containers)
- [Backups](#backups)
- [Metrics](#metrics)
- [Maintenance mode](#maintenance-mode)
- [Webhook settings](#webhook-settings)
- [File settings](#file-settings)
- [Instances settings](#instances-settings)
- [Adding a setting](#adding-a-setting)

## One file, no environment variables

The sections and keys are the key table in `09-config.md` ("Key table"); the
rule is CFG-1 (and OVR-5 in `01-overview.md`). The server, `manage`,
everything in `scripts/` and everything in `docker/` read the one file, and the
container is started with no `-e` flags from an image with no `ENV`. uvicorn is
started by `python -m app` with values from the file, never from its own
command line or env vars.

Two defaults differ per project: `scaffold.py` writes a random free
`server.port` (and the same `docker.host_port`) into the project's
`config/defaults.yaml`, and `server.cookie_name` is `<slug>_session` (see the
key table in `09-config.md`).

The only environment anything consults is the operating system's own idea of
the home directory (to find `~/.config`), which is how every program finds
it, not app configuration.

## Where config.yaml is found

The search order (CFG-5) is `app.core.config.locate`. If none exists, the
server (and `manage`) create the third location.

`scaffold.py` writes `config/config.yaml` for a new project. A fresh clone has
none, because it is gitignored: `python -m app config init` writes one, and
the first `scripts/run.sh` or `docker/run.sh` does the same and then stops so
the file can be reviewed (OPS-7, OPS-32 in
`../../webserver-spec/spec/11-ops.md`). (Run `python -m app` on a fresh clone
without doing either and it creates `~/.config/<slug>/config.yaml` instead -- a
working setup, just not the one beside the code.)

### config.example.yaml

`config.yaml` is this deployment's settings, so it is not committed; what is
committed is `config.example.yaml` (CFG-2). To use it on a fresh clone:

```bash
cp config/config.example.yaml config/config.yaml && chmod 600 config/config.yaml
```

`config init` is the one-step way: it writes both `config.yaml` and
`secret.key`. `scaffold.py` writes the example on every scaffold, and
`python -m app config example` rewrites it after a default changes, so it
cannot drift from what the server actually uses. Never edit it by hand.

### Relative paths: the project directory

CFG-6. The code is `config.project_dir_for`. The scripts `cd` to the project
root before anything else, which is where `docker:` paths land too.

### What the scripts are told

The scripts never parse YAML or work a path out themselves (CFG-1, CFG-40,
OPS-1). They ask the app:

```bash
scripts/run.sh config shell server   # config_file, project_dir, app_dir, ...
scripts/run.sh config shell docker   # docker_* values + docker_url
python -m app config shell --format bat server   # plain key=value, for the .bat files
```

A value the scripts need goes into `config shell` first, so the shell and batch
files and the server cannot disagree about it.

Ask which file is in use, without starting the server:

```bash
python -m app config check        # validates it and prints the path
python -m app manage paths        # the config file, app dir, database, storage
```

### server.public_url: the address in printed links

CFG-52 and CFG-11 (`09-config.md`). Every printed link says where its address
came from, so a `127.0.0.1` link is not mistaken for one other people can open.

## Defaults and strict validation

Defaults are not written in Python. They live in `config/defaults.yaml`, which
ships with the code and is exactly what `config init` writes out (CFG-2,
CFG-3). A `config.yaml` is decoded on top of it, so a file holding only the
keys you changed is valid.

Decoding is strict (CFG-8). The YAML is walked node by node against the section
dataclasses in `app/core/config.py`, and anything off is an error that names
the line and the key:

```
config.yaml: line 52: unknown key server.secure_cookie
config.yaml: line 31: server.port must be a whole number, got 'abc'
config.yaml: line 40: server.port appears twice
```

Validation is `validate()` (CFG-10, CFG-11).

## How the scripts read it

The scripts do not parse YAML. They ask the app (OPS-1, OPS-3):

```bash
python -m app config shell docker     # docker_image='myapp'  docker_publish=...
```

A typo in the `docker:` section therefore fails the deploy before anything
starts.

The Docker scripts need only Docker on the host -- not even Python -- so they
build the image first and run *its* copy of the app in a throwaway container
(no network, read-only, no capabilities) with `config.yaml` mounted. That
ordering is why the image name -- which is in `config.yaml` like everything
else -- is applied as a tag after the build.

## The secret key

The key is in `secret.key`, beside `config.yaml`, not in it (CFG-43 to CFG-47;
what it derives is `07-crypto.md`). The path is
`config_secret.secret_path_for`. It is in `.gitignore` and `.dockerignore`, and
is written once, with `O_EXCL`, and read back before anything trusts it, by
`scaffold.py`, `config init`, `config secret`, a first run with no config
anywhere, and the first `scripts/run.sh` or `docker/run.sh`. A key that is
present but wrong is caught on the first read, with a message naming the likely
cause.

It is separate so that `config.yaml` can be changed while the server runs --
from the owner's Settings screen, by hand, by `config set` -- and mounted
writable into the container, without any of those paths being able to read
or replace the key.

### Moving the key out of an older config.yaml

Projects scaffolded before `secret.key` existed have the key as
`server.secret_key` in `config.yaml`. CFG-46 and `config migrate`
(`config_secret.migrate_legacy_secret`) move it; the first `scripts/run.sh` or
`docker/run.sh` after updating, or the server or `manage` starting, runs it.
The `secret_key:` line -- and the comment above it that described it -- is
replaced in `config.yaml` by a two-line note saying where the key went, and
nothing else in the file changes. `server.secret_key` still decodes only for
this; it is not in `defaults.yaml`, the schema, or the Settings screen.

### Rotating the key

`manage rotate-key --yes` moves everything to a new key, with the server
stopped (in Docker, `docker/rotate-key.sh --yes`). Never swap `secret.key` by
hand. What a rotation does and does not change, and its staging order, are
CRYPTO-25 to CRYPTO-30 in `07-crypto.md` and OPS-39 in `11-ops.md`.

The old key stays as `secret.key.retired-<time>`; to restore a backup made
before the rotation use `manage restore --from <file> --yes --key-file
secret.key.retired-<time>` (BAK-9).

Anything new that encrypts a field with the key itself must be added to
`sealed.rekey_record`, or it is lost at the next rotation (CRYPTO-27).

## Changing settings while the server runs

`config.yaml` can change under a running server three ways (the Settings
screen, a hand edit, `config set`), and all three end in the same place, the
`Holder` in `app/core/config_live.py`: the whole file is parsed over the
defaults and validated, and then either the running configuration is swapped
for the new one or nothing changes at all. See CFG-16 to CFG-37 in
`09-config.md`; the route is `app/routes/settings.py`. The two-second check
(CFG-19) is an asyncio task started in the lifespan, with the check itself run
in the threadpool.

`config set` also works inside a container: `docker exec <name> python -m app
config set section.key value`. The running server then picks it up as a hand
edit.

### When a change takes effect

The tags are CFG-13 to CFG-15, and which key has which is the Apply column of
the key table. Proxy trust (`server.trust_proxy`, `server.trusted_proxies`,
`server.proxy_header`) is `[live]` here because the client-IP check is app
code; the Go template has it `[restart]`. `server.body_limit_bytes` is
`[restart]` because Starlette's body-size limit is built once.

**Paths are file-only.** The list is `FILE_ONLY_KEYS` in
`app/core/config_live.py` (CFG-33). At startup the server also refuses a
`static_dir` that is, holds, or sits inside the config folder, the state
folder, `secret.key` or the database (UI-48). A new path-typed key goes in
that list; a test fails until it does.

"Live" is literal: everything that reads a setting per request reads
`request.app.state.settings.get()` (via `helpers.get_config`), never a `Config`
captured at startup (CFG-17) -- the guard, the routes, the rate limiter and
its trusted-proxy list, the security headers (HSTS follows `secure_cookies`),
`/mcp` (always routed, 404 while switched off), and the activity log's own
settings. `live_config` copies the startup `Config` and overwrites only the
live fields, so a `[restart]` key can never leak in half-applied (CFG-16).

### How the file is edited

`yaml_edit.edit_yaml` (PyYAML node marks) is the in-place editor of CFG-31 and
CFG-32; the shared test vectors are `app/tests/yaml_edit_cases.json`.

## Feature switches

`scaffold.py --features` sets these in `config/defaults.yaml` when a project is
made (see Step 1b in SKILL.md). A project only has the switches of the features
it was scaffolded with, because the rest are cut out of it (CFG-12). The
switches, their defaults and what each does while off are in `01-overview.md`
("Switchable features") and OVR-10; all of them are `[live]`.

Tests pin the switches to the template's values (`pin_switches` in
`app/tests/support.py`), so a project's choice cannot fail them. A new switch
goes in its list, `TEMPLATE_SWITCHES`, too.

## The app directory

The layout is CFG-48 and CFG-49 in `09-config.md` and INST-1 to INST-3 in
`14-instances.md`: `control.db` in the app dir, and one `instances/<iid>/`
directory per instance holding `app.db`, `storage/`, `uploads/` and `logs/`.
The control activity log is `<app_dir>/logs/`. `server.app_dir` moves it.

Python specifics: SQLite creates `app.db-wal` and `app.db-shm` beside each
database while it is in use; each instance directory holds `instance.lock`,
held shared by every request into it and exclusive by a restore; the app dir is
created 0700 and the databases 0600.

The running server prints where everything landed, which is the fastest
answer to "where is my data":

```
[config] /home/you/project/config.yaml
[state]  /home/you/.config/myapp
```

## Why one directory, and why ~/.config

Why state is anchored to the user and not the working directory, and why one
directory instead of XDG's split: CFG-48 in `09-config.md`.

## Reaching the database from another process

SQLite in WAL mode lets several local processes open the database at once, so
`manage` opens it directly whether or not the server is running (CLI-22 in
`../../webserver-spec/spec/11-ops.md`; there is no control socket, see
`architecture.md`):

```bash
python -m app manage reissue-login --user-id 1   # works with the server running
```

Anything else that needs the data -- a cron job, an importer, a sidecar on the
same host -- should import the model functions and go through them, never
raw SQL against the bucket tables: that would bypass the encryption and the
rules (session revocation, the API key ceiling).

## Storage for application files

`cfg.storage_dir` (`<app dir>/storage/`, CFG-48) is where features should write
files -- exports, generated artifacts. Finished uploads are in `storage/files/`,
which belongs to the Files feature: see
[File uploads](architecture.md#file-uploads).

It exists so that the first feature needing to save a file has an obvious
place to put it, rather than inventing a path that then has to be discovered
separately at backup time. Use `cfg.storage_dir / ...` and never a path
relative to the working directory, which changes depending on how the process
was started.

## The activity log's settings

The `logs:` keys are in the key table of `09-config.md`; the log itself is
LOG-1 to LOG-23 in `08-background.md` and "The activity log" in
`architecture.md`. With `logs.echo` on, uvicorn's own access line is off, so
each request prints once.

## In containers

The container's layout is pinned by `app/core/layout_container.py`, which the
Dockerfile copies to `app/core/layout_pinned.py` inside the image (CFG-50,
OPS-27). That file exists nowhere else (it is in `.gitignore`). Everything
else -- `server.port`, cookies, proxy trust, TTLs -- comes from the mounted
`config.yaml` as usual.

The Settings screen refuses `docker:` (and the pinned `server.host` and
`server.app_dir`) in a container (CFG-34), and `docker/run.sh` checks
`docker.data_dir` (OPS-34).

To reword the UI in a container without rebuilding, put a `language.yaml` in
the data directory (`/app/data/language.yaml`).

## Backups

`manage backup` and `manage restore` are BAK-1 to BAK-10 in `08-background.md`;
the container wrappers are `docker/restore.sh` (OPS-38). The `backups:` keys
(`enabled`, `interval_hours`, `keep`, all `[live]`) and the `backup` job (see
"Background jobs" in `architecture.md`) are BAK-11. A server that restarts
often still gets its backups, because when the job last ran is in the
database.

## Metrics

`metrics.enabled` (`[live]`, default `false`) makes `GET /metrics` answer
(MON-3 in `08-background.md`). See "Monitoring" in `architecture.md` for the
series and `docker-and-deployment.md` for a scrape setup.

## Maintenance mode

`server.maintenance` and `server.announcement` are `[live]`; see MAINT-1 to
MAINT-4 in `08-background.md` and UI-63 in `10-frontend.md`. See Maintenance
mode in `architecture.md` for what each value leaves open.

## Webhook settings

`webhooks.enabled`, `webhooks.timeout_seconds` and
`webhooks.allow_private_targets` are in the key table; the address check is
HOOK-12 and HOOK-13. See [Webhooks](architecture.md#webhooks).

## File settings

The keys are in the key table (`files.*`, `server.rate_limit_upload_max`) and
the rules FILE-* in `06-files.md`; CFG-11 requires `server.body_limit_bytes` of
at least 786432 while files are on. See
[File uploads](architecture.md#file-uploads).

## Instances settings

The `instances:` keys are in the key table of `09-config.md` and in
`14-instances.md` ("Config keys"; limits and overrides are INST-32). See
[Instances](architecture.md#instances-closed-worlds-in-one-server).

## Adding a setting

1. Add the key to `config/defaults.yaml`, with its default and a one-line
   comment on what it does and, where it matters, what goes wrong if it is
   set incorrectly. This file is the documentation -- and the Settings
   screen's help text. Tag it `[live]`, `[restart]` or `[scripts]`
   (`test_every_key_is_tagged` fails until you do).
2. Add the field to the matching section dataclass (`ServerSection`,
   `AuthSection`, ...) in `app/core/config.py`, typed `str`, `int`, or
   `bool`. Strict decoding rejects a key the dataclass does not have, and a
   field missing from `defaults.yaml` fails at startup, so the two cannot
   drift. A new section also needs its dataclass on `File` and an entry in
   `SECTIONS`.
3. If the value needs checking, add it to `validate()`.
4. If the server reads it, add a field to `Config`, fill it in
   `build_config()`, and read it per request through `get_config(request)`.
   If it is `[live]`, also copy it in `live_config`
   (`app/core/config_live.py`) -- `test_live_tags_match_live_config` fails if
   the tag and `live_config` disagree. If a script reads it, add it to
   `config shell` in `app/core/config_command.py` (the `server` or `docker`
   section).
5. Regenerate the committed example: `python -m app config example`. It is
   `config/defaults.yaml` plus a header, and is never edited by hand.

Do not read `os.environ` anywhere, and do not make a script read an
environment variable instead of adding the key. Keeping every knob in one file
is what makes "what can this be told to do" answerable by reading one file.
