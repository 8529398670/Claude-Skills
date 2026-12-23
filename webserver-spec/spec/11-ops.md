# 11. Operations: scripts, containers, the CLI, the portal contract

## Purpose

How the server is run, packaged, administered and managed from outside. Four
doors, all driven by the same `config/config.yaml`: the **scripts** that run it
from a checkout, the **container** that ships it, the **CLI** (`manage`,
`config`, `health`, `version`) that administers it, and the **portal contract**
that ProjectPortal manages it through. Rule prefixes: `OPS-` (scripts, container,
demo mode), `CLI-` (the CLI and the Go control socket), `PORTAL-` (the contract).

## Rules

### Scripts: shared by all of them

- **OPS-1** A script MUST NOT parse `config.yaml` and MUST NOT read an
  environment variable for configuration (OVR-5). It asks the app:
  `config shell <section>` prints `key=value` assignments, resolved exactly the
  way the server resolves them (defaults, strict decoding, validation, paths,
  URL). Format `sh` single-quotes each value so it is inert under `eval`;
  format `bat` is plain `key=value` with CRLF, for `for /f`. Sections:
  `server` and `docker` in every template, `build` in Go and Rust. The secret key
  itself MUST NOT be printed, only its path.
- **OPS-2** `config shell server` prints: `config_file`, `config_exists`,
  `secret_file`, `secret_exists`, `project_dir`, `app_dir`, `database`,
  `database_exists`, `static_dir`, `static_on_disk`, `language_file`,
  `language_on_disk`, `host`, `port`, `url`, `url_source`, `public_url`,
  `secure_cookies`, `trust_proxy`. `database` is the path of `control.db`,
  which the scripts look for to tell a fresh install from one with data. Go
  and Rust add `control_socket` and `control_socket_path`. `config shell docker` prints `docker_image`,
  `docker_container`, `docker_bind_address`, `docker_host_port`,
  `docker_publish`, `docker_data_dir`, `docker_restart`, `docker_memory`,
  `docker_cpus`, `docker_pids_limit`, `docker_tmpfs_size`, `server_port`,
  `server_secure_cookies`, `server_trust_proxy`, `docker_url`,
  `docker_url_source`. `docker_publish` is
  `<bind>:<host_port>:<server.port>`, the bind address in `[]` when it contains
  a colon. Go's `build` prints `build_binary_name`, `build_output_dir`,
  `build_targets` (space-separated).
- **OPS-3** A config that does not validate MUST stop the script before
  anything is started or replaced; the script says so and exits 1.
- **OPS-4** What the scripts print MUST be what will happen: URL with its
  source (`server.public_url` or the local address), config file, secret file,
  app dir, database (existing or new), whether static and language come from
  disk or the built-in copy. They say where each came from, never guess.
- **OPS-5** Scripts live in `scripts/` (checkout) and `docker/` (container).
  Every `.sh` is bash with `set -euo pipefail` and changes to the project root
  first. `lib.sh` in each folder is sourced, never run, and is not executable.
  `scripts/run` and `scripts/login` each have a Windows twin (`.bat`) with the
  same arguments and behavior, except where OPS-24 says otherwise.
- **OPS-6** A script that is not given a thing to do MUST say how it is used
  and exit non-zero (`docker/run.sh` with an unknown argument, `docker/restart.sh`
  with any, `docker/restore.sh` without a file, `docker/rotate-key.sh` without
  `--yes`).

### scripts/run.sh

- **OPS-7** `scripts/run.sh` with no arguments, in this order:
  1. prepare the code (Go: `go build`; Python: create or refresh `.venv`);
     a failure here exits 1 and leaves the already-running server untouched;
  2. `config migrate` on `./config/config.yaml` (moves an old
     `server.secret_key` into `secret.key`; silent when there is nothing to do);
  3. read the config; **first run**: with no `config/config.yaml`, write it and
     `secret.key` (`config init`), print `First run: wrote <file>`, the URL and
     where it came from, the `secure_cookies` warning if the URL is `http://`
     and `server.secure_cookies` is true (with the line number to change), and
     exit **0 without starting**;
  4. `secret.key` missing while the database exists: print an error saying to
     restore the key from backup, exit 1 (a new key cannot read the database);
  5. stop the copy this checkout started last (OPS-9);
  6. if anything else listens on `server.port`, or `/api/health` already
     answers, print `ERROR: port N (server.port) is already in use` naming the
     owner process when `lsof` can, the config line to change, and, when the
     checkout's docker container publishes that host port, its name; exit 1;
  7. warn when `secure_cookies` is true and the URL is `http://`;
  8. print the banner (OPS-4) ending with
     `A login link for the owner any time: scripts/login.sh`;
  9. beside the server, poll `server.port` through the app's own `health`
     command every 250 ms (Go) or 500 ms (Python) for 20 seconds and print
     `Ready: <url>`, or `Not answering on port N after 20 seconds`;
  10. write the shell's pid to `.run/server.pid` and `exec` the server, so that
      pid is the server's. The server runs in the foreground; Ctrl-C stops it.
- **OPS-8** Arguments: `stop` alone stops this checkout's server and prints
  `Stopped.` (or `No server started by this checkout is running.`). Any other
  arguments are a one-off: the same prepare step, then the app is run with those
  arguments and the running server is left alone. `scripts/run.sh manage ...`
  and `scripts/run.sh config ...` are therefore the CLI of OPS-11.
- **OPS-9** "The copy this checkout started" is the process named by
  `.run/server.pid` that is still that server (Go: its command line is this
  checkout's binary; Python: its command line ends in `-m app` and its working
  directory is this checkout). A stale pid MUST NOT be killed. Stopping sends
  TERM, waits up to 20 seconds, then KILL, and removes the pid file. The server
  finishes within 15 seconds of TERM (10 for requests, 5 for jobs), so 20 is
  the point at which something is stuck.
- **OPS-10** `.run/` holds the pid file and, when the server was started
  detached, `server.log`. When the script makes the log, `.run/` MUST be mode
  0700 and the log 0600 whatever the umask, and an existing looser one is
  tightened: a first run's log holds the owner's one-time login link.
- **OPS-11** Version stamping (Go and Rust): a local build is stamped with the UTC build
  time `YYYY.MM.DD-HHMM` as `version`, the short git hash (or `unknown`) as
  `commit`, and the `skill` and `commit` read from `.skill-origin.yaml`
  (empty without the file). Python has no build step; the same values come from
  the image's `app/build_info.py` in a container, and `/api/me` reads the skill
  origin from `.skill-origin.yaml` otherwise. Rust compiles the stamps into a
  portable binary only; the image and a local build keep them in a file named
  `build-info` beside the binary, so that a new build time does not compile an
  unchanged app again (which would keep an app down for minutes while its key
  is rotated).
- **OPS-12** `scripts/run.sh` is for development and internal boxes: a plain
  process with the user's permissions. The scripts MUST say so; none of the
  container's isolation (OPS-30) applies.

### scripts/login.sh

- **OPS-13** `scripts/login.sh [USER_ID | --new NAME [--admin|--viewer] | --list] [--uses N|unlimited] [--expires 30m|12h|7d|never] [--docker|--local] [--no-start] [--background]`
  prints a login link for the account (default id 1) from whichever deployment
  of this checkout is live, then says which one it used. `--new NAME` creates
  an account (role `user`, or `admin`/`viewer` with that flag) and prints its
  first link (`manage create-login`); `--list` prints every account (`manage
  list-users`) and never starts a server. `--admin` or `--viewer` without
  `--new`, or a user id with `--new`, is an error. Every flag is passed to
  `manage` in its `--name` form, which both CLIs accept. `-h` and `--help` print
  its header. Any other argument is an error naming what was expected; `--uses`
  and `--expires` without a value are errors. A missing config exits 1 saying to
  run `scripts/run.sh` first. The link comes from `manage reissue-login`, so it
  has the same options and limits as AUTH-15.
- **OPS-14** Where the link comes from (`auto` mode, in order):
  1. this checkout's server is running: `manage reissue-login` against it. If
     the container is running too, say they have separate databases and that
     `--docker` selects the container;
  2. the docker container is running: `docker exec <container> <cli> manage
     reissue-login ...`, after printing the container, its URL and its database
     path on the host;
  3. neither: see OPS-15.
  `--docker` and `--local` force one; `--docker` with the container stopped
  exits 1 with the container's docker status.
- **OPS-15** With nothing running: with `--no-start`, write the link into the
  existing database and print it (exit 1 when there is no database yet: the
  first start creates the owner and prints their link). Otherwise, with a
  database: write the link, print it, then `exec scripts/run.sh` (the server
  runs in this terminal); with none: say the first start prints the owner's
  link, then `exec scripts/run.sh`.
- **OPS-16** `--background` starts the server detached instead (`nohup
  scripts/run.sh` with output to `.run/server.log`, OPS-10) and waits up to 20
  seconds for it to answer; on failure it prints the last 20 log lines and exits
  1. On success it prints the pid, the URL, the database, the log path and
  `scripts/run.sh stop`, then the link. It warns first when the URL is
  `http://` and `secure_cookies` is true. Where the link comes from is an
  Implementation note.
- **OPS-17** The block printed for a credential has the header
  `LOGIN LINK -- <label>`, the URL `<url>/login/<credential>`, a one-line
  description of the link's uses and expiry, the source of the address, and the
  statement that it cannot be shown again. The first-run owner link is headed
  `LOGIN LINK -- first-run admin "<name>"`. `scripts/login.sh --background` and
  `docker/run.sh` find the link in a log by the string `LOGIN LINK`.

### Other scripts in scripts/

- **OPS-18** `scripts/api_docs.sh` rewrites the generated contract files
  (OPS-19 lists them for 12-structure) from the code and is run after any route
  or MCP tool change; the template's tests fail while they are stale.
- **OPS-19** `scripts/contract_check.sh <base_url> < key_file` checks a running
  app against the portal contract, read-only. The key is read from stdin only
  (never an argument, never the process list; it reaches `curl` as a config
  line on stdin). Every call is a GET: `/api/health` (no key), `/api/me`,
  `/api/admin/users?limit=1`; when `capabilities` lists `key_grants` and the key
  may make keys, the keys of the first non-admin account; when it lists
  `admin_sessions`, that account's sessions. Output is one `PASS`, `WARN` or
  `FAIL` line per part, with the refusal's `code` on a failure. Exit 0 when
  nothing failed, 1 when a part failed, 2 for a missing argument, key or `curl`.
  Parts: health up; the key is accepted; role is `admin`; `owner` true is a
  warning (the portal should use an account of its own); `kind` is `service`;
  `contract` under 3 is a warning; `error_codes` listed; the key may make keys;
  its expiry (warning under 30 days); accounts listed; sessions listed, with a
  warning when rows lack `ip` (only the owner and a service account see it).
- **OPS-20** `scripts/check_themes.js` (Node) loads `static/js/theme.js` and
  holds every built-in theme, and every mode of one that has modes, to the
  contrast pairs `Theme.check` defines (the Appearance screen's own check). An
  optional first argument is a JSON list of brand objects; each brand's default
  theme is checked too. It prints `ok: N themes[, M accents]` and exits 0, or
  prints each failing pair with its ratio and exits 1. The test suites run it.

### scripts/build.sh (Go and Rust)

- **OPS-21** `scripts/build.sh [os/arch ...]` builds one self-contained binary
  per target: `CGO_ENABLED=0`, `-trimpath -buildvcs=false`, `-ldflags "-s -w"`
  plus `-X` stamps for version, commit, build date and skill (OPS-11). The
  target list is `build.targets` (default: darwin/amd64, darwin/arm64,
  linux/amd64, linux/arm64, linux/arm, windows/amd64, windows/arm64); targets on
  the command line replace it for that run. `build.binary_name` and
  `build.output_dir` (default `dist`) name the output
  `<binary_name>_<version>_<goos>_<goarch>[.exe]`. With no `config.yaml` the
  defaults apply. The build date is the commit's own timestamp, so the same
  commit built twice gives the same bytes.
- **OPS-22** The binary MUST need nothing beside it: the frontend (`static/`),
  `config/language.yaml`, `config/defaults.yaml`, `config/example_header.yaml`
  and, when those features are present, `config/api.json`, `config/api.md`,
  `config/mcp.json`, `config/mcp.md` are compiled in. A `static/` directory in
  the project directory (the folder holding `config/`), or a `language.yaml` in
  the app dir, wins over the compiled-in copy; the API and MCP references are
  embedded only, because a copy on disk could only disagree with the routes.
- **OPS-23** After building, the script writes `SHA256SUMS` in the output
  directory (`shasum -a 256`, else `sha256sum`), prints how to run a binary and
  the two things to pass on (back up `secret.key` with the database;
  `secure_cookies` true anywhere real), and exits 1 if any target failed.

### Windows

- **OPS-24** `scripts/run.bat` and `scripts/login.bat` differ from the shell
  versions only where Windows forces it: there is no pid file (the old server is
  the process whose executable path is this checkout's: Go `<slug>.exe`, Python
  `.venv\Scripts\python.exe` with a command line ending `-m app`); it is killed,
  not drained (the store survives a kill: bolt is crash-safe, SQLite's WAL
  recovers); the foreground server writes no log file, so a first run's link is
  only on screen. Go builds into `.run\` and copies over `<slug>.exe` once the
  old server has exited, because a running `.exe` cannot be overwritten. Python
  reinstalls `app/requirements.txt` when its contents differ from the copy saved
  after the last install (batch cannot compare file times).

### Container: the image

- **OPS-25** The image is multi-stage. Only the build stage has the toolchain;
  nothing it downloaded survives except the program (Go: the one static binary;
  Python: the installed packages, installed with `--only-binary=:all:` so a
  missing wheel fails the build instead of needing a compiler).
- **OPS-26** The runtime image MUST: add no package but `ca-certificates`; run as
  an unprivileged user `app` with fixed uid and gid **10001** (a number in the
  low hundreds could belong to a real host account that would then get the same
  access to bind-mounted files); have `/app/data` as the only path owned by
  that user; contain no `config.yaml`, no `secret.key` and no `ENV`
  (`.dockerignore` keeps them out of the build context, since an image layer is
  forever); declare no `EXPOSE` (the port is `server.port`); leave `pip` out
  (Python).
- **OPS-27** The image's fixed layout is pinned in the program, not set by flags
  or environment, so `docker exec <name> <cli> manage ...` finds the same
  config and database as the server: config `/app/config/config.yaml`,
  secret `/app/config/secret.key`, state `/app/data`, listen address `0.0.0.0`
  (what is reachable from outside is `docker.bind_address`). Go adds the control
  socket `/tmp/control/control.sock`.
- **OPS-28** `HEALTHCHECK --interval=30s --timeout=3s --start-period=5s
  --retries=3` runs the app's own `health` command (CLI-5). It reads
  `server.port` from the mounted config, so it cannot go stale.
- **OPS-29** Build arguments, passed by `docker/lib.sh`: `VERSION` (UTC build
  time), `COMMIT`, `BUILD_DATE`, `SKILL`, `SKILL_COMMIT`. The image is tagged
  `<docker.image>:latest`, and `<docker.image>:<tag>` when `docker/build.sh`
  is given one.

### Container: how it is run

- **OPS-30** `docker/run.sh` runs the image with exactly these hardening flags,
  from `config.yaml`'s `docker:` section, with no compose file and no `-e`:
  `-d --name <container> --restart <docker.restart> --stop-timeout 20
  -p <docker_publish> --read-only --tmpfs /tmp:rw,noexec,nosuid,size=<docker.tmpfs_size>
  --cap-drop ALL --security-opt no-new-privileges:true --pids-limit <docker.pids_limit>
  --memory <docker.memory> --cpus <docker.cpus>`, and three mounts:
  `<docker.data_dir>:/app/data` (read-write), `config/config.yaml` at
  `/app/config/config.yaml` (read-write, so the Settings screen can save it in
  place), `config/secret.key` at `/app/config/secret.key` (**read-only**). The
  stop timeout exceeds the 15-second shutdown (OPS-9). Defaults: bind
  `127.0.0.1`, restart `unless-stopped`, memory `256m`, cpus `"1"`, pids `128`,
  tmpfs `16m`.
- **OPS-31** The server MUST NOT terminate TLS. The container publishes plain
  HTTP and a reverse proxy holds the certificate; `server.secure_cookies`,
  `server.trust_proxy` and `server.trusted_proxies` are set to match (see
  `09-config.md`). `docker/run.sh` warns when `secure_cookies` is true and
  `docker_url` is `http://`, and notes `trust_proxy` false.
- **OPS-32** First run: with no `config/config.yaml`, `docker/run.sh` builds the
  image, writes `config.yaml` and `secret.key` (mode 0600, by `config init
  --dir` in a throwaway container as the invoking user), prints what to review
  (`secure_cookies`, `trusted_proxies`, `bind_address`, `host_port`), and exits 0
  **without starting**. A config without a key gets one only while there is no
  `app.db`; with one, the script exits 1.
- **OPS-33** Before starting, `docker/run.sh` MUST settle, and fail with the fix
  instead of crash-looping: that Docker can see the project's config and key and
  the data directory (a VM that does not share the path mounts an empty
  directory); that uid 10001 can read `secret.key`, read and write
  `config.yaml` (the script grants group 10001 mode 0640 / 0660 where it can),
  and write the data directory (it creates `.<slug>-data` there and chowns it);
  and that the host port is free, waiting up to 15 seconds when it has just
  removed its own container (Docker in a VM closes the port a moment later).
  A `config.yaml` the container cannot write
  is allowed: the Settings screen is then read-only, and the script says so.
- **OPS-34** `docker.data_dir` MUST NOT be `/`, the user's home or its parent,
  and MUST be new, empty, or already this app's (it holds `control.db` or the
  marker file `.<slug>-data`), because the script hands it to the container's user.
- **OPS-35** `config.yaml` is writable from inside the container, so a changed
  `docker:` section MUST NOT be acted on until someone at the host agrees. The
  last start's `config shell docker` output is kept in `.run/docker.last`
  (written on the host, never mounted). When the new output differs, the script
  prints each changed line (`was` / `now`) and asks `Apply these docker:
  changes? [y/N]`; `--accept-docker-changes` says yes; with no terminal and no
  flag it exits 1. A first start has nothing to compare.
- **OPS-36** After `docker run`, the script waits up to 30 seconds (checking
  every 0.5 s) for the app's `health` command to succeed inside the container.
  If the container stops or never answers, it prints the container's state, exit
  code and last 40 log lines and exits 1. On success it records
  `.run/docker.last` and prints `Ready: <docker_url>` with its source, the three
  things that make up the deployment (config, key, data), and, for a fresh
  database, the owner's first login link taken from the container log.
- **OPS-37** The other `docker/` scripts, all working on the deployment the last
  `docker/run.sh` recorded in `.run/docker.last`:

  | Script | Does |
  |---|---|
  | `build.sh [tag]` | builds the image and tags it; starts nothing |
  | `run.sh [--accept-docker-changes]` | build, then replace the container (OPS-30..36) |
  | `restart.sh` | `docker restart`, wait healthy, print `Ready:`; no rebuild; picks up a `config.yaml` an editor replaced by rename |
  | `logs.sh [docker logs flags]` | `docker logs -f`, default `--tail 200` |
  | `login.sh [USER_ID \| --new NAME [--admin\|--viewer] \| --list] [--uses N] [--expires D]` | the same choices as `scripts/login.sh` (OPS-13), always from the container through `docker exec`; needs nothing on the host but Docker, and reads the app's command in the container from `docker/lib.sh` (`APP_IN_CONTAINER`), so the script is the same in every template |
  | `update.sh [--accept-docker-changes]` | only on `master` or `main`: `git pull --ff-only origin <branch>`, then `docker/run.sh`; a failed pull stops before any rebuild |
  | `restore.sh <backup> [old-key]` | OPS-38 |
  | `rotate-key.sh --yes` | OPS-39 |

- **OPS-38** `docker/restore.sh` builds the image, stops the container if it is
  running, restores in a throwaway container (`--network none --read-only
  --cap-drop ALL --security-opt no-new-privileges:true --tmpfs /tmp size=1m`,
  the same three mounts, config and key read-only) running
  `manage restore --from <file> --yes [--key-file <file>]`, then starts the
  original container again. The backup, and the old key if given, go in over
  stdin, so file ownership and mode on the host do not matter and the key stays
  on the throwaway container's tmpfs. Everything that can fail happens before
  the data is touched (see `08-background.md` for backup and restore); on
  failure it exits 1 and still restarts a container it stopped.
- **OPS-39** `docker/rotate-key.sh --yes` splits a key rotation around the
  marker `<data_dir>/.rotate/pending`, because the key is mounted read-only and
  `config/` belongs to the host: (1) with neither a `config/secret.key.next`
  nor a pending marker, write a new key to `secret.key.next`, so that a failure
  here leaves the app running; (2) stop the container; (3) a throwaway container (as OPS-38, key over stdin to
  `/tmp`) runs `manage rotate-key --yes --new-key-file`; (4) the host keeps the
  old key as `secret.key.retired-<UTC YYYYmmdd-HHMMSS>` (mode 0600), renames the
  new one into place keeping owner, group and mode, removes `.next` and the
  marker directory; (5) if the container was running, `docker/run.sh`. Running
  it again after any interruption finishes the same rotation, and until then the
  server refuses to start rather than run on a key that does not match. A
  failure with no pending marker removes `.next` and restarts the container.

### Demo mode

- **OPS-40** Run inside the skill's own template, where `{{PLACEHOLDERS}}` are
  unfilled and nothing can run, `scripts/run.sh`, `scripts/login.sh` and their
  `.bat` twins MUST hand over to a stamped demo project. A block fenced by
  `>>> template demo` and `<<< template demo` lines fires when
  `../../scripts/demo.py` and `../../scripts/scaffold.py` exist; it runs
  `demo.py`, which prints the demo project's directory, and `exec`s that
  project's own script with the same arguments.
- **OPS-41** `demo.py` scaffolds the template (all features, `--prune none`)
  into a scratch directory under the name `Go Webserver Demo` /
  `Python Webserver Demo`, then makes a persistent cache directory
  (`$XDG_CACHE_HOME` or `~/.cache`, else `%LOCALAPPDATA%`, plus the slug) match it file by
  file, so template edits show on the next run. It MUST keep what a running demo
  owns: `config/config.yaml`, `config/secret.key`, `.run`, `data`, and the
  runtime build (Go: `dist` and the binary; Python: `.venv`). Directories are
  updated in place, never deleted and recreated, because a running server holds
  the directory. On the first run it sets `secure_cookies` to false (the demo is
  only opened at plain `http://localhost`), and on every run it pins `server.port`
  and `docker.host_port` to a fixed port (Go 18471, Python 18492, outside the
  random range so both demos run at once).
- **OPS-42** The demo block MUST be removed from every scaffolded project
  (`scaffold.py` cuts it from `run.sh`, `run.bat`, `login.sh`, `login.bat`).

### The CLI: entry point

- **CLI-1** There is one entry point, and it is the server: no arguments runs
  the web server; `manage`, `config`, `health`, `version` and `help` are the
  tools around it. The server and every tool read the same `config.yaml` the
  same way. Each tool imports only what it needs (Python), so the container's
  30-second `health` probe does not load the web stack.
- **CLI-2** A failing command prints `error: <message>` on stderr and exits 1;
  `health` prints `unhealthy: <reason>`; a server that cannot start prints
  `[fatal] <reason>` and exits 1.
- **CLI-3** `version` prints one line: name, version, `commit`, `built` date,
  platform and runtime. `dev`, `unknown` mean nothing was stamped.
- **CLI-4** `help` (also `-h`, `--help`) prints the entry usage, the `manage`
  usage and the `config` usage.
- **CLI-5** `health` asks `http://127.0.0.1:<server.port>/api/health` with a
  2-second timeout, ignoring proxy settings in the environment, and succeeds only
  on 200. `/api/health` touches nothing, so a slow query cannot get a healthy
  container killed.
- **CLI-6** The shared spelling of a flag is `--name value`. Go's flag parser
  also accepts `-name`, and its scripts use that; a port MUST accept `--name`.
  Both ways refuse a flag they do not know.

### The CLI: `config`

- **CLI-7** `config` creates, checks, changes and reads `config.yaml` so that
  nothing else parses YAML (OPS-1):

  | Subcommand | Does |
  |---|---|
  | `init [--file F \| --dir D]` | write `config.yaml` (default `./config/config.yaml`) and a `secret.key` beside it unless one is there; both mode 0600; `--file -` prints the config |
  | `example [--file F]` | write the committed `config.example.yaml` (every default, no secret); `-` prints |
  | `secret [--file F]` | write a new key file at `F` (default the `secret.key` in use), never replacing one; `-` prints a fresh key |
  | `migrate [--file F \| --dir D]` | move an old `server.secret_key` out of `config.yaml` into `secret.key`; silent when there is nothing to do |
  | `check [--file F]` | validate the config in use and its key, say which files they are, warn on permissions and (container) on a `config.yaml` replaced by rename |
  | `set [--file F] section.key value` | change one value in place keeping every comment, validated first; says whether it applies live, with the scripts, or on restart |
  | `shell [--file F] [--format sh\|bat] <section>` | OPS-1 |

  Without `--file`, the file is `./config/config.yaml`, else
  `~/.config/<slug>/config.yaml`.

### The CLI: `manage`

- **CLI-8** `manage` runs the operations that cannot happen through the web UI
  because they are needed before anyone can sign in or when nobody can. Every
  command goes through the same model functions the web routes use, so a rule
  holds whichever door a change comes through (disabling kills sessions and
  live links; a key never outranks its account). The operator acts as no
  account: AUTH-30 says what that allows. `manage` writes no activity-log entry
  and sends no webhook.
- **CLI-9** Commands (a command exists only when its feature is part of the
  project; every template has exactly this set):

  | Command | Flags | Notes |
  |---|---|---|
  | `bootstrap-admin` | `--name` (1-80), `--force` | creates the first admin and prints its link; without `--force` does nothing when an admin exists |
  | `create-login` | `--name`, `--role admin\|user\|viewer` (default `user`), `--uses`, `--expires` | new account and its link |
  | `reissue-login` | `--user-id`, `--uses`, `--expires` | fresh link; once and 30 minutes unless flags say otherwise (AUTH-15) |
  | `list-instances` | | id, name and status of every instance, whichever one is named |
  | `list-users` | | id, name, role, status (`active`/`disabled`, `, owner`) |
  | `set-disabled` | `--user-id`, `[--enable]` (CLI-10) | disable, or re-enable |
  | `revoke-access` | `--user-id` | AUTH-21; prints the counts and the reissue hint |
  | `reset-2fa` | `--user-id` | feature `two_factor`; any account, the owner's too |
  | `delete-user` | `--user-id`, `--yes` | needs `--yes`; AUTH-30 |
  | `transfer-owner` | `--user-id` | AUTH-29 |
  | `list-keys` | `[--user-id]` | feature `api_keys`; id, name, role, owner, status, last used, expires |
  | `create-key` | `--user-id`, `--name` (1-80), `--role` (default `user`), `--days` | `--days` omitted: the server default; `0`: never expires |
  | `portal-connect` | `[--name ProjectPortal]`, `[--days 365]` (1-365) | PORTAL-12; in the owner's own account unless `--instance` names an instance (INST-33) |
  | `revoke-key` | `--key-id` | kills the key, keeps the record |
  | `delete-key` | `--key-id` | kills it and removes the record at once, no undo |
  | `create-invite` | `--user-id`, `--label`, `--uses 10` (1-1000), `--days 30` (1-365) | feature `invite_links`; notes when `auth.invite_links` is off |
  | `backup` | `[--out path]`, `[--include-key]` | safe while the server runs (`08-background.md`) |
  | `restore` | `--from`, `--yes`, `[--key-file]` | server MUST be stopped |
  | `restore-instance` | `--from`, `--yes`, `[--instance]`, `[--key-file]` | one instance's export (INST-38); the others keep serving |
  | `rotate-key` | `--yes`, `[--new-key-file]` | server MUST be stopped |
  | `paths` | | where config, secret, project dir, url, app dir, database, storage, logs, backups, static and language are, whether secret.key sits inside the app dir, and the backup advice |
  | `logs` | `[--day YYYY-MM-DD]`, `[--q query]`, `[--limit 50]` (1-1000) | feature `logs`; no `--day` lists the days; with it, entries newest first as JSON lines |

- **CLI-10** `set-disabled --user-id N` disables; with `--enable` it re-enables.
  Go also still accepts the deprecated `-disabled=true|false` (`--enable` wins).
- **CLI-11** `paths` and `logs` read configuration and files only: they never
  open the database and work when everything else fails. `restore` and
  `rotate-key` MUST NOT depend on opening the database (a damaged one must be
  restorable) and MUST refuse while a server runs (restore: "the server is
  running -- stop it first"; rotate-key: the server holds the old key in memory
  and would go on writing with it).
- **CLI-12** Before any command except `paths` and `logs`, a database with no
  owner gets one (AUTH-25), and a rotation left half-done is finished or the
  command refuses (rotation marker in `07-crypto.md`).
- **CLI-13** A command prints on stderr which route it took, so piping stays
  clean: `[manage] running server via <socket>` (Go, CLI-17), `[manage]
  database at <path>` (Python).
- **CLI-14** A credential the CLI reveals (login link, invite link, API key) is
  printed once, in a block framed by 72 hyphens headed `LOGIN LINK -- <label>`,
  `INVITE LINK -- <label>` or `API KEY -- <label>`, with the address's source
  and the line that it is not stored and cannot be shown again. An API key block
  adds the `curl -H "Authorization: Bearer <key>" <url>/api/me` example and the
  `manage revoke-key` hint. The first-run admin link uses the same block
  (AUTH-20).

### The Go control socket

- **CLI-15** Go and Rust. bolt and redb hand their file to exactly one process, so the server
  owns the database and every other process asks the server over a unix socket.
  The server MUST open the socket only after the database is open, so a socket
  that answers proves a live process holds the lock. A socket file left by a
  crashed process is removed first (safe: this process holds the lock).
- **CLI-16** Location and permissions: `<app_dir>/control.sock` on a host (the
  app dir is mode 0700), `/tmp/control/control.sock` in the container (OPS-27).
  The socket is mode 0600. A socket directory other than the app dir MUST be a
  real directory (not a symlink) owned by the server's user with no group or
  other permission, created 0700; otherwise the server refuses to start. The
  path MUST be at most 103 characters (the kernel's `sun_path` limit); a longer
  one stops the server naming the limit and the fix (shorter `server.app_dir`,
  or `server.control_socket: false`). It MUST NOT be bound to a TCP address. On
  Windows `chmod` is a no-op and the directory ACL protects it.
- **CLI-17** There is no token, password or handshake. Anything that can open
  the socket can already read `secret.key` and the database, so a credential
  would guard nothing and add a secret to store and rotate. The filesystem
  permission is the authentication; for that reason the socket MUST NOT be
  moved somewhere more reachable than the database file.
- **CLI-18** In the container the socket is on the container's tmpfs, not in
  `/app/data`: a folder shared from the host may be unable to hold a socket.
  `docker exec` shares that tmpfs; a separate `docker run` gets its own, sees no
  server, and falls back to the database, which a running server's lock refuses
  after 5 seconds with advice to use `docker exec` or stop the server.
- **CLI-19** `manage` takes whichever route exists: if a dial to the socket
  succeeds (a real `GET /v1/health`, so a stale file counts as absent) the
  command is sent to the server; if not, the database is opened directly. Each
  command is written once against one interface with a socket implementation and
  a direct one, so the two cannot disagree. A locked database with the socket on
  says the server was started with `server.control_socket: false` or, in a
  container, that the socket is in another container; with the socket off it
  says the server must be stopped.
- **CLI-20** The socket speaks JSON over HTTP. Operations (method path):
  `GET /v1/health`, `GET /v1/instances`, `GET /v1/users`, `POST /v1/users`,
  `POST /v1/users/{id}/login-token`, `/disabled`, `/revoke-access`,
  `/reset-two-factor`, `/delete`, `POST /v1/owner`, `GET /v1/api-keys`,
  `POST /v1/api-keys`, `/v1/portal-connect`, `/v1/api-keys/{id}/revoke`,
  `/v1/api-keys/{id}/delete`, `POST /v1/invite-links`, `POST /v1/backup`,
  `POST /v1/instances/restore`. The `X-Instance` header names the database: an
  instance id, or `c` for control.
  Request bodies are limited to 64 KiB and unknown fields are refused; errors
  are `{"error": "<message>"}`; the header read has a 5-second timeout. Calls
  carry a 10-second timeout, a backup or a restore 30 minutes.
- **CLI-21** `server.control_socket` (default true, applies on restart) turns it
  off; `manage` then needs the server stopped, and `scripts/run.sh` and
  `scripts/login.sh` say so. On shutdown the socket is closed first, so no
  command begins against a database about to close, and its file is removed.
- **CLI-22** Python has no control socket and MUST NOT need one: SQLite in WAL
  mode lets any number of local processes open the file, readers never block,
  and a writer waits up to the 5-second busy timeout. `manage` opens the
  database directly whether or not the server runs, through the same model
  functions, so the rules and the sealing still apply. A server holds an
  operating-system lock on `<app_dir>/server.lock` for as long as it runs (the
  kernel drops it however the process ends); that lock, not the file's
  existence, is how `restore`, `rotate-key` and migrations know a server is up.

### The portal contract

- **PORTAL-1** ProjectPortal manages each app from outside through a **service
  account** of its own, never the owner's key (see `04-api-keys-mcp.md` for keys,
  ceilings and key-born credentials). That keeps the owner's account out of
  automation, the logs say "ProjectPortal did this", and revoking the account's
  keys cuts the portal off and takes everything it made with it. This section is
  the binding wire format, and ProjectPortal's `CROSS_PROJECT.md` relies on it:
  field names and codes are exact, and a change is made in both templates and
  here at once and raises the version.
- **PORTAL-2** `GET /api/me` answers `"contract": 4`. A client MUST treat a
  missing or lower number as an older app and use only what that version had.
  A v3 portal ignores the fields v4 added, and its key keeps working after the
  app moves to instances, while legacy credentials are on (`14-instances.md`).
- **PORTAL-3** `/api/me` lists `capabilities`, a JSON array of strings. Each is
  present only while that part is on; a client MUST turn a part on only when it
  is listed and MUST NOT depend on the order:

  | Capability | Listed when | Part |
  |---|---|---|
  | `viewer_role` | always | the `viewer` role |
  | `account_expiry` | always | accounts that expire (AUTH-23) |
  | `key_minting` | `auth.api_keys` on | a key the owner allows makes keys for other accounts |
  | `invite_links` | invite links on | invite links |
  | `key_sign_in` | `auth.api_keys` on | `POST /api/keys/{key_id}/sign-in` and the key's `may_sign_in` |
  | `service_accounts` | `auth.api_keys` and `auth.portal` on | the portal's own account, Connect, `kind` on accounts |
  | `key_grants` | `auth.api_keys` on | `/api/me` says what the calling key may do |
  | `error_codes` | always | every 4xx carries a `code` |
  | `key_rotation` | `auth.api_keys` on | `POST /api/keys/self/rotate` |
  | `admin_sessions` | feature `sessions` is in the project | `GET /api/admin/users/{user_id}/sessions` |
  | `owner_sign_in` | `auth.api_keys` and `auth.portal` on | PORTAL-10 |
  | `user_theme` | feature `appearance` is in the project | `POST /api/admin/users/{user_id}/theme` |
  | `user_data_copy` | always | `POST /api/admin/users/{user_id}/copy-from` (AUTH-55 to AUTH-61) |
  | `view_links` | always | `/api/admin/users/{user_id}/view-links` (AUTH-62 to AUTH-68) |
  | `user_data_mirror` | always | `/api/admin/mirrors` (AUTH-69 to AUTH-76) |
  | `account_transfer` | always | `POST /api/admin/users/{user_id}/export` and `/import` (AUTH-79 to AUTH-88) |
  | `account_move` | always | `POST /api/owner/instances/{iid}/users/{user_id}/move`: one account to another instance of the same container, in process (INST-42 to INST-46) |
  | `instances` | always | isolated instances: `scope` and `instance` on `/api/me`, and control keys (`14-instances.md`) |
  | `instance_admin_sign_in` | `auth.api_keys` and `auth.portal` on | the service account a control key made in an instance may reissue its instance admins' login links (KEY-38, `14-instances.md`) |

- **PORTAL-4** What `/api/me` says about the caller, beyond AUTH and 04:
  `owner` (bool, the same as `is_owner`); `kind` (`person` or `service`);
  `skill` and `skill_commit` (the template and commit the app was scaffolded or
  last upgraded from, from `.skill-origin.yaml`; left out when unknown). For an
  API key only, `key` is `{id, name, role, may_mint_keys, may_sign_in,
  expires_at}`, with `expires_at` left out when the key never expires. With
  instances, `scope`, `instance`, `kind: "owner"` and the `instance_admin` role
  are as in `14-instances.md`.
- **PORTAL-5** Every 4xx answers `{"error": "<sentence>", "code": "<code>"}`,
  plus `field` on a 400 about one field. A client shows `error` and branches on
  `code`. The code list is closed (`05-http.md` holds the table; a new code is a
  contract change). `error` keeps its old text where clients matched it:
  `view_only`, `key_minting_off`, and `forbidden` for a non-admin.
- **PORTAL-6** The routes the portal calls ("admin key" means an admin-role key
  or an admin session; the ladder is AUTH-26/27):

  | Call | Who | Answer |
  |---|---|---|
  | `GET /api/health` | none | up/down |
  | `GET /api/me` | any | PORTAL-2..4 |
  | `GET`, `POST /api/admin/users` | admin | rows carry `kind`; create refuses `kind: "service"` |
  | `POST /api/admin/users/{user_id}/` `reissue-login`, `role`, `expiry`, `disabled`, `revoke-access`, `delete` | admin, with the ladder | as in AUTH |
  | `GET /api/admin/users/{user_id}/sessions` | admin, with the ladder | `{"sessions": [...]}`, PORTAL-9 |
  | `POST /api/admin/users/{user_id}/theme` | admin, with the ladder | PORTAL-11 |
  | `GET`, `POST /api/admin/users/{user_id}/keys` | admin key with `may_mint_keys`, with the ladder | key rows / the new key and its `credential` |
  | `POST /api/admin/keys/{key_id}/revoke` | admin key with `may_mint_keys` | `{"ok": true}` |
  | `POST /api/keys/self/rotate` | any key, viewers too | `{"credential": "..."}` |
  | `POST /api/keys/{key_id}/rotate` | the owner's session, or the owner's own key | `{"credential": "..."}` |
  | `GET /api/owner/portal` | the owner's session | `{"accounts": [{id, display_name, signs_in_owner, keys}]}`, service accounts oldest first, live keys newest first |
  | `POST /api/owner/portal/connect` | the owner's session | PORTAL-8 |
  | `POST /api/owner/portal/disconnect` | the owner's session | PORTAL-8 |
  | `POST /api/owner/portal/owner-sign-in` | the owner's session | PORTAL-10 |
  | `POST /api/portal/owner-login-link` | a service account's admin key only | PORTAL-10 |
  | `GET`, `POST /api/owner/instances`; `POST /api/owner/instances/{iid}/rename`, `/admins` | a control key, or the owner's control session | `14-instances.md` (control keys, `portal_key`) |
  | `POST /api/admin/users/{user_id}/copy-from`, `/view-links`, `/api/admin/mirrors` | admin, with the ladder | AUTH-55 to AUTH-76 |
  | `POST /api/admin/users/{user_id}/export`, `/import` | admin, with the ladder | AUTH-79 to AUTH-88; the portal relays the bundle, only when the two instances are in different containers, then deletes the source with `{"moved": true}` (AUTH-89) |
  | `POST /api/owner/instances/{iid}/users/{user_id}/move` | a control key | INST-42 to INST-46; the portal's move when both instances are in one container |

- **PORTAL-7** The ladder applies: account routes are `role=ADMIN` and check
  who may act on whom (nobody on the owner; only the owner on another admin; a
  service account counts as an admin). They MUST NOT be narrowed to the owner,
  or the portal, which is never the owner, is locked out.
- **PORTAL-8** Connect, shell or browser: only the owner may. It finds the
  service account named `name` (default `ProjectPortal`, 1-80 characters),
  making it when there is none (an admin, never the owner, `kind: "service"`),
  and gives it one more **admin key** lasting `days` (1-365) that has
  `may_mint_keys` and never `may_sign_in`. The reply is `201` with the key row
  and its `credential`, shown once. `owner_sign_in` in the request, when
  present, sets the account's switch (PORTAL-10). The same operation is
  `manage portal-connect` (the shell is the owner's say-so), which fails when
  `auth.api_keys` or `auth.portal` is off. While `auth.portal` is off the
  `/api/owner/portal*` routes and `POST /api/portal/owner-login-link` answer 404 and the
  portal's keys are not believed (KEY-37); the Account screen hides the
  Connect card unless `capabilities` lists `service_accounts`. Disconnect (`{user_id}`) revokes every live key of the
  service account, and so everything those keys made, answering `{"ok": true,
  "revoked": n}`; `404 "no such service account"` for an id that is not one. The
  account stays, with no way in, until Connect gives it a key. Both are audited
  (`portal connected`, `portal disconnected`).
- **PORTAL-9** Devices (`admin_sessions`): an account's live sessions newest
  first for matching one person across apps, each `{id, created_at,
  last_seen_at, ip, user_agent, label}` plus `current` and `expires_at`, paged
  like every list (`05-http.md`). `last_seen_at`, `ip`, `user_agent` and `label`
  are left out when unknown or empty. `ip` goes to the owner and to service
  accounts only; any other admin gets rows without it. A viewer key gets
  `not_admin`.
- **PORTAL-10** Owner sign-in (`owner_sign_in`): the owner switches it on per
  service account (the Connect form, the account's switch, or `POST
  /api/owner/portal/owner-sign-in` with `{user_id, on}`; `404` unless the id is
  a service account). While on, `POST /api/portal/owner-login-link` made with
  that account's admin key answers the login-link reply plus `user_id`, the
  owner's id, for a link that works **once for 15 minutes** and is made with
  the key's lineage, so revoking the key voids the link and signs out what it
  signed in. A person's key, an account that is not a service account, an
  account the owner has not allowed, and a disabled one all get `403` code
  `forbidden`. Two-factor still asks the owner for a code. It is a way in as the
  owner and is never an MCP tool. It is off until the owner switches it on,
  because whoever takes over the portal then gets the same way in. A service account is otherwise never signed
  into.
- **PORTAL-11** Shared theme (`user_theme`): `POST
  /api/admin/users/{user_id}/theme` with `{"theme": Theme}` (the `Theme` schema,
  checked as `POST /api/account/themes` checks a list, `400` otherwise) puts the
  theme on the account: replacing the theme with the same `id` or adding it at
  the end (`400` past 40), starting from the list the account sees now (its own,
  else the admin's defaults, else the built-ins), saved as the account's own
  list, and made its pick. For an account that followed the built-ins the list
  is the one theme with `themes_builtins: -1` and the browser adds the built-ins.
  Answer `{"ok": true, "theme_id": "..."}`.
- **PORTAL-12** A service account is an admin and never the owner
  (`transfer-owner` refuses it). It is never signed into: login links, sign-in,
  its keys' sign-in switch, two-factor setup and role changes all refuse it with
  code `service_account`. A key it mints is capped at the account's role, never
  gets `may_mint_keys` or `may_sign_in`, dies with its parent key down the chain
  and has its expiry pulled forward to the parent's. Rotation (`POST
  /api/keys/self/rotate`) ends the old secret at once and keeps id, name, role,
  grants, lineage and `expires_at`; it never extends the expiry.
- **PORTAL-13** Who did it: every admin action's log entry carries
  `actor_user_id` and `actor_name`, and `actor_key_id` and `actor_key_name` when
  it came through a key; webhook payloads carry the same four fields as
  `"actor"`.

## Wire formats

- Shell assignments: OPS-1, OPS-2.
- Login link, invite link, API key blocks: CLI-14. Login link reply from a route:
  schema `LoginLinkReply` in `api.json` (`login_path`, `expires_at`,
  `expires_in_seconds`, `max_uses`, `unlimited`); the owner-login-link reply adds
  `user_id`.
- Control socket bodies (Go): `UserResponse` `{id, display_name, role, disabled,
  owner, credential?, login_link?}`; `APIKeyResponse` `{id, user_id, display_name,
  name, role, live, revoked, expired, created_at, expires_at?, last_used_at?,
  revoked_at?, credential?}`; `BackupRequest` `{out, include_key}`;
  `CreateUserRequest` `{display_name, role, max_uses?, expires_in_minutes?}`;
  `CreateAPIKeyRequest` `{user_id, name, role, expires_in_days}` (absent: server
  default; 0: never); `SetDisabledRequest` `{disabled}`; `TransferOwnerRequest`
  `{user_id}`. A credential appears only in the reply of the call that made it.
- Portal contract routes: every route tagged `Owner` (portal ones) and
  `Account` in `api.json`; `PortalAccount`, `Me`, `MeKey` schemas.

## State and flows

State on the host for a checkout: `.run/server.pid`, `.run/server.log` (background
only), `.run/docker.last` (docker: settings as last accepted); in the container's
data dir: `.rotate/pending` (rotation marker), the `.<slug>-data` marker,
`config.yaml.bak` (the Settings screen's previous version). `config/secret.key.next`
and `secret.key.retired-<time>` appear during and after a rotation.

```
scripts/run.sh
  prepare (build | venv) --fail--> exit 1, nothing stopped
        |
  config migrate -> read config -> no config? write it, exit 0
        |
  key missing + db present? exit 1
        |
  stop ours (TERM, 20 s, KILL) -> port free? else exit 1
        |
  banner -> (beside) poll health -> "Ready: <url>"
        |
  write .run/server.pid -> exec server

scripts/login.sh (nothing running)
  --no-start ----------> link into db, print, exit
  (default) ------------> link into db, print, exec run.sh
  --background ---------> nohup run.sh > .run/server.log, wait, then link

docker/run.sh
  build image -> config shell docker (through the image) -> confirm docker: changes
     -> checks (visibility, uid 10001 access, data_dir guard, port)
     -> docker rm -f old -> docker run (OPS-30) -> wait healthy -> Ready
```

## Implementation notes

| | Go | Python |
|---|---|---|
| Entry | `main.go`: `manage`, `config`, `health`, `version`/`-version`/`--version`, `-h`/`--help`/`help`, no argument starts the server; an unknown word prints usage and exits 1 | `app/__main__.py`: same words (`--version`, `-version`, `help`, `-h`, `--help`); an unknown word prints usage and exits 1 |
| Run the CLI | `<binary> manage ...`; in the image `/app/server` | `python -m app manage ...` (`.venv/bin/python` from a checkout) |
| Flag spelling (`--name` works in both, so a command written for both templates uses it) | `flag` package: `-name` and `--name`; scripts use `-name` | `argparse`: `--name` only; a unique-prefix abbreviation is accepted |
| Prepare step (OPS-7.1) | `go build -buildvcs=false -trimpath -ldflags "-X main.version ..."` into `./<slug>` (`scripts/lib.sh` `build_binary`; `.bat` builds into `.run\`) | `ensure_venv` (`scripts/lib.sh`): create `.venv` if missing or interrupted (`--clear`), `pip install -r app/requirements.txt` when it is newer than `.venv/.requirements.stamp` |
| Our-server test | command line equals this checkout's binary | command line ends `-m app` and cwd is this checkout (`is_ours`; macOS framework builds re-exec the interpreter, so the venv path is not in `ps`) |
| Ready poll | 80 x 0.25 s | 40 x 0.5 s |
| Banner extras | `control` line: socket path, or `off ... manage needs the server stopped` | `code` line: Python changes need `scripts/run.sh` again, `static/` edits only a reload |
| `scripts/login.sh` flag passing | passed through as `--uses`/`--expires`, `--user-id`, `--name`, `--role` (Go's flag package takes `--` too) | the same |
| `login.sh --background` link source | socket on: `manage reissue-login` after start; socket off: link goes into the database **before** the server starts (database present) or is taken from the log's `LOGIN LINK` block (fresh database) | `manage reissue-login` after start in every case |
| `login.sh` docker mode | `docker exec <c> /app/server manage ...` | `docker exec <c> python -m app manage ...` |
| `scripts/build.sh`, `build` section, `config shell build` | yes (OPS-21..23) | none: runs from the checkout or the container |
| Image base | `golang:1.26-alpine` builder, `alpine:3.24` runtime; `CGO_ENABLED=0 go build -tags container -trimpath -ldflags "-s -w -X ..."` to `/app/server`; `ENTRYPOINT ["/app/server"]`; the container layout is a build tag (`server/config/layout_container.go`, `layout_host.go`) | `python:3.14-alpine` both stages; `pip install --only-binary=:all: --prefix=/install`; copies `app/`, `static/`, `config/language.yaml`, `defaults.yaml`, `example_header.yaml`, `config/api.json`; writes `app/core/layout_pinned.py` (from `layout_container.py`) and `app/build_info.py`; `compileall` (the filesystem is read-only, so no `.pyc` can be written later); removes `pip`; `ENTRYPOINT ["python", "-u", "-m", "app"]` (`-u`: the first-run link reaches `docker logs` at once) |
| Frontend in the image | embedded in the binary (`go:embed`); no `static/` directory | `static/` copied in; `server.static_dir` defaults to it |
| Container-only config pins | `server/config/layout_container.go` (config, app dir, control socket, host) | `app/core/layout_container.py` (config, app dir, host) |
| Default host port | 8080 in `defaults.yaml` | 8000; `scaffold.py` replaces both `server.port` and `docker.host_port` with one random free port in 20000-39999 |
| `config shell` sections | `server`, `docker`, `build` | `server`, `docker` |
| `config` flags | `-file -dir -format` | `--file --dir --format` |
| `manage` route | control socket if a server answers, else the database (CLI-19); `[manage] running server via <socket>` / `direct database` | database directly; `[manage] database at <path>` |
| Server-running test (restore, rotate-key) | bolt's own file lock | `<app_dir>/server.lock` held by the server (`app/core/server_lock.py`) |
| Control socket | `server/control/control.go` (server), `client.go` (client); path const `ControlSocketName` in `server/config/config.go` | none |
| `manage` code | `server/manage/manage.go`: one `backend` interface, `controlBackend` and `directBackend` | `app/manage.py`: `build_parser()` and one `command_*` per command |
| Credential printers | `server/bootstrap/bootstrap.go` (`PrintLoginLink`, `PrintInviteLink`, `PrintAPIKey`) | `app/core/bootstrap.py` (`print_login_link`, `print_invite_link`, `print_api_key`) |
| Health command | `server/healthcheck/healthcheck.go` | `app/core/healthcheck.py` (explicit empty `ProxyHandler`) |
| Shutdown | signal handler closes the control socket, then streams and live reload, then drains (10 s), then stops jobs (5 s): `main.go` `drainWait`, `jobStopWait` | `app/core/graceful.py` runs `on_stop`, then uvicorn drains (`timeout_graceful_shutdown=10`), then the lifespan stops jobs (5 s) |
| Windows stop | kills the process whose `ExecutablePath` is `<slug>.exe` | kills the tree (`taskkill /T`) of `.venv\Scripts\python.exe` whose command line ends `-m app` |
| Portal contract constant | `portalContract` in `server/routes/account.go` | `PORTAL_CONTRACT` in `app/routes/account.py` |
| Capabilities | `handlers.capabilities()` (`server/routes/account.go`), order ends `admin_sessions`, `owner_sign_in`, `user_theme` | `capabilities()` (`app/routes/account.py`), same order |
| Portal rules and routes | `server/models/portal.go`, `server/routes/portal.go` | `app/models/portal.py`, `app/routes/portal.py` |
| Portal tests | `server/routes/portal_conformance_test.go`, `portal_test.go`, `error_codes_test.go` | `app/tests/test_portal_conformance.py`, `test_portal_contract.py`, `test_portal_account.py`, `test_error_codes.py` |
| Script tests | `server/config/scripts_test.go` | `app/tests/test_scripts.py` |

## Why

- One config for server, container and build, read through the app by every
  script: `references/docker-and-deployment.md` "Two scripts, one config file".
- No docker-compose; each hardening flag visible where it takes effect:
  "Why there is no docker-compose" and "docker/run.sh choices".
- Why uid 10001, the data directory ownership and the marker file:
  "The data directory and container ownership".
- Why a changed `docker:` section waits for a yes, the `.run/docker.last` copy:
  "docker/run.sh choices".
- Running from a checkout, and what `login.sh` chooses between: "Running from a
  checkout (scripts/run.sh, scripts/login.sh)".
- The portable binary and what is compiled in: "Portable binaries
  (scripts/build.sh)"; where assets come from, the single binary as the CLI,
  and the control socket are below.
- Proxy and tunnel settings that `docker.bind_address` and `server.trusted_proxies`
  depend on: `../guides/deploy-cloudflare.md`.
- The portal contract's origin and the owner-sign-in trade-off: PORTAL-1 and
  PORTAL-10 above (each skill's SKILL.md "Portal contract" is a pointer here);
  the account ladder: AUTH-25 to AUTH-30 in `03-auth.md` and SKILL.md "Don't
  narrow account routes to the owner".

- **Where assets come from: disk or embedded (OPS-21, UI-46).** The server decides
  at startup whether the frontend is read from disk or from the copy compiled
  into the binary, and logs which it chose, for example
  `[assets] static=disk /srv/app/static language=embedded`. That one line answers
  "why isn't my edit showing up" faster than any amount of debugging, which is why
  it is printed on every start. The rule is *disk wins* rather than a flag or a
  build tag, because the two situations it distinguishes are never ambiguous in
  practice. A source checkout has `static/` next to the code, and someone is
  editing it: reading from disk is what makes the always-revalidate serving
  policy useful (edit, refresh, done, and live reload shows the save without the
  refresh). A binary copied somewhere on its own has no `static/`, so it uses what
  is inside it. The static tree and the language file are decided independently,
  so dropping a `language.yaml` next to a shipped binary rewords the UI without
  rebuilding anything, while the frontend stays embedded: that is the supported
  way to translate or soften a deployment's copy without a toolchain. Where the
  static tree is read from disk it MUST NOT follow a symlink out of that tree:
  a link in `static/` to `config/secret.key` would otherwise serve the secret key
  to any visitor. A symlink that stays inside is fine. Static content should still
  be writable only by whoever deploys the app: the confinement is a backstop, not
  a licence to let untrusted users write there.
- **The single binary is also the CLI (CLI-1, CLI-8).** `manage`, `config`,
  `health` and `version` are dispatched before the server starts, and the
  container image runs the same program (`docker exec <name> ... manage ...`):
  one implementation, one entry point, no drift. A portable binary that could not
  mint a login link would strand anyone who lost their session on a machine with
  no toolchain and no container runtime; `manage reissue-login` is what makes
  "one file that just runs" self-sufficient. With one entry point the server and
  every tool read the same `config.yaml` the same way, and there is no second
  place (a command line, an env file) where a setting could quietly differ.
- **One door for every rule (CLI-8).** One process holds the secret key and
  applies the model layer's rules. Disabling an account revokes its sessions and
  pending login links the same way whether the change came from the admin UI, the
  CLI, or a cron job, because all three run the same code. A second process
  opening the database directly with its own rules would mean a second copy of
  the key in memory, a second implementation to keep in step, and no single place
  to audit. A cron job, importer or sidecar on the same host should therefore go
  through the models and never raw queries against the records, which would bypass
  both the rules and the sealing. Accounts and API keys both go through it, which
  is what lets a deploy script mint a key for a CI system before anyone has signed
  in.
- **The `--instance` flag of the account commands (CLI-9).** `--instance <iid>`,
  or `--instance c` for the owner's own account, can be left out while there is
  exactly one active instance. It may stand before the command or
  among its flags.
- **Why the control socket exists, and why it has no token (CLI-15 to CLI-17).**
  A stack whose database admits one process makes the server own the database
  and every other process ask it to act, over a unix socket. `manage` takes
  whichever route is available, the socket when a server is running and the
  database file when none is, so the same command works on a live deployment and
  on a fresh install with nothing started, and prints which route it used on
  stderr. There is deliberately no password, token or handshake: outside the
  container the socket lives in the app directory (mode 0700), next to the
  database, and only the user that owns `secret.key` can reach it. Any process
  that can open the socket can already read the key and the database directly, so
  a credential would guard nothing while adding one more secret to store and
  rotate. The filesystem permission is the authentication. That is also why the
  socket must never be moved somewhere world-readable and is never bound to a
  TCP address: the argument depends on the socket being as hard to reach as the
  database file, and a network listener would need a real credential, a second
  copy of the auth checks and an audit story, which is the cost the socket exists
  to avoid.
- **Why the container's socket is on tmpfs (CLI-18).** The container's data
  directory is normally shared from the host, and such a mount may be unable to
  hold a socket (colima's refuses the bind with "operation not permitted"). The
  image pins the socket to `/tmp/control` on the container's tmpfs, which
  `docker exec` shares, so `manage` finds the socket with nothing extra to type.
  `/tmp` is open to every user, so the socket never sits in it directly: the
  server makes `/tmp/control` mode 0700 and refuses to start unless it is a real
  directory, owned by this user, that nobody else can enter. That leaves the
  container's own user and root, who can read the key and the database already,
  so the no-token argument holds. It is also tighter than a socket in a shared
  folder, because a tmpfs is private to its container and nothing outside can
  reach it short of `docker exec`. The cost is that a separate `docker run` gets
  a tmpfs of its own and cannot see a running server.
- **Adding an operation (CLI-19, CLI-20).** Add the endpoint on the server side
  and the matching method on the client; if a CLI command needs it, add it to the
  interface both routes implement, so the compiler requires the socket
  implementation and the direct-database one together, which is what stops the
  two routes from drifting apart.
- **Socket path limits (CLI-16).** A unix socket path is capped by the kernel at
  104 bytes on macOS and the BSDs and 108 on Linux. A deep `server.app_dir`
  overflows it, and the kernel's own error is a bare "invalid argument", so the
  server checks the length first and fails with a message naming the limit and
  the fix. On Windows the socket works (AF_UNIX is supported) but the 0600 chmod
  is a no-op and the directory ACL is what protects it.
- **The portal's own account (PORTAL-12).** ProjectPortal never holds the owner's
  key. A service account is an admin, so the ladder already keeps every admin but
  the owner off it; what makes it a service account is one rule, checked where
  every way in starts: it is never signed into. It cannot be made by hand either:
  create-user refuses `kind: "service"`. A key can learn about itself before it
  tries anything: `/api/me` answers `key` (role, `may_mint_keys`, `may_sign_in`,
  `expires_at`), `owner` and `kind`, and every refusal carries a `code`, so the
  portal branches on a code rather than on words. A key rotates its own secret,
  so the id, grants, lineage and expiry stay the same, what it made keeps
  working, and a leaked key that rotates still dies on schedule.

- **TLS (OPS-31).** Put nginx, Caddy or Traefik in front and let it hold the
  certificate.
- **`server.secure_cookies` (AUTH-7)** stays `true` whenever a proxy is serving
  HTTPS; set it to `false` only for a plain-`http://localhost` run. Getting this
  wrong is the single most common cause of "login does nothing": a `Secure` cookie
  is silently dropped over plain http, so the sign-in appears to succeed and the
  session never sticks.
