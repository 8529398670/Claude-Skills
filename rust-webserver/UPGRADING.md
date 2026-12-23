# Upgrading apps built with rust-webserver

Read by the `webserver-upgrade` skill. Add an entry whenever
`assets/template/` changes. Changes to `static/` and `config/language.yaml` are
in `../webserver-frontend/UPGRADING.md`.

## After cd3768e

**Indentation only, in every Rust file and shell script.** A level is now one tab, shown 5 wide by
`.editorconfig` in the skills repo. Nothing behaves differently. Run
`restyle.py` at the top of that repo on the app before merging and it causes no
conflicts.

## After 7e58581

**Spacing only, in every Rust file.** The template's Rust is now spaced like
the Go template's (`f( a , b )`, `rows[ 0 ]`) by `restyle.py` at the top of the
skills repo, which changes only the spaces between tokens. Nothing behaves
differently. `rustfmt.toml` now switches `cargo fmt` off, because it would undo
the spacing. Run `restyle.py` on the app's `src/` and `macros/` before merging
and the spacing causes no conflicts.

Fixes only, no upgrade; the contract stays 4.

- **First start** (`src/server.rs`, `src/instances/operations.rs`): a server with
  no instance makes one, `Default`, and the first account is named `Owner`
  (AUTH-20). The owner is settled before that, as `manage` already did.
- **Moving an account** (`src/instances/account_move.rs`): the refusals come in
  the spec's order, a service account is 409 `conflict` rather than
  `owner_seat`, and a refused field is named (INST-44). `MoveRequest`'s
  `on_name_clash` is the text as sent.
- **Control** (`src/security/guards.rs`): `/api/changes` and `/metrics` are
  reached from control (INST-8).
- **Restores** (`src/backup/`, `src/instances/registry.rs`): every name of one
  restore gets the same `-2`, `-3` when its stamp is taken (BAK-10).
- **Jobs** (`src/jobs/`): a failure is also written to the log of the instance
  it happened in (JOB-4).
- **Tests**: the `config` tests no longer assume port 8080, so they pass in a
  scaffolded app. `src/encryption/shared_cases.rs` reads the vectors every
  template shares (`src/testdata/crypto_cases.json`).

No config, no migration.

## After 905f71b

First version of the template. Nothing to upgrade from: an app built from it
is already current. The entry format is at the end of `../go-webserver/UPGRADING.md`.
