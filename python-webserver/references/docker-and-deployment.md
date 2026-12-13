# Docker & deployment reference

What the scripts, the image and the container do is in
`../../webserver-spec/spec/11-ops.md` (OPS-1 to OPS-42). This file keeps the
reasons behind the choices and what is specific to the Python template.

## Two scripts, one config file

Everything Docker lives in `docker/`. `docker/build.sh` builds the image;
`docker/run.sh` builds through the same function (`docker/lib.sh`) and then
runs the container. They are split so building and running are separately
runnable -- CI can build without starting anything. The common case is still
one command: `docker/run.sh`. Both `cd` to the project root first, which is
the build context: `docker build -f docker/Dockerfile .`, with
`.dockerignore` at the project root (read by both BuildKit and the legacy
builder; a per-Dockerfile `docker/Dockerfile.dockerignore` is read only by
BuildKit, so the legacy builder would ignore it) keeping the secret, the scripts and local state out of it.

Every value either script uses comes from `config/config.yaml` (OPS-1, OPS-30):
the `docker:` section and `server.port` for the container side of the
published port. The container is started with no `-e` flags -- it reads the
same `config.yaml`, mounted writable so the owner's Settings screen can save
it, and the key in `config/secret.key`, mounted read-only.

The scripts do not parse YAML themselves. `build_image` builds the image,
then runs *its* app (`config shell docker`) in a throwaway container with no
network, a read-only root, and no capabilities, and `eval`s the single-quoted
assignments it prints. So the deploy gets the server's own defaults and
strict validation, and needs nothing on the host but Docker -- not even
Python. The image name lives in `config.yaml` too, which is why it is applied
with `docker tag` after the build rather than passed to it. An extra tag is a
positional argument: `docker/build.sh v1.2.3`. The build says which
Dockerfile and which config file it used (or that there is none yet and the
image is named from the defaults), and stops early with a plain message when
`docker` is missing or its daemon is not answering.

Both stamp version metadata into the image (OPS-11, OPS-29; the version is the
UTC build time, `2026.10.23-1412`, plus the commit hash), so
`docker exec <name> python -m app version` says which build is running.

## Builders: BuildKit (buildx) or the legacy builder

Either builds this image. Prefer BuildKit: Docker Desktop and colima ship it,
and on a Linux server it is the `docker-buildx-plugin` package (Docker's own
apt repo, `docker-ce`) or `docker-buildx` (the distro's `docker.io`); check
with `docker buildx version`. Without it, `docker build` falls back to the
legacy builder, prints a deprecation warning, and still works -- which is why
the ignore file is the root `.dockerignore` that both read. Install buildx
before the legacy builder is removed rather than after.

## Why there is no docker-compose

This project is exactly one container. Compose's value is orchestrating
several services; with one, it adds a second configuration format that hides
the same flags behind YAML keys you have to look up. A single `docker run` you
can read top to bottom is easier to audit, and every hardening choice below is
visible on the line where it takes effect.

If the project later genuinely grows a second service, that is the moment to
reconsider -- not before.

## Dockerfile choices

The rules are OPS-25 to OPS-29. What is Python-specific or needs its reason:

- **Multi-stage.** Only the builder stage runs pip. The runtime stage copies
  in the installed packages (`--prefix=/install` → `/usr/local`), the `app/`
  package, `static/`, and `language.yaml` -- nothing else from the build.
- **`--only-binary=:all:`.** Every dependency must arrive as a prebuilt
  wheel. All of them ship musllinux wheels for Alpine, so nothing is compiled
  and the image needs no gcc or headers. If a future dependency does not, the
  build fails loudly at that line rather than quietly growing a compiler
  toolchain. Plain `uvicorn` rather than `uvicorn[standard]` keeps it that
  way -- uvloop and httptools are speed this app does not need.
- **pip removed from the runtime image.** Nothing installs packages at
  runtime, and a package manager is one more tool for anyone who gets code
  execution inside.
- **No `config.yaml` or `secret.key` in the image,** so one image serves any
  deployment. Most settings apply while it runs; the rest need a restart,
  never a rebuild.
- **No `ENV`, no `EXPOSE`.** The image's fixed layout is pinned by a file the
  Dockerfile writes (`app/core/layout_pinned.py`; see `configuration.md`). The
  port is `server.port`, so a hardcoded `EXPOSE` would be stale the first time
  it changed. Even the interpreter flags that are usually set with `ENV` are
  on the entrypoint instead: `python -u` for unbuffered output, so the
  first-run login link reaches `docker logs` at once.
- **Bytecode compiled at build time.** `compileall` runs in the image because
  `--read-only` means the process can never write `.pyc` files later.
- **Non-root user, uid/gid 10001.** `app` is created with `/sbin/nologin`, and
  `USER app` drops root before the entrypoint runs. The number is fixed and
  high on purpose: `docker/run.sh` grants this uid the host's data directory,
  and this gid read-write access to `config.yaml` and read access to
  `secret.key`, and a low system uid is likely to belong to a real account on
  a Linux host, which would get the same access.
- **Only `/app/data` is writable, and only by `app`.** Everything else stays
  root-owned and read-only to the process, so code execution inside the
  container still cannot rewrite the app or the frontend.
- **Healthcheck is `python -m app health`** (OPS-28, CLI-5). A healthcheck that
  queried the database would let a slow query get a working container killed
  and restarted -- turning a small problem into an outage. `/api/ready` (MON-2)
  is the one that looks at the database, for a load balancer. Doing it in the
  app also means a port change cannot leave a stale URL in the image.

The Python version in the two `FROM` lines should move together, and match
what you develop on; `app/requirements.txt` is pinned so the first build is
reproducible and does not silently resolve to newer versions.

## docker/run.sh choices

The steps in order are OPS-30 to OPS-36. Why, and what is script-specific:

- **Stops on first run for review** (OPS-32). Starting on unreviewed defaults
  would mean guessing at `secure_cookies` and `trusted_proxies`.
- **Names whatever holds the host port.** With its own old container
  removed, anything still listening on `docker.host_port` is something else,
  and `docker run` would fail with a bind error after creating the
  container. The script names the process (and the container, if it is one)
  and stops instead.
- **Checks that Docker can see the project at all** (OPS-33). Docker Desktop
  and colima run the daemon in a VM that shares only some host paths (colima
  shares your home directory). Mount anything outside those and Docker
  silently mounts an empty directory from inside the VM: `config.yaml` arrives
  as a directory, and the database would live in the VM where no host backup
  ever finds it. The script checks that `config.yaml` and `secret.key` arrive
  as files and that a probe written to the data directory appears on the host,
  and stops with an explanation if not.
- **`server.trust_proxy: true` plus `server.trusted_proxies`** (HTTP-15 in
  `../../webserver-spec/spec/05-http.md`). Checking the peer is what makes the
  header safe: without it, any client that reaches the backend directly picks
  its own rate-limit key, and anything left of the first untrusted address in
  the header came from the client and can say anything. The template ships set
  up for Cloudflare Tunnel with `cloudflared` on the host; the address choices
  and the reasoning are in
  [deploy-cloudflare.md](../../webserver-spec/guides/deploy-cloudflare.md). It
  is only correct while clients cannot reach the backend except through that
  proxy, so keep `docker.bind_address` on loopback. `docker/run.sh` reminds you
  if it is turned off (OPS-31).
- **`config.yaml` is rewritten in place inside the container** (CFG-24,
  CFG-36 in `../../webserver-spec/spec/09-config.md`). A single file
  bind-mounted into a container cannot be replaced by renaming a new file over
  it, and `/app/config` is root's and read-only anyway. A save from the
  Settings screen (or `docker exec <name> python -m app config set ...`) goes
  that way. On the host, edit it with something that saves in place too (vi,
  nano, VS Code do). An editor that writes a new file and renames it over the
  old one leaves the container holding the old file, because a bind mount
  follows the file, not the name; `docker/restart.sh` picks the new file up.
- **Guards `docker.data_dir`** (OPS-34, OPS-35). The Settings screen refuses to
  change `docker:` from inside the container. The `.<slug>-data` marker is
  written as root inside the container as well as from the host, because after
  the first chown the host user can no longer touch anything in the data
  directory on Linux. The `.run/docker.last` copy is written on the host and
  never mounted. The check runs inside `build_image`, so `build.sh`,
  `restore.sh` and `rotate-key.sh` ask too.
- **`--read-only`** plus a `noexec,nosuid` tmpfs for `/tmp`: the container
  cannot write to its own filesystem. This is what turns the Dockerfile's
  ownership choices into an actual guarantee.
- **`--cap-drop ALL`** and **`--security-opt no-new-privileges:true`**: no
  Linux capabilities, and no process inside can gain more rights than it
  started with, even via a setuid binary.
- **`docker.pids_limit`, `docker.memory`, `docker.cpus`**: blast-radius limits,
  so a runaway loop degrades one container instead of the host. Raise these
  deliberately for real load rather than discovering them under traffic.

**Outbound calls.** Webhooks are the one thing in the template that uses the
network from the container; the image carries `ca-certificates` for that
(OPS-26). The app refuses private addresses on its own (HOOK-12, HOOK-13 in
`../../webserver-spec/spec/08-background.md`; see
[Webhooks](architecture.md#webhooks)).

### Shell scripts and `set -e`

Every script here runs under `set -euo pipefail`, so a command that reports its
answer through its exit code ends the script, silently, whenever that answer is
"no": `diff` (1 = they differ), `grep` (1 = no match), `cmp`, `lsof` (1 = nothing
listening), and `test`/`[ ]` on a line of their own. Wherever a non-zero result
is expected, use the command as an `if` condition (`if grep -q …; then`) or end
it with `|| true`, which covers the whole pipeline. Being inside an `if` body
does not protect a command: only the condition itself is exempt from `set -e`.
The settings-changed notice (`diff … | sed … || true`) and the port check
(`lsof … | head -n 1 || true`) in `docker/run.sh` are the pattern to copy.

## Paths inside the container

The image pins the app directory to `/app/data` and the config file to
`/app/config/config.yaml` (with `secret.key` beside it), overriding
`server.app_dir` and the `~/.config/<slug>` default that apply outside a
container (OPS-27). A container has no meaningful home directory, and the
point of the mounts is that state lives on the host.

Everything the app persists is therefore in the mounted data directory --
database, `storage/`, and the `config.yaml.bak` a Settings save leaves. The
exception is the secret key, which lives in `config/secret.key` in the project
directory and is mounted separately, so the key stays *outside* the data
volume. See `configuration.md` for why that
distinction is worth keeping.

## The data directory and container ownership

`docker/run.sh` bind-mounts `docker.data_dir` (`./data`) so the database stays
visible on the host for backups. A bind mount ignores the image's ownership,
though, so the script makes sure the container's unprivileged user can
actually write there -- and read `secret.key` and `config.yaml` -- before
starting anything (OPS-33).

It has to, because platforms disagree:

- **Linux**: the host's ownership is real. The container user (uid 10001)
  needs to be granted it, so the chown/chgrp the script attempts matters.
- **Docker Desktop on macOS**: the file-sharing layer usually ignores guest
  ownership -- any uid can read and write -- and the chown fails harmlessly.
- **colima with sshfs mounts**: host file modes are enforced *and* root in the
  container cannot change them. A 0600 `secret.key` is unreadable to uid
  10001, and the script stops with the exact `sudo chgrp`/`sudo chown` to run.

So the changes are attempted, their failure is tolerated, and the result is
then actually tested. If a test fails the script stops with the command to
run, rather than starting a container that crash-loops on "permission
denied" -- which looks like a bug in the app and is not.

## The secret key

What the key is, how it is created and found, and what a rotation does:
CRYPTO-9 to CRYPTO-12 and CRYPTO-22 to CRYPTO-30 in
`../../webserver-spec/spec/07-crypto.md`.

In this template the key is `config/secret.key`, generated once (`scaffold.py`,
`config init`, or the first `docker/run.sh` on a fresh clone) and mounted
read-only into the container on every run. An older project's
`server.secret_key` is moved into it by `docker/run.sh` before the container
starts; the container itself never writes `config/`. Losing the key, or
swapping it by hand, makes the data permanently unreadable, so `secret.key` is
as important as `data/`, and `manage backup` leaves it out on purpose: see
[Backups](#backups).

To change it, run the rotation, never an edit of the file:

```bash
docker/rotate-key.sh --yes
```

The script is OPS-39. The old key stays as `config/secret.key.retired-<time>`,
because backups made before it still need it:
`docker/restore.sh backup.tar.gz config/secret.key.retired-<time>`. Delete it
once those backups no longer matter. Both names are in `.gitignore` and
`.dockerignore`.

See `configuration.md` for what a rotation does and does not fix after a leak.

## First login

On a fresh database the server creates an admin and prints a one-time link to
its own logs (AUTH-20):

```bash
docker logs <container-name>
```

`docker/run.sh` prints it for you on a fresh database, and
`scripts/login.sh --docker` mints a new one later (OPS-14, OPS-36). If it scrolls
away or expires, mint another:

```bash
docker exec -it <container-name> python -m app manage list-users
docker exec -it <container-name> python -m app manage reissue-login --user-id 1
```

`reissue-login` and `create-login` take `--uses 5|unlimited` and
`--expires 30m|12h|7d|never` (CLI-9; see `architecture.md`, Reusable login
links).

## Operating the container

Three scripts cover the routine moves, all from the project root (OPS-37):

```bash
docker/restart.sh                     # docker restart, then wait for the healthcheck
docker/logs.sh                        # docker logs -f --tail 200
docker/logs.sh --since 1h             # any docker logs flags instead
docker/update.sh                      # git pull --ff-only origin master|main, then docker/run.sh
```

`restart.sh` and `logs.sh` do not build. They take the container name from
`.run/docker.last`, which `docker/run.sh` writes on the host after every
healthy start (`load_last_deployment` in `docker/lib.sh`), not from
config.yaml, which the container can write. With no deployment yet they say to
run `docker/run.sh` first. `restart.sh` shares `wait_healthy` with `run.sh`, so
a container that will not come back shows its last log lines instead of
"Ready". `update.sh` always rebuilds, even when the pull brought nothing.

`docker exec ... manage` works against the running container: SQLite's WAL
mode lets the CLI open the database alongside the live server (CLI-22), and it
goes through the same model code, so a change made this way is identical to one
made in the admin panel.

Day-to-day account management still belongs in the admin panel; the CLI is the
recovery path for when nobody can get in.

API keys go through the same door, which is what lets a deploy script hand a
CI system a credential without anyone signing in first:

```bash
docker exec -it <name> python -m app manage create-key --user-id 1 --name "CI" --days 90
docker exec -it <name> python -m app manage list-keys
docker exec -it <name> python -m app manage revoke-key --key-id <id>
```

`list-keys` is the standing answer to "what has programmatic access to this
deployment", and worth reading before assuming the answer is nothing.

If the container is stopped, run a one-off with the same two mounts:

```bash
docker run --rm -v "$(pwd)/data:/app/data" \
  -v "$(pwd)/config/config.yaml:/app/config/config.yaml:ro" \
  -v "$(pwd)/config/secret.key:/app/config/secret.key:ro" \
  <image> manage reissue-login --user-id 1
```

The `secret.key` mount is what carries the key; without it the stored
records cannot be decrypted.

## Running without Docker

For development and internal boxes (OPS-7 to OPS-17):

```bash
scripts/run.sh                       # (re)start the server
scripts/login.sh                     # the owner's login link, from whatever is live
scripts/run.sh manage list-users     # any arguments: the CLI, server untouched
```

`scripts/run.sh` creates `.venv` if it is missing and runs `pip install -r
app/requirements.txt` whenever that file is newer than `.venv/.requirements.stamp`
-- all before stopping anything, so a failed install leaves the old server up.
It records its own pid in `.run/server.pid` just before `exec`ing
`python -m app`, and only signals that pid if it is still a `... -m app`
process whose working directory is this checkout. The venv path is not part of
that check on purpose: a macOS framework Python re-executes `.venv/bin/python`
as `Python.app/.../Python`, so it never shows up in `ps`. With arguments it
runs `python -m app` with them and leaves the server alone; `manage` is safe
alongside it because SQLite runs in WAL mode. It reads `config shell server`,
so every path and the URL are resolved by the app exactly as the server will
resolve them. The readiness poll is 40 x 0.5 s. The shared helpers are in
`scripts/lib.sh`.

`scripts/login.sh` passes `--uses` and `--expires` straight through and takes
`--user-id`; `scripts/login.bat` takes the same. The local and container
deployments keep separate databases, so it always says which one the link is
for. Its errors name a missing `.venv` as well as a missing config.

On Windows, `scripts\run.bat` and `scripts\login.bat` take the same
arguments and do the same, reading `config shell --format bat` and using
PowerShell for the port owner and the readiness check. `run.bat` uses
`.venv\Scripts\python.exe` (the venv is created with the `py` launcher when
there is one, since a bare `python` is often the Microsoft Store stub). OPS-24
lists what differs; the reason for matching the old server by image path is
that on Windows the venv launcher does show up in the process list, and it
starts the real interpreter as a child, which is why the whole tree is killed
(`taskkill /T /F`).

It runs from the project directory, so `./config/config.yaml` is the one found (and
`app` is importable). State goes to `~/.config/<slug>/` unless
`server.app_dir` says otherwise; `python -m app manage paths` reports where.
It has no sandbox (OPS-12): use Docker for anything long-lived or
internet-facing.

## Backups

The rules are BAK-1 to BAK-12 in `../../webserver-spec/spec/08-background.md`.
The state is `data/` plus `config/secret.key` and `config/config.yaml`.
`VACUUM INTO` makes the live copy possible: it copies one fixed moment,
including what is still in `app.db-wal`, which copying `app.db` by hand would
miss.

```bash
docker exec <container-name> python -m app manage backup
docker cp <container-name>:/app/data/backups/backup-<time>.tar.gz .
```

The file belongs to the container's user on a Linux host, which is what
`docker cp` is for.

**`secret.key` is not in a backup unless you pass `--include-key`** (BAK-6),
so keep a copy of the key apart from your backups. Say this explicitly when
setting backups up; it is the kind of thing discovered at the worst possible
time.

Put one back with:

```bash
docker/restore.sh path/to/backup.tar.gz
docker/restore.sh path/to/backup.tar.gz config/secret.key.retired-<date>
```

The script is OPS-38; what it leaves behind is BAK-10. Delete the
`*.before-restore-*` files once you are happy.

`configuration.md` covers the equivalent outside Docker, where the key may
live inside the app directory instead.

## Stopping

The timings are JOB-9 and OPS-9. `docker/run.sh` passes `--stop-timeout 20`
because Docker's default of ten would kill the process before the log and the
database close, and `scripts/lib.sh` waits 20 seconds before SIGKILL. See
"Stopping cleanly" in `architecture.md`.

## Health, readiness and metrics

`/api/health`, `/api/ready` and `/metrics` are MON-1 to MON-3 in
`../../webserver-spec/spec/08-background.md`. Do not point the container
`HEALTHCHECK` at `/api/ready`: a database problem would turn into a restart
loop.

To scrape: set `metrics.enabled: true`, mint an admin key from the browser (or
`manage create-key --user-id 1 --name prometheus --role admin --days 90`), and
give it to Prometheus as a bearer token:

```yaml
scrape_configs:
  - job_name: myapp
    scheme: https
    authorization:
      credentials_file: /etc/prometheus/myapp.key
    static_configs:
      - targets: [app.example.com]
```

Series are listed under "Monitoring" in `architecture.md`.

## Live updates through a proxy

`/api/changes` (any page with a live screen) and `/api/owner/logs/stream` are
long-lived responses (LIVE-3). Two things in front of them can get in the way:

- **Buffering.** The response sends `X-Accel-Buffering: no`, which nginx
  honours. For anything else turn response buffering off for that path, or
  events arrive in lumps or not at all.
- **Idle timeouts.** A `: ping` goes out every 15 seconds, so a proxy read
  timeout of 30 seconds or more is fine. nginx's default of 60 is.

## Behind a proxy: uploads

Nothing special is needed: a file arrives as pieces of 768 KiB (FILE-5), under
the default limits of nginx (`client_max_body_size 1m`) and most other proxies.
Raising `files.max_file_bytes` does not change that. A proxy rate limit does
need to allow for the pieces, about 1.3 requests per megabyte.

## Tuning

Every knob is a key in `config.yaml` (`../../webserver-spec/spec/09-config.md`
lists them); `config/defaults.yaml` documents all of them with their defaults.

Change a setting from the owner's Settings screen, or edit the project's
`config/config.yaml` on the host: `[live]` keys apply within seconds,
`[restart]` keys on `docker restart <name>`, and `docker:` keys on the next
`docker/run.sh`. The image stays the same across environments;
each deployment's `config.yaml` is what differs. See `configuration.md`.
