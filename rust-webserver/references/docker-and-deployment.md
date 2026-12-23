# Docker and deployment

What the container and its scripts do, and why. The rules are spec 11
(`../../webserver-spec/spec/11-ops.md`, OPS and CLI). Run the scripts from the
project root.

## The scripts

| Script | What it does |
|---|---|
| `docker/run.sh [--accept-docker-changes]` | build, then replace the container and wait until it is healthy |
| `docker/build.sh [tag]` | build `<docker.image>:latest`, and also `<docker.image>:<tag>` |
| `docker/restart.sh` | restart the container the last `run.sh` started, with no rebuild |
| `docker/logs.sh [docker logs flags]` | follow the log: the last 200 lines, then new ones |
| `docker/update.sh [--accept-docker-changes]` | `git pull --ff-only` on `master` or `main`, then `run.sh` |
| `docker/login.sh [user-id] [--new "Name"] [--admin\|--viewer] [--list] [--uses N] [--expires D]` | a login link from the running container |
| `docker/restore.sh <backup.tar.gz> [old-secret.key]` | put a backup back |
| `docker/rotate-key.sh --yes` | move the deployment to a new secret key |
| `docker/lib.sh` | shared by the others; sourced, not run |

A script that works on a running deployment (`restart`, `logs`, `login`) acts on
the container the last `run.sh` started, which `.run/docker.last` records on
the host.

There is no docker-compose. The whole `docker run` is on one screen in
`docker/run.sh`, so every hardening choice is visible where it takes effect.

## How the scripts read the config

`config.yaml` is read through the image, not on the host. `build_image` in
`docker/lib.sh` builds the image, then runs `config shell docker` in a
throwaway container (no network, read-only, no capabilities) and evaluates
what it prints. The binary inside is the YAML parser, so the scripts get the
defaults and the validation the server uses, and the host needs nothing but
Docker. It also means the image is tagged after it is built, because its name
is in the config.

The version is the UTC build time (`2026.10.23-1412`). The commit, and the
skill and commit named in `.skill-origin.yaml`, go beside it into
`/app/build-info` and are shown by `server version` and `/api/me`. They are not
compiled in, so only a change to the source compiles the server again. That
takes minutes the first time and after each change; otherwise a script that
builds the image is done in seconds.

## The first run

With no `config/config.yaml`, `docker/run.sh` writes one and a
`config/secret.key` (both mode 0600), prints what to review, and stops:

- `server.secure_cookies`: true behind HTTPS, false only for plain
  `http://localhost`;
- `server.trusted_proxies`: where the proxy reaches the app from;
- `docker.bind_address` and `docker.host_port`.

Run it again to start. The first start of a fresh data directory prints the
owner's login link between lines of hyphens. For another link at any time:
`scripts/login.sh --docker`, or `docker/login.sh`.

`docker/run.sh` refuses a data directory that is not empty and holds no
`control.db` and no `.{{PROJECT_SLUG}}-data` marker, so it does not take over
a folder that is not this app's. To use such a folder on purpose, `touch` the
marker in it.

## The container

`docker/Dockerfile` has two stages:

- **builder**, `rust:1-alpine`: the dependency layer is cached on
  `Cargo.toml` and `Cargo.lock` alone, then the sources are built with
  `cargo build --release --features container`. The musl target gives one
  statically linked binary.
- **runtime**, `alpine:3.24`: only `ca-certificates` is added (webhooks and
  mirrors make HTTPS calls). The user is `app`, uid and gid 10001. The image
  holds `/app/server` and nothing else: no `config.yaml`, no `secret.key`, no
  `static/`, no `language.yaml`. They are mounted or compiled in.

`--features container` pins the layout into the binary, so there is no `ENV`:
config at `/app/config/config.yaml`, state in `/app/data`, the control socket
at `/tmp/control/control.sock`, and listening on `0.0.0.0`. `server.host` and
`server.app_dir` in the file are ignored inside it.

`docker/run.sh` starts it with:

| Flag | What it does |
|---|---|
| `-v <data_dir>:/app/data` | the only writable place, owned by uid 10001 |
| `-v config/config.yaml:/app/config/config.yaml` | writable, so the Settings screen can save it |
| `-v config/secret.key:/app/config/secret.key:ro` | read-only |
| `--read-only` | the container cannot write to its own filesystem |
| `--tmpfs /tmp:rw,noexec,nosuid,size=<docker.tmpfs_size>` | scratch space, and the control socket |
| `--cap-drop ALL`, `--security-opt no-new-privileges:true` | no capabilities, none gained |
| `--pids-limit`, `--memory`, `--cpus` | from `docker.*` |
| `--restart <docker.restart>`, `--stop-timeout 20` | restart policy; 20 seconds to stop |
| `-p <bind_address>:<host_port>:<server.port>` | the published port |

The image's `HEALTHCHECK` is `/app/server health`. It asks `GET /api/health`
(2 second timeout) on the port in the same `config.yaml`, and that route touches
nothing, so a slow query cannot get a healthy container killed. `/api/ready`
is the one that checks the database, for a proxy or a monitor.

`config.yaml` is mounted writable and the container could rewrite its
`docker:` section, so `docker/run.sh` keeps the section it last used in
`.run/docker.last` on the host and refuses a change until someone at the host
agrees, with a prompt or `--accept-docker-changes`. With no terminal and no
flag it stops.

`.dockerignore` keeps `config.yaml`, `secret.key`, `data/`, `target/` and
`.git` out of the build context. An image layer is forever, so a key must
never be in one.

Behind a reverse proxy, set `server.public_url` and `server.trusted_proxies`.
Behind Cloudflare, read `../../webserver-spec/guides/deploy-cloudflare.md`.

## The manage command

`server manage [--instance <id|c>] <command> [flags]` is the account and
operations CLI (spec CLI-8, CLI-9). In the container:

```bash
docker exec -it <container> /app/server manage list-users
```

On a host: `scripts/run.sh manage list-users`, or `target/debug/server manage
...`. The container is named `docker.container`, which is the slug by default.

How it reaches the data: because redb lets one process open a database,
`manage` first tries the control socket of the running server and prints
`[manage] running server via <socket>` on stderr (CLI-13). With no server, it
opens the files itself. `--instance <iid>` picks an instance, and `--instance
c` the owner's own account in control; it may be left out while exactly one
instance is active (CLI-9). A flag is `--name value` or `--name=value`.

| Command | Flags | |
|---|---|---|
| `bootstrap-admin` | `--name`, `--force` | the first admin, and its link |
| `create-login` | `--name`, `--role admin\|user\|viewer`, `--uses`, `--expires` | a new account and its link |
| `reissue-login` | `--user-id`, `--uses`, `--expires` | a fresh link: once, 30 minutes |
| `list-instances` | | id, name and status of every instance |
| `list-users` | | id, name, role, status |
| `set-disabled` | `--user-id`, `--enable` | disable, or re-enable |
| `revoke-access` | `--user-id` | ends the links, sessions, keys and password; keeps the account (AUTH-21) |
| `reset-2fa` | `--user-id` | with `two_factor` |
| `delete-user` | `--user-id`, `--yes` | |
| `transfer-owner` | `--user-id` | |
| `list-keys` | `--user-id` | |
| `create-key` | `--user-id`, `--name`, `--role`, `--days` | `--days 0` never expires |
| `portal-connect` | `--name`, `--days` | the key ProjectPortal holds; in the owner's own account unless `--instance` says otherwise |
| `revoke-key`, `delete-key` | `--key-id` | revoke keeps the record |
| `create-invite` | `--user-id`, `--label`, `--uses`, `--days` | with `invite_links` |
| `backup` | `--out`, `--include-key` | safe while the server runs |
| `restore` | `--from`, `--yes`, `--key-file` | the server must be stopped |
| `restore-instance` | `--from`, `--yes`, `--instance`, `--key-file` | one instance's export |
| `rotate-key` | `--yes`, `--new-key-file` | the server must be stopped |
| `paths` | | where everything is |
| `logs` | `--day`, `--q`, `--limit` | with `logs` |

The reference for each is spec CLI-9 to CLI-14. A link or key the CLI shows
is printed once, in a block framed by 72 hyphens and headed `LOGIN LINK --`,
`INVITE LINK --` or `API KEY --`; it is not stored and cannot be shown again.

`restore` and `rotate-key` do not open the database, so a damaged one can be
put right, and they refuse while a server runs. `paths` and `logs` read only
files and work when everything else fails.

## Backups and restoring

A backup is one `.tar.gz`: `control.db`, every instance's `app.db` and
`storage/`, `config.yaml`, a manifest, and `secret.key` only with
`--include-key` (BAK-6). It is made while the server runs: each database is
copied by a consistent snapshot, and `uploads/` is skipped. Names are
`backup-<stamp>.tar.gz`, or `auto-<stamp>.tar.gz` from the scheduled job
(`backups.*` settings; with the `backups` feature). A backup is never
overwritten.

A restore (`manage restore`, or `docker/restore.sh`) checks everything before
it touches the data. It refuses a backup that the current key cannot read, and
asks for `--key-file` (or the script's second argument) when the backup was
made under another key. What it replaces is kept beside the data as
`control.db.before-restore-<stamp>` and `instances.before-restore-<stamp>`,
and the backup's own `config.yaml` is kept as `config.yaml.from-backup-<stamp>`.
The live `config.yaml` and `secret.key` are never replaced. A backup made
before instances (format 1) is refused; see `deviations.md`.

`manage backup --out` takes a file or a folder, default `<app dir>/backups`.
One instance is exported, and put back, with `restore-instance`.

A backup of `data_dir` alone does not carry the key: the config and the key
are mounted separately. Keep `secret.key` somewhere else, safely. With the key
lost, no record can be read.

## Rotating the key

`docker/rotate-key.sh --yes` (or `manage rotate-key --yes` on a host with the
server stopped) seals every database, file, webhook secret, two-factor secret
and log line again under a new key (CRYPTO-25 to CRYPTO-30). The container
cannot do it alone, because `secret.key` is mounted read-only. So the script:

1. writes `config/secret.key.next`;
2. runs a container on the data, with the app stopped, which writes the
   `.rotate/pending` marker and moves the data onto the new key;
3. keeps the old key as `config/secret.key.retired-<stamp>`, puts the new one
   in its place and clears the marker.

Stopped at any point, running it again finishes the same rotation. Until then
the server refuses to start rather than run on a key that does not match the
data. Keep the retired key as long as any backup older than the rotation is.

## Portable binaries

`scripts/build.sh [os/arch ...]` builds one executable per target in
`build.targets`, into `build.output_dir`, with the whole frontend compiled in.
The binary is called `<build.binary_name>_<version>_<os>_<arch>`. The target
that is this machine's own is built with `cargo build`. Any other needs
`cargo-zigbuild`, Zig, and its Rust target (`rustup target add <triple>`); the
script prints the line for each missing one. Linux targets are always musl.

The binary needs no Docker and no Rust. It creates its config and key on a
first run and prints the owner's link, like a container does. It lacks what
Docker gives: the read-only filesystem, the dropped capabilities and the
limits. Use Docker for anything internet-facing and long-lived.

## Without Docker

`scripts/run.sh` builds with `cargo build` and runs `target/debug/server` in
the foreground, as described in `SKILL.md`, Step 4. It is for development and
internal boxes. Over plain `http://` set `server.secure_cookies: false`.

## Operating

- **Health and readiness.** `GET /api/health` answers while the process runs.
  `GET /api/ready` waits up to 2 seconds for one shared check of the control
  database (its schema is current, and it has an owner). Both, and
  `/metrics`, keep answering in maintenance mode.
- **A stop.** The server stops accepting, gives requests 10 seconds to
  finish and jobs 5, then closes the databases and the control socket.
  `--stop-timeout 20` leaves room for that.
- **Streams through a proxy.** Live updates are an event stream. The server
  sends `X-Accel-Buffering: no`; a proxy that buffers anyway must be told not
  to.
