# Docker & deployment reference

What the scripts, the image and the container do is in
`../../webserver-spec/spec/11-ops.md` (OPS-1 to OPS-42). This file keeps the
reasons behind the choices and what is specific to the Go template.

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
then runs *its* binary (`config shell docker`) in a throwaway container with
no network, a read-only root, and no capabilities, and `eval`s the
single-quoted assignments it prints. So the deploy gets the server's own
defaults and strict validation, and needs nothing on the host but Docker. The
image name lives in `config.yaml` too, which is why it is applied with
`docker tag` after the build rather than passed to it. An extra tag is a
positional argument: `docker/build.sh v1.2.3`. The build says which
Dockerfile and which config file it used (or that there is none yet and the
image is named from the defaults), and stops early with a plain message when
`docker` is missing or its daemon is not answering.

Both stamp version metadata into the binary the same way `scripts/build.sh` does, so
`docker exec <name> /app/server version` is as informative as a portable
binary (OPS-11, OPS-29).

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

The rules are OPS-25 to OPS-29. What is Go-specific or needs its reason:

- **Multi-stage.** The Go toolchain, module cache, and source exist only in
  the builder stage. The shipped image contains a single static binary and
  nothing else -- the frontend is compiled into it by `go:embed`, and account
  administration is the `manage` subcommand rather than a second executable.
- **No `static/` or `language.yaml` in the image.** `server.static_dir`
  (`./static` beside the config, so `/app/static`) does not exist, so the
  embedded frontend is used; a `language.yaml` in the data directory overrides
  the embedded wording. `config.yaml` and `secret.key` are mounted at run time
  rather than baked in, so one image serves any deployment. Most settings apply
  while it runs; the rest need a restart, never a rebuild.
- **No `ENV`, no `EXPOSE`.** `-tags container` pins the image's fixed
  layout into the binary instead (see "Paths inside the container" and
  `configuration.md`). The port is `server.port`, so a hardcoded `EXPOSE`
  would be stale the first time it changed.
- **`CGO_ENABLED=0`.** A statically linked binary with no libc dependency,
  which is what keeps the runtime image small and sidesteps musl-vs-glibc
  surprises entirely.
- **`-trimpath -ldflags="-s -w"`.** Keeps build-machine paths out of the
  binary and drops debug symbol tables -- smaller, and slightly less detail
  for anyone poking at a compromised container.
- **Dependency layer caching.** `go.mod`/`go.sum` are copied and downloaded
  before the source, so editing Go code does not re-download modules.
  `go.sum` ships with the template, so the first build is reproducible and
  does not silently resolve to newer versions.
- **Non-root user, uid/gid 10001.** `app` is created with `/sbin/nologin`, and
  `USER app` drops root before the entrypoint runs. The number is fixed and
  high on purpose: `docker/run.sh` grants this uid the host's data directory
  and this gid read access to `config.yaml`, and a low system uid is likely to
  belong to a real account on a Linux host, which would get the same access.
- **Only `/app/data` is writable, and only by `app`.** Everything else stays
  root-owned and read-only to the process, so code execution inside the
  container still cannot rewrite the binary or the frontend.
- **Healthcheck is `/app/server health`** (OPS-28, CLI-5). A healthcheck that
  queried the database would let a slow query get a working container killed
  and restarted -- turning a small problem into an outage. Doing it in the
  binary also means the runtime image needs no HTTP client. `/api/ready` (MON-2)
  is the one that touches the database: point a load balancer at that, never
  the healthcheck.

The Go version in `go.mod` and the builder image tag must stay in step.
Dependencies here require Go 1.26; bumping one without the other produces a
confusing toolchain error at build time.

`go.mod` carries two version lines. `go 1.26.0` is the language version.
`toolchain go1.26.9` names the oldest compiler with the standard-library
security fixes the template was last checked against (`govulncheck ./...`
reported nothing reachable with it). A local `go build` on an older 1.26
fetches that toolchain on its own. The `golang` image sets `GOTOOLCHAIN=local`,
so there the image itself must be at least that patch: rebuild with a fresh
pull of `golang:1.26-alpine`, or pin `golang:1.26.9-alpine` if you prefer
explicit bumps. Standard-library fixes ship in Go patch releases, not in
`go.mod`'s `require` list, so re-run `govulncheck ./...` on both the toolchain
and the dependencies before a release -- and scan the built image too, which
`govulncheck` does not cover.

## docker/run.sh choices

The steps in order are OPS-30 to OPS-36. Why, and what is script-specific:

- **Stops on first run for review** (OPS-32). Starting on unreviewed defaults
  would mean guessing at `secure_cookies` and `trusted_proxies`.
- **Checks that Docker can see the project at all** (OPS-33). Docker Desktop
  and colima run the daemon in a VM that shares only some host paths (colima
  shares your home directory). Mount anything outside those and Docker
  silently mounts an empty directory from inside the VM: `config.yaml` arrives
  as a directory, and the database would live in the VM where no host backup
  ever finds it. The script checks that `config.yaml` and `secret.key` arrive
  as files and that a probe written to the data directory appears on the host,
  and stops with an explanation if not.
- **Names whatever holds the host port.** With its own old container
  removed, anything still listening on `docker.host_port` is something else,
  and `docker run` would fail with a bind error after creating the
  container. The script names the process (and the container, if it is one)
  and stops instead.
- **`--stop-timeout 20`.** Docker's default of ten would kill the process
  before the activity log and the database close (JOB-9).
- **`server.trust_proxy: true` plus `server.trusted_proxies`** make Fiber
  believe `server.proxy_header`. Both are required: Fiber with `TrustProxy` on
  and no allowlist trusts no proxy at all (every visitor shares the proxy's
  budget, and one noisy client blocks the rest), and the config check refuses
  `trust_proxy: true` with an empty list. The header is read right to left
  skipping trusted hops, and only once it parses as an IP. The template ships
  set up for Cloudflare Tunnel with `cloudflared` on the host; the address
  choices and the reasoning are in
  [deploy-cloudflare.md](../../webserver-spec/guides/deploy-cloudflare.md). It
  is only correct while clients cannot reach the backend except through that
  proxy, so keep `docker.bind_address` on loopback. `docker/run.sh` reminds you
  if it is turned off (OPS-31).
- **`config.yaml` is rewritten in place inside the container** (CFG-24,
  CFG-36 in `../../webserver-spec/spec/09-config.md`). A single file
  bind-mounted into a container cannot be replaced by renaming a new file over
  it, and `/app/config` is root's and read-only anyway. On the host, edit it
  with something that saves in place too (vi, nano, VS Code do). An editor that
  writes a new file and renames it over the old one leaves the container
  holding the old file, because a bind mount follows the file, not the name;
  `docker/restart.sh` picks the new file up.
- **Guards `docker.data_dir`** (OPS-34, OPS-35). The Settings screen refuses to
  change `docker:` (and `build:`) from inside the container. The `.<slug>-data`
  marker is written as root inside the container as well as from the host,
  because after the first chown the host user can no longer touch anything in
  the data directory on Linux. The `.run/docker.last` copy is written on the
  host and never mounted. The check runs inside `build_image`, so `build.sh`,
  `restore.sh` and `rotate-key.sh` ask too.
- **`--read-only`** plus a `noexec,nosuid` tmpfs for `/tmp`: the container
  cannot write to its own filesystem. This is what turns the Dockerfile's
  ownership choices into an actual guarantee. The tmpfs also holds the control
  socket, so running the image `--read-only` without it stops the server at
  startup unless `server.control_socket` is `false`.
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

The binary in the image is built with `-tags container`, which pins the app
directory to `/app/data` and the config file to `/app/config/config.yaml`
(with `secret.key` beside it), overriding `server.app_dir` and the
`~/.config/<slug>` default that apply outside a container (OPS-27). A
container has no meaningful home directory, and the point of the mounts is
that state lives on the host.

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

- **Linux**: the host's ownership is real. The container user (uid 10001 in
  this image) needs to be granted it, so the chown/chgrp the script attempts
  matters.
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
docker exec -it <container-name> /app/server manage list-users
docker exec -it <container-name> /app/server manage reissue-login -user-id 1
```

`reissue-login` and `create-login` take `-uses 5|unlimited` and
`-expires 30m|12h|7d|never` (CLI-9; see `architecture.md`, Reusable login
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

**bolt allows one process to open the database**, and the running server holds
it. `docker exec ... manage` still works, because the server listens on
`/tmp/control/control.sock` inside the container and the CLI goes through it
rather than opening the file (CLI-15 to CLI-19; why the socket is on tmpfs:
"Why the container's socket is on tmpfs" in `architecture.md`):

```bash
docker exec -it <name> /app/server manage list-users
docker exec -it <name> /app/server manage reissue-login -user-id 1
```

Day-to-day account management still belongs in the admin panel; the CLI is the
recovery path for when nobody can get in.

API keys go through the same door, which is what lets a deploy script hand a
CI system a credential without anyone signing in first:

```bash
docker exec -it <name> /app/server manage create-key -user-id 1 -name "CI" -days 90
docker exec -it <name> /app/server manage list-keys
docker exec -it <name> /app/server manage revoke-key -key-id <id>
```

`list-keys` is the standing answer to "what has programmatic access to this
deployment", and worth reading before assuming the answer is nothing.

If the container is stopped, or it was started with
`server.control_socket: false`, run a one-off with the same two mounts:

```bash
docker stop <name>
docker run --rm -v "$(pwd)/data:/app/data" \
  -v "$(pwd)/config/config.yaml:/app/config/config.yaml:ro" \
  -v "$(pwd)/config/secret.key:/app/config/secret.key:ro" \
  <image> manage reissue-login -user-id 1
docker start <name>
```

The `secret.key` mount is what carries the key; without it the stored
records cannot be decrypted. Stop the container first in every case (CLI-18).

### Behind a proxy: uploads

Nothing special is needed: a file arrives as pieces of 768 KiB (FILE-5), under
the default limits of nginx (`client_max_body_size 1m`) and most other proxies.
Raising `files.max_file_bytes` does not change that. A proxy rate limit does
need to allow for the pieces, about 1.3 requests per megabyte.

### Behind a proxy: live updates

A stream is one long response, and two proxy defaults break it. nginx buffers
responses, which `X-Accel-Buffering: no` on the stream turns off (LIVE-3);
anything else needs the same done in its own config. Proxies also close a
response that goes quiet: keep the read timeout above the 15-second heartbeat.
The streams are `/api/changes` (any page with a live screen) and
`/api/owner/logs/stream`. In nginx:

```nginx
location ~ ^/api/(changes|owner/logs/stream)$ {
    proxy_pass http://127.0.0.1:PORT;
    proxy_http_version 1.1;
    proxy_set_header Connection "";
    proxy_buffering off;
    proxy_read_timeout 60s;
}
```

### Scraping `/metrics`

Set `metrics.enabled: true` and make an admin API key just for this (MON-3),
then give it to Prometheus as a bearer token:

```yaml
scrape_configs:
  - job_name: myapp
    authorization:
      credentials_file: /etc/prometheus/myapp.key
    static_configs:
      - targets: ["myapp.example.com"]
    scheme: https
```

The key is admin-level, so treat the file like any other credential.

## Running from a checkout (scripts/run.sh, scripts/login.sh)

For development and internal boxes, without Docker (OPS-7 to OPS-17):

```bash
scripts/run.sh                       # (re)start the server
scripts/login.sh                     # the owner's login link, from whatever is live
scripts/run.sh manage list-users     # any arguments: the CLI, server untouched
```

`scripts/run.sh` always runs `go build -o ./<slug>`; Go's build cache makes
that a near-instant no-op when nothing changed and a real rebuild when any
`.go` file, `go.mod`, or the embedded `static/` / `config/` did. The build
happens before anything is stopped, so a compile error leaves the old server
up. It then reads `config shell server`, so every path and the URL are
resolved by the binary exactly as the server will resolve them. It records its
own pid in `.run/server.pid` just before `exec`ing the binary, and only
signals that pid if its command line is still `<checkout>/<slug>`. The
readiness poll is 80 x 0.25 s. The shared helpers are in `scripts/lib.sh`.

Running it again from another terminal is how you restart. With arguments it
runs the binary with them and leaves the server alone; `manage` reaches the
live server over its control socket.

`scripts/login.sh` takes `--uses` and `--expires` and passes them on unchanged
(Go's flag package takes `--uses` as well as `-uses`); `scripts/login.bat` takes
the same. `--new "Grace"` (with `--admin` or `--viewer` for those roles) makes
a new account and prints its link, and `--list` shows every account.
`docker/login.sh` does all of it against the container with nothing but
Docker on the host. The local and
container deployments keep separate databases, so it always says which one the
link is for.

On Windows, `scripts\run.bat` and `scripts\login.bat` take the same arguments
and do the same, reading `config shell -format bat` and using PowerShell
for the port owner and the readiness check. It needs only `go`, plus
PowerShell (built into Windows). OPS-24 lists the three differences Windows
forces: `run.bat` builds to `.run\<slug>.exe` (one-offs run that copy and never
touch the live one), finds the old server by image path, and kills it instead
of draining it; bolt is crash-safe and `control.Listen` clears the stale
socket on the next start.

Run from the checkout, `./static` is served from disk, so frontend edits need
only a page reload. Like a portable binary, it has no sandbox (OPS-12).

## Portable binaries (scripts/build.sh)

`scripts/build.sh` cross-compiles a self-contained executable per platform into
`dist/`, plus `SHA256SUMS` (OPS-21 to OPS-23). Each one carries the whole
frontend, so it runs with no Docker, no Go toolchain, and no files beside it.

```bash
scripts/build.sh                  # every target
scripts/build.sh linux/amd64      # just one
```

Three choices make that work: `CGO_ENABLED=0` (static linking, so there is no
libc version to match), `go:embed` (the frontend is inside the binary), and
bolt (the database is one file the binary creates on first run).

The binary name, output directory, and default target list are the
`build:` section of `config.yaml`, read through `go run . config shell build`.

`build.sh` stamps version, commit, and build date via `-ldflags -X`, so
`./myapp version` can identify a binary once a few copies are in circulation.
`-trimpath` keeps checkout paths out, so building the same commit twice gives
the same bytes.

**When to use which.** Docker is where the sandboxing lives -- read-only
filesystem, dropped capabilities, pid and memory limits, restart policy. A
portable binary has none of that; it is a normal process with the invoking
user's permissions. Use binaries for an internal box with no container
runtime, a Pi, a demo, or handing someone a copy. Use Docker for anything
long-lived or internet-facing. Do not let a bare binary end up on a public
host on the assumption that it is equally protected.

On first run the binary writes `~/.config/<slug>/config.yaml` and a
`secret.key` with a fresh key. Whoever runs the binary owns backing that file
up with the data, and `server.secure_cookies` must stay true anywhere real.
Distributing an executable is a trust decision for whoever receives it, which
is why `build.sh` writes `SHA256SUMS` -- give them a way to check what they
got is what you built.

## Backups

The rules are BAK-1 to BAK-12 in `../../webserver-spec/spec/08-background.md`.
The state is `data/` plus `config/secret.key` and `config/config.yaml`.
bolt makes the live copy possible: it copies the database from a read
transaction, which sees one fixed moment and holds up no writer.

```bash
docker exec <container-name> /app/server manage backup
docker cp <container-name>:/app/data/backups/backup-<time>.tar.gz .
```

The file belongs to the container's user on a Linux host, which is what
`docker cp` is for.

**`secret.key` is not in a backup unless you pass `-include-key`** (BAK-6),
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

`configuration.md` covers the equivalent for portable binaries, where the key
lives inside the app directory instead.

## Tuning

Every knob is a key in `config.yaml` (`../../webserver-spec/spec/09-config.md`
lists them); `config/defaults.yaml` documents all of them with their defaults.

Edit the project's `config/config.yaml` and re-run `docker/run.sh` (or just
`docker restart <name>` for a `server:` or `auth:` change, since the file is
mounted rather than baked in). The image stays the same across environments;
each deployment's `config.yaml` is what differs. See `configuration.md`.
