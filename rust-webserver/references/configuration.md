# Configuration

One file configures the server, Docker and the build. The rules are spec 09
(`../../webserver-spec/spec/09-config.md`); this file is what is specific to
the Rust template, and how to add a setting. Nothing reads environment
variables.

## Where the file is

The server and every `config` command use the first of:

1. `--file`, where the command takes one;
2. `./config/config.yaml`;
3. `~/.config/<slug>/config.yaml`.

In the container it is `/app/config/config.yaml`. `secret.key` is the file of
that name beside it. A relative path inside the file is resolved against the
project folder: the parent of a folder called `config`, or else the folder
that holds the file (CFG-6).

`config/defaults.yaml` is compiled into the binary and holds every key with
its comment. `config.yaml` is read over it with a strict decoder: a key that
is not in the defaults is an error, and so is a value of the wrong type or
one that breaks a rule in `src/config/validate.rs`. Every problem is
reported, each beginning with the key it is about. A project's own
`config.yaml` therefore needs only the keys it changes.

`config/config.example.yaml` is the same keys with their comments, for a
person to copy. Neither `config.yaml` nor `secret.key` is committed
(`.gitignore`).

## Apply tags

Every key's comment ends in one tag. A key with none fails the test
`every_key_carries_an_apply_tag` (CFG-14).

| Tag | When a change takes effect |
|---|---|
| `[live]` | within about two seconds, with no restart (`live::CHECK_EVERY_SECONDS`) |
| `[restart]` | at the next start; the reload message lists it under "on restart" |
| `[scripts]` | read only by `scripts/build.sh` and `docker/*.sh` |

A watcher checks the file every two seconds. An edit that does not validate
is reported and ignored, and the server keeps running on the last good
settings. Code reads settings through `c.config()` (a snapshot, so a request
never sees half of an edit). `app.config()` gives the same snapshot outside a
request. `live.boot()` is the configuration the server started with, for
the keys that only a restart changes.

The owner's Settings screen edits this file in place with the template's own
YAML editor (`src/config/edit.rs`), which keeps every comment. Some keys it
refuses (CFG-33, CFG-34):

- `FILE_ONLY` in `src/config/schema.rs`, because they name a path:
  `server.app_dir`, `server.static_dir`, `server.language_file`,
  `docker.data_dir`, `build.output_dir`;
- every `[scripts]` key inside the container;
- `server.host` and `server.app_dir`, which the image pins.

## The `config` commands

`server config <command>`, or `scripts/run.sh config <command>`. They run
before the HTTP stack and need neither a database nor a key.

| Command | What it does |
|---|---|
| `init [--file F \| --dir D]` | write `config.yaml` and `secret.key` from the defaults; never replaces a file |
| `example [--file F]` | write `config.example.yaml`; `-` prints it |
| `secret [--file F]` | write a new `secret.key`, never replacing one; `-` prints a fresh key |
| `migrate [--file F \| --dir D]` | refuses a `config.yaml` that still holds `server.secret_key`; otherwise does nothing. It never moves a key |
| `check [--file F]` | validate the file and the key, and warn about permissions |
| `set [--file F] section.key value` | change one setting, keeping every comment |
| `port [--file F] <number\|random>` | set `server.port` and `docker.host_port` together, and the port lines in `config/defaults.yaml`, `config/config.example.yaml` and `.skill-origin.yaml` |
| `shell [--file F] [--format sh\|bat] <server\|docker\|build>` | print the resolved values as shell assignments, for the scripts |
| `path` | print the file in use |

`port random` picks a free port from 20000 to 39999. The scripts get every
value they use from `config shell`, so a rule is written once, in Rust.

## The secret key

`secret.key` is 64 hexadecimal characters, mode 0600. It is read, never
replaced: a file that is not a key is an error, because a new key could not
read the old records (CFG-44). On a start:

- if the file exists it is read;
- inside the container a missing key is an error, because
  `docker/run.sh` mounts it read-only and the container never makes one;
- if a database exists and the key is missing, the server refuses to start
  and says to restore the key from a backup;
- otherwise it is made, which only happens on a fresh install outside the
  container.

A key readable by other users, or a `config.yaml` writable by every user,
makes the server print a warning at start and in `config check`.

`server.encrypt_at_rest` seals every database value and every activity-log
line. Session cookies are always sealed. Files are always encrypted on disk.

## The app directory

`server.app_dir`, empty meaning `~/.config/<slug>/`. In the container it is
always `/app/data`. It holds:

| Path | What |
|---|---|
| `control.db` | the control database: accounts and the registry of instances |
| `instances/<iid>/app.db` | one instance's database |
| `instances/<iid>/storage/` | its files |
| `instances/<iid>/logs/` | its activity log, one file per UTC day |
| `storage/`, `logs/` | the same two for the control scope, directly in the app directory |
| `control.sock` | the control socket (in the container: `/tmp/control/control.sock` on a tmpfs) |
| `backups/` | the backups `manage backup` and the scheduled job write |
| `uploads/` | uploads still arriving, beside `storage/` so a backup skips them |
| `config.yaml.bak` | the previous `config.yaml`, kept when the container rewrites it in place |
| `.rotate/pending` | a key rotation in progress |

The control scope's own id is `c`. The path of the socket may be at most 103
characters, a kernel limit; the server says so, and says to shorten
`server.app_dir`, when it is longer.

`server.control_socket: false` turns the socket off. `manage` then needs
the server stopped. It applies at the next start.

`scripts/run.sh manage paths` prints where all of this is.

## What to back up

`config.yaml`, `secret.key` and the app directory. `manage backup` and the
scheduled job write one archive of the databases and `storage/` without
stopping the server; `--include-key` adds `secret.key`. A backup without the
key is of no use without it. See `docker-and-deployment.md`.

## Adding a setting

1. **The default.** A key in `config/defaults.yaml`, in its section, with a
   comment saying what it does and ending in an apply tag. A key for a
   feature is inside a `# >>> feature:x` block.
2. **The field.** A line in the `settings!` macro in `src/config/mod.rs`,
   in the same section, with a trailing `// feature:x` if the feature can be
   cut:

   ```rust
   notes: Notes {
       enabled: bool,
       max_per_user: i64,
   }
   ```

   The fields in the template are `String`, `bool`, `i64` and `Vec<String>`. A new section is a
   new block; fence it as `logs` is, with `// >>> feature:x`.
3. **The rule.** A check in `src/config/validate.rs` with the key's full
   name at the front of the message:

   ```rust
   if !(1..=1000).contains(&config.notes.max_per_user) {
       bad("notes.max_per_user", "must be 1 to 1000");
   }
   ```

4. **The example.** `config/config.example.yaml` has the same keys. Copy the
   key and its comment there.
5. **The test.** `defaults_and_the_code_know_the_same_keys` in
   `src/config/tests.rs` compares `Config::KEYS` with `defaults.yaml` both
   ways. Run `cargo test` for the config module.
6. **A script value.** If a shell script needs it, add it to `shell_lines`
   in `src/config/command.rs` and read it from `config shell` in the script.

For a feature's switch, the key is `<feature>.enabled` tagged `[live]`, and
`src/features.rs` reads it (see `architecture.md`, "A new feature").

## Placeholders

The scaffolder fills two placeholders. They are `{{PROJECT_NAME}}` and
`{{PROJECT_SLUG}}`. They appear in `src/app_info.rs` (`NAME`, `SLUG`),
`config/defaults.yaml`, `config/config.example.yaml`,
`config/example_header.yaml`, the scripts, `.gitignore` and `.dockerignore`.
`Cargo.toml` has none: the package is always called `server`.
