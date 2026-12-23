# Upgrading apps built with python-webserver

Read by the `webserver-upgrade` skill. Add an entry whenever
`assets/template/` changes. Changes to `static/` and `config/language.yaml` are
in `../webserver-frontend/UPGRADING.md` from 37994d2 on.

## After cd3768e

**Indentation only, in every Python file and shell script.** A level is now one tab, shown 5 wide by
`.editorconfig` in the skills repo. Nothing behaves differently. Run
`restyle.py` at the top of that repo on the app before merging and it causes no
conflicts.

## After 7e58581

Fixes only, no upgrade; the contract stays 4. Every app needs them. They make
the template follow rules of the spec it did not follow.

- **Jobs** (`app/core/jobs.py`, `housekeeping.py`, `webhooks.py`, `app/main.py`):
  the webhook `job.failed` was queued in control, which has no webhooks, so
  nobody got it. It is queued in each instance the job failed in, whose own log
  also gets the entry (JOB-4). `registry.on_failure` now takes the instances'
  ids too: set it to `dispatcher.job_failed`. The due check allows a second of
  slack (JOB-2).
- **Purging** (`app/core/instances.py`): an instance brought back while the
  purge ran lost its files; the status is read again first (INST-34).
- **Restores.** A second restore in the same second renamed over the first
  one's kept copy of `control.db`; the stamp now gets `-2`, `-3`, ... (BAK-10). A
  backup whose manifest has no `schema_version` is refused. An instance left
  `offline` by a crash during its restore is put back at the next start
  (INST-38).
  `main.py` calls `manager.recover_offline()` for this.
- **Key rotation** (`app/core/config_secret.py`, `rotate.py`,
  `docker/rotate-key.sh`): given a different key than the pending rotation's,
  it is refused and names the pending one's fingerprint (CRYPTO-30). The script
  writes the new key before it stops the container (OPS-39).
- **Control** (`app/core/security.py`): `/api/changes` and `/metrics` are reached
  from control, so the owner's Jobs screen updates by itself (INST-8).
- **MCP** (`app/mcp/`, `app/apidocs/route.py`): a tool's refusal is the route's
  whole error body, with `code` and `field`, not only its sentence (MCP-9). The
  GET tools `admin_list_mirrors` and `admin_list_view_links` are marked read
  only (MCP-11), which changes `config/mcp.json` and `mcp.md`.
- **Scripts** (`app/core/config_command.py`, `docker/run.sh`): `config shell`
  names `control.db`, so `scripts/login.sh` works with the server stopped
  (OPS-2). `run.sh` reads the config and key files to check they can be read,
  and waits for its own port to come free (OPS-33).

Code of the app's own that has to change if it uses these:

- `Refusal( status , message )` in a tool takes the status a route would give.
- `decode_arguments` also answers the field, before `malformed`.
- `config_secret.mark_rotation( app_dir , old_key , new_key )`.
- `logger.prune_all()` answers `( result , failures )`, and a job over several
  databases answers `jobs.ScopeErrors` as its error.

No config, no migration. New test: `app/tests/test_crypto_cases.py`, which reads
vectors shared by every template (`app/tests/crypto_cases.json`).

## After 73a783e

Security fix, no upgrade; the contract stays 4. Every app needs it.

`app/core/security.py`, `app/models/sessions.py`: a renewed session cookie went
out on whatever reply came next, including an image or font marked
`Cache-Control: public`. A proxy or CDN that kept that reply with its cookie
could sign the next visitor in. The session is now renewed as the reply starts,
once its headers are known, and not at all when a shared cache may keep the
reply; the next reply that may carry the cookie renews both (spec AUTH-9,
HTTP-32). It covers an app's own cacheable routes too, with nothing to add to
them. Also fixed: `LoadActor`'s own refusals (429, 404) used up a renewal
without sending the cookie, and a session ended by its own request could be
sent its cookie again.

- `security.py`: `shared_cache_may_keep` and `LoadActor._renewing` are new;
  `LoadActor._sending_cookie` and `Actor.session_extended` are gone, and
  `_resolve_session` no longer calls `touch_session`. `_renewing` wraps `send`
  before `_refusal` runs.
- `sessions.py`: `touch_due` is new, and `touch_session` answers False when the
  record is gone.
- Code of the app's own that reads `session_extended`, or expects
  `resolve_actor` to record use, has to change. The template has none.

No config, no migration, no change to the generated docs. Test:
`app/tests/test_sessions.py`.

## After 2291077

Fixes only, no upgrade; the contract stays 4.

`app/core/instances_migrate.py`: the move to instances (INST-40) refused an
`app.db` sealed the old way, from before records were bound to their place, and
asked for "the previous version" to be started first. An app updated straight
past that version had none, so it could not start. The move now reads such a
database itself, in one start, and leaves the kept copy as it was. `manage
migrate-instances --dry-run` used to fail on such an `app.db`; it now reads a
temporary copy, which it removes. No config, no migration. An app that has
already moved is not affected. Test: `app/tests/test_instances.py`.

`app/routes/owner_instances.py`: the `portal_key` field's schema is tagged
`x-feature=api_keys`, so an app without API keys does not keep `NewAPIKey` in
`config/api.json`. Run `scripts/api_docs.sh`.

Tests only: `test_every_accent_is_readable` in `app/tests/test_brand.py` is marked
`appearance` (an app without that part has no Mono theme), and the key in
`app/tests/test_changes.py` is marked `api_keys`. Both failed in an app without
the part.

## After 96c5cac

Test fix only, no upgrade. `app/tests/test_mcp_parity.py`: the test that `/api/me` gives
`mcp_url` as `/api/mcp.json` without a repo now clears the repo first, so it
passes in an app whose own `config/defaults.yaml` sets `app.repo`.

## After be179bf

One upgrade; the contract stays 4.

**Upgrade `account-transfer`: move an account to another instance or server (`POST /api/admin/users/{user_id}/export` and `/import`, capability `account_transfer`), or to another instance of the same container in one call (`POST /api/owner/instances/{iid}/users/{user_id}/move`, capability `account_move`).**
Needs: `user-data-copy`. It is core (its files part comes and goes with the files feature).
Marks: `"account_transfer"`, `"account_move"`, `left_records`, `after_commit`, `export_user_data`, `import_user_data`, `PartWriter`, `PipedBundle`, `EVENT_USER_EXPORTED`, `transfer:`
Files: `app/models/transfer.py` (new), `app/models/transfer_files.py` (new, whole-file feature:files),
`app/routes/transfer.py` (new), `app/tests/test_transfer.py` (new),
`app/models/account_move.py` (new), `app/routes/account_move.py` (new), `app/tests/test_account_move.py` (new),
`app/tests/test_transfer_files.py` (new, whole-file feature:files),
`app/tests/transfer_cases.json` (new, shared with go-webserver byte for byte),
`app/models/user_data.py`, `app/models/webhooks.py`, `app/core/db.py`, `app/core/error_codes.py`,
`app/apidocs/__init__.py`, `app/core/config.py`, `app/core/config_live.py`, `config/defaults.yaml`,
`config/config.example.yaml`, `app/routes/__init__.py`, `app/routes/account.py`,
`app/tests/test_portal_contract.py`, `app/tests/test_portal_conformance.py`, `app/routes/logs.py`,
`app/core/config_schema.py`, `app/tests/support.py`, `app/models/credentials.py`, `app/routes/admin.py`,
`scripts/contract_check.sh`, the generated docs

The export streams one account's data as a gzip'd tar (`manifest.json`,
then `files/<id>`, then `parts/<name>.jsonl`) from one read snapshot; the
import reads that bundle into an existing account on another instance or
server, in one write transaction, with `on_name_clash` and `dry_run` as the
copy has them (spec AUTH-79 to AUTH-88, FILE-33). ProjectPortal uses it only
while `/api/me` lists `account_transfer`, so an app without it keeps
working: the portal just cannot move accounts there. Within one container
the portal calls the move instead while `/api/me` lists `account_move`
(spec INST-42 to INST-46).

- Copy the nine new files from the template as they are (cut
  `transfer_files.py` and `test_transfer_files.py` in an app without
  `files`, and the `# feature:...` lines of the tests with their features).
  `transfer` goes in both the import list and `MODULES` of
  `app/routes/__init__.py`, after `themes`, and `account_move` after
  `account`.
- `db.py`: `Store.reading()`, a read snapshot (the export's).
- `user_data.py`: `UserData` gains `export` and `import_`, `transferable()`
  and `not_transferred()`; `ExportFunction`, `ImportFunction` and
  `NOT_TRANSFERABLE` are new. `register_user_data( name , copy , * ,
  export=None , import_=None , mirror=None , not_mirrored="" )`: everything
  after `copy` is keyword-only now, so a call that passed `mirror`
  positionally names it. `template_parts()` gives themes `export=export_themes ,
  import_=import_themes`, shortcuts `export_shortcuts` / `import_shortcuts`,
  files `export_files` / `import_files` (from `transfer_files`, inside the
  `feature:files` block). `register_user_data_records` sets `export` and
  `import_`; its copy is split so the import shares `add_records`.
- `webhooks.py`: `EVENT_USER_EXPORTED = "user.exported"`,
  `EVENT_USER_IMPORTED = "user.imported"`, after `EVENT_USER_DATA_COPIED`
  in both places (`# feature:webhooks` app only).
- `error_codes.py`: `CODE_BAD_BUNDLE`, `CODE_FORMAT_UNSUPPORTED`,
  `CODE_APP_MISMATCH`, `CODE_UNKNOWN_PART`, `CODE_TOO_LARGE`, appended to
  `ERROR_CODES`; `apidocs/__init__.py`: the same five in `ErrorReply.code`
  after `"forbidden"`, and `BINARY_TYPES` so `application/x-transfer+gzip`
  documents as binary.
- `config.py` / `config_live.py`: `transfer.max_bytes`
  (`TransferSection`, `Config.transfer_max_bytes`, default 2 GiB, must be
  positive, live). `config_schema.py`: `WIDE_INT_KEYS`, so the Settings
  screen takes this key in the signed 64-bit range (CFG-30), and
  `tests/support.py` samples it at 3221225472. `defaults.yaml` and `config.example.yaml`: the
  `transfer:` section after `files:`.
- The import's body is exempt from `server.body_limit_bytes` (HTTP-6): its
  route nests a `RequestBodyLimitMiddleware` with no limit (the
  `StreamedBody` guard in `routes/transfer.py`) and reads `request.stream()`
  against `transfer.max_bytes` itself. Nothing changes in `main.py`.
- `account.py`: `found.append( "account_transfer" )` then
  `found.append( "account_move" )` last in `capabilities()`, and the
  description ends `..., user_data_mirror, account_transfer, account_move.`
  `test_portal_contract.py` asserts both are listed. `contract_check.sh`: the
  PASS / WARN `account transfer:` and `account move:` lines after the
  `mirrors:` ones; `test_portal_conformance.py` checks for both PASS lines.
- **The move within one container** (INST-42 to INST-46).
  `transfer.py`: `ExportStream.close()` (stop, then wait for the thread to
  give its read snapshot back), `PipedBundle` (an `ExportStream` read as a
  file), and `import_user_data( ... , into= )`, which answers the receiving
  account inside the import's transaction. `account_move.py` runs INST-44's
  refusals in order, then the export in its own thread piped into the
  import with no size cap; without `into_user_id` the account is made in the
  import's transaction (display name, role, expiry, username); after the
  commit the source is deleted in a transaction of its own unless
  `keep_source`. Either side failing closes the other. The route,
  `routes/account_move.py`, is guarded as `POST
  /api/owner/instances/{iid}/admins` is (`RequireControl`,
  `RequireOwnerOrControlKey`, `mcp_http` for the control key). `logs.py`:
  `audit` and `audit_as` take `scope=`, so the move writes `user data
  exported` (and `user deleted`, or `moved account not deleted`) to the
  source's log, `user data imported` to the target's, and `account moved`
  to control's. Nothing is logged or sent on a dry run.
- Run `scripts/api_docs.sh` for the docs (both routes are in `mcp.json`'s
  `http_only`: a transfer bundle is a binary stream).
- **The app's own parts.** A part registered with
  `register_user_data_records` moves with nothing more. A part registered
  with `register_user_data_not_copied` stays behind with its own reason. A
  part with its own copy function and no `export=` / `import_=` is left
  behind, listed in `not_transferred` as "not transferable yet", until it
  has both. Those are the parts that need hand work: anything whose records
  point at another part's, or live outside one bucket, or write outside the
  database. For the `entries` part above:

  ```python
  from app.models.transfer import BadBundleError


  def export_entries( tx: Transaction , user: User , out: Any ) -> None:
      """One JSON object per entry. The records keep their own ids, which
      the import maps to new ones."""
      for _ , entry in tx.all( BUCKET_ENTRIES ):
          if entry[ "user_id" ] == user.id and entry.get( "deleted_at" ) is None:
              out.write( entry )


  def import_entries( tx: Transaction , user: User , reader: Any , ids: IDMap , options: CopyOptions ) -> PartReport:
      """Reads them back: each points at its playlist's new id, from the id
      map the playlists part filled."""
      report = PartReport()
      for entry in reader:
          if not isinstance( entry.get( "playlist_id" ) , int ):
              raise BadBundleError( "entries: an entry without a playlist" )
          playlist = ids.get( "playlists" , entry[ "playlist_id" ] )
          if playlist is None:
              report.skipped += 1  # its playlist was skipped as a clash
              continue
          new_id = tx.next_sequence( BUCKET_ENTRIES )
          tx.put( BUCKET_ENTRIES , new_id , { **entry , "id": new_id , "user_id": user.id , "playlist_id": playlist } )
          ids.set( "entries" , entry[ "id" ] , new_id )
          report.copied += 1
      return report


  register_user_data( "entries" , copy_entries , export=export_entries , import_=import_entries )
  ```

  `reader` yields each line as a dict and refuses (400 `bad_bundle`) a line
  that is not a JSON object; the import checks the line count itself. A
  record the part cannot take is refused with `BadBundleError( "..." )`,
  never skipped silently. Nothing is written to disk by a part on a dry run
  (`options.dry_run`): the whole transaction is rolled back after. Never
  write a credential or a secret into a part.
- **A part never copied that still moves** (AUTH-87). Records shared inside
  one instance but owned by one person (a board in a todo app) are
  registered as not copied, so a copy never hands out a second owner, and
  may still move with their owner:
  `register_user_data_not_copied( "boards" , "shared with the team" ,
  export=export_boards , import_=import_boards )`. Copy-from keeps listing
  it under `not_copied`, a mirror leaves it out, and an export, import or
  move takes it along (it is not in `not_transferred`). Which records go is
  the part's choice; the house rule is that what the account owns alone
  moves, what it owns and shares is copied for it (the others keep the
  original), and what others own stays. `user_data.py`: `transferable()` no
  longer needs a copy function, `not_transferred()` is empty for any part
  that moves, and `register_user_data_not_copied` takes keyword-only
  `export` and `import_`.
- **Deleting an account that moved away** (AUTH-89). `POST
  /api/admin/users/{user_id}/delete` takes `{"moved": true}` (and the bulk
  delete per item): whoever relayed a move sends it after the import's 200,
  and the move's own source delete (INST-45) always counts as moved. Then
  each part's `left( tx , user )` runs inside the delete's transaction,
  before the account goes, and removes what the part's export carried. The
  audit entry and `user.deleted` carry `moved: true`; without it a delete
  is unchanged. `register_user_data` and `register_user_data_not_copied`
  take `left=`; `register_user_data_records` parts and the template's own
  have one (themes and shortcuts clear the account's own; files removes its
  records, and their bytes once the delete has committed, through the new
  `Transaction.after_commit` in `db.py`). `credentials.delete_user` takes
  `moved=`. A custom part with no `left` keeps AUTH-24's behaviour (its
  records outlive the account). Write one by the same house rule as its
  export: what the account owned alone goes, what it owned and shared stays
  with the others (hand its ownership to one of them), what others own
  stays. For the `entries` part above:

  ```python
  def left_entries( tx: Transaction , user: User ) -> None:
      tx.delete_where( BUCKET_ENTRIES , lambda _key , entry: entry[ "user_id" ] == user.id )


  register_user_data( "entries" , copy_entries , export=export_entries , import_=import_entries , left=left_entries )
  ```
- **Test:** `python -m unittest app.tests.test_transfer app.tests.test_account_move app.tests.test_portal_contract app.tests.test_portal_conformance app.tests.test_config_schema`
  passes (plus `app.tests.test_transfer_files` with `files`). Then export a
  real account, import it into an empty account on another instance with
  `dry_run=true` first, and check each part's counts and `not_transferred`.

## After 37994d2

Three upgrades; the contract stays 4.

**Upgrade `config-port`: one command sets the port everywhere.**
Needs: nothing.
Marks: `config port`, `def command_port`
Files: none new

- `config port <number|random>` sets `server.port` and `docker.host_port`
  together in `config.yaml` and, run from a checkout, in `config/defaults.yaml`,
  `config/config.example.yaml` and `.skill-origin.yaml`. `random` picks a free
  port in 20000-39999, as `scaffold.py` does. Every committed file is checked
  for the expected port lines before any is written.
- Run it as `scripts/run.sh config port random` or `scripts/run.sh config port 23456`.
- **Test:** `scripts/run.sh config port random`, then `git diff` shows the same new
  port in `defaults.yaml`, `config.example.yaml` and `.skill-origin.yaml`, and
  `scripts/run.sh config check` passes.

**Upgrade `easy-logins`: login links for anyone in one command, the same in Go and Python.**
Needs: nothing.
Marks: `APP_IN_CONTAINER`, `--new "Grace"`
Files: `docker/login.sh`

- `scripts/login.sh --new "Grace"` makes a normal account and prints its first
  link (`--admin` or `--viewer` for those roles); `--list` shows every
  account. `scripts/login.sh 3` still mints a link for account 3.
- New `docker/login.sh` does the same against the running container, with
  nothing but Docker on the host (no Go toolchain or venv). `docker/lib.sh`
  gains `APP_IN_CONTAINER`, the app's command inside the container.
- `scripts/login.bat` takes the same `--new`, `--admin`, `--viewer` and
  `--list`.
- Flags go to `manage` in their `--name` form in both templates.
- **Test:** `scripts/login.sh --list`, `scripts/login.sh --new "Test"`, and with
  the container up, `docker/login.sh --list`.

**Upgrade `tell-from-any-thread`: `changes.tell` and `tell_everyone` are safe from a worker thread.**
Needs: nothing.
Marks: `def handed_over(`
Files: `app/core/changes.py`, `app/tests/test_changes.py`, `app/tests/test_jobs_routes.py`

A plain-`def` route runs in a worker thread, and a job runs in one too. A
`tell` from there put the nudge on an `asyncio.Queue` from the wrong thread,
which is not safe and could leave it unsent until something else woke the
loop. Go's `Tell` has always been safe from any goroutine.

- `changes.py`: `Notifier.handed_over(tell, *arguments)` hands the call to
  `self.loop` with `call_soon_threadsafe` when the caller is not on that loop
  (dropping it when no loop is set or the loop is closed), and `tell` and
  `tell_everyone` call it first. `tell_everyone_from_thread` is now just
  `tell_everyone`, kept for existing callers. The module docstring says so.
- `test_changes.py`: `test_a_thread_can_tell_its_scope`,
  `test_on_the_loop_a_tell_arrives_at_once`.
- `test_jobs_routes.py` `test_owner_only`: `names` starts with `"mirrors"` as
  well, since the `mirrors` job is always registered (the test failed without
  it).
- Behavior: an app route or job that already called `tell` off the loop now
  delivers its nudge promptly. Nothing else changes.
- **Test:** `python -m unittest app.tests.test_changes app.tests.test_jobs_routes` passes.

**Spacing only, in every Python file.** The template's Python is now spaced
like the Go template's (`f( a , b )`, `rows[ 0 ]`, `{ "a": 1 }`) by
`scripts/restyle.py`, which changes only whitespace between tokens. Nothing
behaves differently. Existing apps do not need the new style: an update past
this commit brings it to the files an app has not edited, and where a file
conflicts only because of spacing, keep the app's side.

## After ccc7351

Four upgrades; the contract stays 4.

**Upgrade `empty-key-default`: a config key written with no value (`port:`) keeps its default instead of stopping the server.**
Needs: nothing.
Marks: `is read as if the line`
Files: `app/core/config.py`, `app/tests/test_config_schema.py`

Python refused an empty `int` or `bool` key ("has no value") and read an
empty `string` key as `""`; Go has always kept the default for all three
(spec CFG-7, CFG-9). An empty list key stays the empty list in both.

- `config.py` `decode_strict`: after the `list[str]` branch, a value that is
  a null scalar is skipped (`continue`), with the comment beginning "A key
  written with no value (`port:`) is read as if the line were not there".
- `config.py` `_scalar`: the "has no value (delete the line to use the
  default)" error is removed; the `str` branch keeps `""` for a null, which
  now only an empty list item reaches.
- `test_config_schema.py`: `test_a_key_with_no_value_keeps_its_default`.
- Behavior: a config.yaml that failed to load over an empty key now loads.
  One that relied on `key:` meaning `""` for a string key with a non-empty
  default now gets the default: write `key: ""` for the empty string.
- **Test:** `python -m unittest app.tests.test_config_schema` passes.

**Upgrade `proxy-keys-restart`: `server.trust_proxy`, `trusted_proxies` and `proxy_header` apply on restart, as in Go.**
Needs: nothing.
Marks: `are [restart], as in Go,`
Files: `app/core/config_live.py`, `config/defaults.yaml`, `config/config.example.yaml`,
`app/tests/test_config_schema.py`

They were [live] in Python only; Go fixes them when the app is built. A
setting that decides whose address a request carries is now read once, the
same way in both.

- `config_live.py` `live_config`: the `trust_proxy=`, `trusted_proxies=` and
  `proxy_header=` lines are removed, with a two-line comment in their place.
- `defaults.yaml` and `config.example.yaml`: the `# [live]` tag above
  `trust_proxy: true` becomes `# [restart]`. In the app's own
  `config/config.yaml` too, if it carries the tag.
- `test_config_schema.py`: `server.trust_proxy` is expected as `MODE_RESTART`.
- Behavior: an edit to these keys in config.yaml or the Settings screen now
  shows "takes effect when the server restarts" and waits for it. Tell the
  user.
- **Test:** `python -m unittest app.tests.test_config_schema app.tests.test_config_live` passes.

**Upgrade `scripts-help-text`: the Settings screen's `[scripts]` tooltip no longer names `scripts/build.sh`, which Python has no copy of.**
Needs: nothing.
Marks: `Read by the scripts in scripts/ and docker/`
Files: `config/language.yaml`

- `language.yaml` `settings.apply_scripts_help`: "Read by the scripts in
  scripts/ and docker/ the next time they run." An app that reworded it keeps
  its own text.


Tests only, no app behavior changes:

**Upgrade `two-factor-test-file`: the two-factor cases move from `test_passwords.py` into their own `test_two_factor.py`.**
Needs: nothing.
Marks: `the code and the challenge working only once`
Files: `app/tests/test_passwords.py`, `app/tests/test_two_factor.py`

The Go suite has `server/routes/two_factor_test.go`; Python kept the same
cases inside `test_passwords.py`, so the two suites no longer mirrored each
other file for file (spec 13-conformance.md).

- New `app/tests/test_two_factor.py`, first line
  `# whole-file feature:two_factor`, holding the `TwoFactorTest` class moved
  unchanged from `test_passwords.py`, together with its two `feature:passwords`
  blocks. It imports `AuthRoutesTestCase`, `TestClient`, `code_for` and
  `login_rules` from `app.tests.test_passwords`, which stays the shared
  fixture.
- `test_passwords.py`: the `TwoFactorTest` class and its `feature:two_factor`
  fences are removed; the `asyncio` and `json` imports (only it used them)
  are removed; the docstring no longer mentions two-factor.
- Only for apps that copied the template's tests (`--tests`) and still have
  two-factor. An app that changed `TwoFactorTest` keeps its own version of the
  cases: move them as they are.
- **Test:** `python -m unittest app.tests.test_two_factor app.tests.test_passwords`
  passes, with the same number of tests as before the move.

## After 6b19596

One upgrade; the contract stays 4.

**Upgrade `portal-switch`: `auth.portal` in config.yaml switches ProjectPortal off and on.**
Needs: nothing.
Marks: `portal_on`, `class RequirePortal`, `auth.portal is off`
Files: `config/defaults.yaml`, `config/config.example.yaml`, `app/core/config.py`,
`app/core/config_live.py`, `app/core/security.py`, `app/routes/portal.py`,
`app/routes/account.py`, `app/manage.py`, `static/js/portal.js`,
`app/tests/test_portal_account.py`

Until now the only way to cut the portal off without breaking every other
API key was revoking its keys, which then had to be made and pasted again.

- Config: `auth.portal: true` [live] after `api_key_ttl_seconds`, inside the
  `feature:api_keys` markers, with its comment. `AuthSection.portal`;
  `Config.portal_enabled` (required, after `api_keys_enabled`), filled in
  both `build_config` and `config_live`; the `Config.portal_on` property
  (`api_keys_enabled and portal_enabled`). An app's config.yaml without the
  key takes `true`, so nothing changes until the owner sets it.
- `security.py` `_resolve_api_key`: right after `load_api_key`, a key whose
  account `is_service` is not believed while `portal_enabled` is false.
- `portal.py`: `RequirePortal` guard (404 unless `portal_on`), on every
  route as `use=[RequirePortal]`.
- `account.py` `capabilities()`: `service_accounts` only while
  `portal_enabled`; `owner_sign_in` and `instance_admin_sign_in` on
  `portal_on`.
- `manage.py` `command_portal_connect`: refuses while `portal_enabled` is false.
- `portal.js`: the Connect card stays hidden unless `me.capabilities` lists
  `service_accounts`.
- The generated docs do not change.
- **Test:** `python -m unittest app.tests.test_portal_account` passes,
  including `test_auth_portal_off_shuts_the_portal_out_and_back_in`.

## After f209326

One upgrade; the contract stays 4.

**Upgrade `view-link-options`: a view link's banner is a choice, and a link can open without a click (`show_banner`, `auto_open`).**
Needs: `view-links-and-mirrors`.
Marks: `ViewLinkNeedsConfirmError`, `AutoOpenNeedsUnlimitedError`, `"view_links.auto_open_label"`
Files: `app/models/view_links.py`, `app/routes/view_links.py`, `app/routes/account.py`,
`app/tests/test_view_links.py`, `static/js/app.js`, `static/js/api.js`, `static/js/view_links.js`,
`config/language.yaml`, the generated docs

The viewing banner was always shown, and every view link asked the visitor
to press Open view (spec AUTH-77, AUTH-78, UI-65).

- `view_links.py` (model): `show_banner` and `auto_open` on `ViewLink`
  (`to_record`, `from_record`, `info`); `issue_view_link` takes both and
  raises `AutoOpenNeedsUnlimitedError` for `auto_open` with a use limit;
  `redeem_view_link(..., auto=False)` raises `ViewLinkNeedsConfirmError`
  before `uses += 1` when the link lacks `auto_open`. Records stored before
  read both as false, so **existing links lose their banner**: say so to the
  user.
- `view_links.py` (routes): `ShowBanner`/`AutoOpen` on `CreateViewLink`,
  `AdminCreateViewLink` and the `ViewLink` reply; `OpenViewLink.auto`;
  `open_view_link` answers 409 to `ViewLinkNeedsConfirmError`, and its
  `@route` gains the sentence and `errors=(409,)`; `_issue` answers 400 to
  `AutoOpenNeedsUnlimitedError` and logs both choices.
- `account.py`: `MeViewing.show_banner`; `label` is filled only when the
  link has `show_banner`.
- Frontend: as the go-webserver entry of the same name (the files are
  identical). Run `scripts/api_docs.sh`.
- **Test:** `python -m unittest app.tests.test_view_links` passes.

## After 9548fd5

Three upgrades; the contract stays 4.

**Upgrade `user-data-copy`: copy one account's data to another (`POST /api/admin/users/{user_id}/copy-from`, capability `user_data_copy`).**
Needs: nothing; it is core (its files, themes and shortcuts parts come and go with those features).
Marks: `"user_data_copy"`, `register_user_data`, `copy_user_data`, `EVENT_USER_DATA_COPIED`, `copy_files`
Files: `app/models/user_data.py` (new), `app/models/user_data_files.py` (new, whole-file feature:files),
`app/routes/user_data.py` (new), `app/tests/test_user_data.py` (new),
`app/tests/test_user_data_files.py` (new, whole-file feature:files), `app/routes/__init__.py`,
`app/models/webhooks.py`, `app/routes/account.py`, `app/tests/test_portal_contract.py`,
`app/tests/test_portal_conformance.py`, `scripts/contract_check.sh`, the generated docs

ProjectPortal's "Duplicate a person" and "Import data from someone" make the
account on each app and then call this, so the copy gets the person's records
too (spec AUTH-55 to AUTH-61). The portal uses it only while `/api/me` lists
`user_data_copy`, so an app without it keeps working: a duplicate there just
starts empty.

- Copy the four new files from the template as they are (cut
  `user_data_files.py` and its test in an app without `files`; cut the
  `# feature:appearance` line, the `# feature:shortcuts` line and the
  `feature:files` block of `template_parts()` with their features).
  `user_data` goes in both the import list and `MODULES` of
  `app/routes/__init__.py`. Run `scripts/api_docs.sh`.
- `app/models/webhooks.py`: `EVENT_USER_DATA_COPIED = "user.data_copied"`,
  in `EVENTS` after `EVENT_USER_DELETED` (`# feature:webhooks` app only).
- `app/routes/account.py`: `found.append("user_data_copy")` last in
  `capabilities()`, and the field's description ends
  `..., user_theme, instances, instance_admin_sign_in, user_data_copy.`
- `app/tests/test_portal_contract.py` asserts `user_data_copy` is listed;
  `scripts/contract_check.sh` gets the PASS / WARN `user data copy:` lines
  before `mints=""`, and `test_portal_conformance.py` checks for the PASS line
  after the `PASS  instance admins:` check.
- **Then register the app's own records** -- this is the part only the app
  knows, so read its `app/models/` and ask the user when a kind of record is
  unclear. Every bucket whose records belong to one person gets a part, in
  the model's own module (imported at startup), in an order where a record
  comes after what it points at:

  ```python
  from app.core.db import Transaction
  from app.models.user_data import (CopyOptions, IDMap, PartReport, register_user_data,
                                    register_user_data_not_copied, register_user_data_records)
  from app.models.users import User

  # A bucket whose records carry user_id and name: new ids, the clash rule and
  # the id map, in one call. Every other field is copied as it is. Optional:
  # user_field, name_field, name_max (80).
  register_user_data_records("playlists", BUCKET_PLAYLISTS)


  def copy_entries(tx: Transaction, from_user: User, to_user: User, ids: IDMap, options: CopyOptions) -> PartReport:
      """A part whose records point at another part's: each copy points at the
      copied playlist, read from the id map."""
      report = PartReport()
      theirs = [record for _, record in tx.all(BUCKET_ENTRIES)
                if record["user_id"] == from_user.id and record.get("deleted_at") is None]
      for entry in theirs:
          playlist = ids.get("playlists", entry["playlist_id"])
          if playlist is None:
              report.skipped += 1  # its playlist was skipped as a clash
              continue
          new_id = tx.next_sequence(BUCKET_ENTRIES)
          tx.put(BUCKET_ENTRIES, new_id, {**entry, "id": new_id, "user_id": to_user.id, "playlist_id": playlist})
          ids.set("entries", entry["id"], new_id)
          report.copied += 1
      return report


  register_user_data("entries", copy_entries)
  register_user_data_not_copied("games", "shared with other players")
  ```

  A part that supports `merge` checks `options.on_name_clash == CLASH_MERGE`,
  adds the source's items to the target's record of that name, counts it in
  `report.merged` and calls `report.clash(name)`; `options.suffixed_name`
  gives the suffixed name otherwise. A part that writes outside the database
  takes it back with `options.undo(fn)`, and writes nothing there when
  `options.dry_run`. Records shared between people (a game, a conversation)
  are `register_user_data_not_copied`, never copied. Anything with a
  credential or a secret in it is never registered.
- **Test:** `python -m unittest app.tests.test_user_data app.tests.test_portal_contract`
  passes (plus `app.tests.test_user_data_files` with `files`). Then copy a real
  account to a new one with `dry_run` first, and check each part's counts are
  what the app's records say.

**Upgrade `view-links-and-mirrors`: read-only links to an account, and one account's data kept copied into another (capabilities `view_links`, `user_data_mirror`).**
Needs: `user-data-copy`. Both are core (the files part of a mirror comes and goes with the files feature).
Marks: `"view_links"`, `"user_data_mirror"`, `view_link_id`, `redeem_view_link`, `view_link_may_call`, `MirrorPart`, `sync_all_mirrors`, `EVENT_MIRROR_CREATED`
Files: `app/models/view_links.py` (new), `app/models/mirrors.py` (new),
`app/models/mirror_files.py` (new, whole-file feature:files), `app/routes/view_links.py` (new),
`app/routes/mirrors.py` (new), `app/tests/test_view_links.py` (new), `app/tests/test_mirrors.py` (new),
`app/tests/test_mirror_files.py` (new, whole-file feature:files), `app/models/user_data.py`,
`app/models/sessions.py`, `app/models/credentials.py`, `app/models/webhooks.py`, `app/core/db.py`,
`app/core/security.py`, `app/core/housekeeping.py`, `app/core/logs.py`, `app/core/middleware.py`,
`app/routes/__init__.py`, `app/routes/account.py`, `app/routes/mcp_tools_accounts.py`,
`app/apidocs/generate.py`, `app/tests/test_jobs.py`, `app/tests/test_portal_contract.py`,
`app/tests/test_portal_conformance.py`, `scripts/contract_check.sh`,
`static/js/view_links.js` (new), `static/js/mirrors.js` (new), `static/js/api.js`, `static/js/app.js`, `static/js/track.js`,
`static/index.html`, `static/css/style.css`, `config/language.yaml`, the generated docs

A view link shows one person's account to whoever holds it, read-only, with
no sign-in ("let Mum see my lists"). A mirror keeps what one account makes
copied into another, so one account can gather several people's data
(spec AUTH-62 to AUTH-76).

- `db.py`: buckets `view_links`, `mirrors`, `mirror_links` in `BUCKETS`. No
  migration: they are created at startup.
- Copy the eight new files from the template as they are (cut
  `mirror_files.py` and its test in an app without `files`). `view_links`
  and `mirrors` go in both the import list and `MODULES` of
  `app/routes/__init__.py`, which also serves `/view/{credential:path}` the
  way it serves `/login/`.
- `sessions.py`: sessions carry `view_link_id`; `load_session` refuses one
  whose link is revoked, expired or gone.
- `security.py`: a view link's session acts as `viewer`; `Actor.viewing`,
  `VIEW_LINK_HIDDEN`, `view_link_may_call`, and a first check in the view-only
  guard that answers 403 `view_only`; `signing_in` counts `/api/view`.
  `middleware.py`: `/api/view` in `SIGN_IN_PATHS`, and `/view/` is never a
  static asset; `logs.py`: `/view/` among the secret path prefixes.
- `credentials.py`: revoke-all revokes view links; delete-user deletes them
  and the account's mirrors (`delete_mirrors_for_user_tx`).
- `user_data.py`: `UserData` gains `mirror` and `not_mirrored`;
  `register_user_data(name, copy, mirror=None, not_mirrored="")`; themes and
  shortcuts get `not_mirrored=SETTINGS_NOT_MIRRORED`, files
  `mirror=FilesMirror()`; `register_user_data_records` parts are mirrored.
- `housekeeping.py`: purge also purges view links (the note gains
  `, N view links`); a `mirrors` job every 30 seconds in every database,
  calling `sync_all_mirrors`. `test_jobs.py` expects both.
- `account.py`: `"view_links"` and `"user_data_mirror"` after
  `"user_data_copy"`, both in the capabilities description; `viewing`
  (`MeViewing | None`) in `/api/me`, with no `login_link` while viewing.
  `mcp_tools_accounts.py`: `with_view_url`. `generate.py`: `/view/*` among
  the page routes.
- `webhooks.py`: `EVENT_MIRROR_CREATED`, `EVENT_MIRROR_DELETED` after
  `EVENT_USER_DATA_COPIED`.
- Frontend: the same as go-webserver's entry (the static files and
  `language.yaml` are the same in both templates).
- Run `scripts/api_docs.sh`.
- **The app's own parts.** A `register_user_data_records` part is mirrored
  with nothing more. A part with its own copy function is left out of
  mirrors (listed under `not_mirrored`) until it has a mirror; give it one
  when its records should follow, or `not_mirrored="..."` when they should
  not. For the `entries` part above:

  ```python
  from app.models.mirrors import MirrorFields, MirrorSkip, MirrorSync


  class EntriesMirror:
      """Keeps entries in step; each points at its playlist's copy."""

      def fields(self) -> MirrorFields:
          return MirrorFields(name_field="-")  # entries have no name

      def list(self, tx: Transaction, user: User) -> dict[str, dict]:
          return {str(record["id"]): record for _, record in tx.all(BUCKET_ENTRIES) if record["user_id"] == user.id}

      def write(self, tx: Transaction, user: User, record_id: str, record: dict, sync: MirrorSync) -> tuple[str, dict]:
          playlist = sync.other("playlists", str(record["playlist_id"]))
          if playlist is None:
              raise MirrorSkip()  # its playlist is not mirrored (yet)
          new_id = int(record_id) if record_id else tx.next_sequence(BUCKET_ENTRIES)
          stored = {**record, "id": new_id, "user_id": user.id, "playlist_id": int(playlist)}
          tx.put(BUCKET_ENTRIES, new_id, stored)
          return str(new_id), stored

      def delete(self, tx: Transaction, user: User, record: dict, sync: MirrorSync) -> None:
          tx.delete(BUCKET_ENTRIES, record["id"])


  register_user_data("entries", copy_entries, mirror=EntriesMirror())
  ```

  The engine decides what changed (a hash of each record without its id,
  owner and name), names copies by the clash rule, links each copy to its
  original and never mirrors a copy onward; a part only lists, writes and
  deletes. Something written outside the database is taken back with
  `sync.undo(fn)`; something removed outside it goes in `sync.after(fn)`.
- **Data people share** (a household, a team, a board) is not one person's:
  register it with `register_user_data_not_copied("households", "shared by the
  household's members: add the person to the household instead")`, and
  mirrors list it with that reason. When the app attaches a person's files
  to such a record (photos of a household's items), the template's files part
  would copy them as the other account's personal files: skip them in both
  `copy_files` and `FilesMirror.list` (for example skip a file whose
  `household_id` is set).
- **The app's own screens.** A view link's session is a viewer, and the
  server refuses every write, but a screen that decides its buttons by the
  app's own roles (a household owner, a board editor) still shows them.
  Hide them when `me.viewing` is set, or mark them `data-write`, so a view
  shows no buttons that only answer 403.
- **Test:** `python -m unittest app.tests.test_view_links app.tests.test_mirrors app.tests.test_portal_contract app.tests.test_jobs`
  passes (plus `app.tests.test_mirror_files` with `files`). Then make a view
  link on the Account screen, open it in a private window, and check the
  banner and that nothing can be changed; and mirror a test account into
  another, change a record, and see it follow within a minute.

**Upgrade `live-screens`: screens refresh themselves when the server says what changed (`GET /api/changes`, `changes.js`).**
Needs: nothing; it is core (the Jobs screen's use of it comes and goes with the jobs feature).
Marks: `changes.Notifier(`, `Changes.watch(`, `still_signed_in`, `tell_everyone_from_thread`, `on_change`
Files: `app/core/changes.py` (new), `app/routes/changes.py` (new), `app/tests/test_changes.py` (new),
`static/js/changes.js` (new), `app/core/sse.py`, `app/core/security.py`, `app/core/jobs.py`,
`app/main.py`, `app/routes/__init__.py`, `app/tests/route_support.py`, `app/tests/test_jobs.py`,
`static/js/jobs.js`, `static/js/api.js`, `static/js/app.js`, `static/index.html`, the generated docs

- `app/core/sse.py` is core now: drop `whole-file feature:logs` (keep it on
  `test_sse.py`, which tests the Logs route), and the `# feature:logs` on its
  import in an app whose Logs feature is cut. New: `Client.accept` (a filter
  `Hub.join(accept)` takes, asked with the event's name and data, which
  `publish` now passes), `Hubs.publish_all`, and a client that lost a message
  to a full queue is sent one `changed` once its queue empties.
- `app/core/changes.py`: `valid`, `parse` (`^[a-z][a-z0-9_]{0,39}$`, at most 32
  per page) and a `Notifier` with `tell`, `tell_everyone`,
  `tell_everyone_from_thread` (through the loop main gives it), `join` and
  `close`.
- `GET /api/changes?topics=a,b` (`app/routes/changes.py`), browser session
  only, `400 bad_topics` for a bad list; `security.still_signed_in` is its
  re-check. Registered in `app/routes/__init__.py`.
- `app/main.py`: `CHANGES_LIMIT = 256`; `app.state.changes`; the lifespan sets
  `notifier.loop` (the `loop = asyncio.get_running_loop()` line loses its
  `# feature:logs|webhooks`, since it is always needed now) and closes the
  notifier; `stop_waiting` closes it before the log hubs.
  `registry.on_change` tells `jobs` to every scope, in a `feature:jobs` block.
- `jobs.Registry.on_change`, called after a run's start and finish are saved.
- `static/js/changes.js`, loaded after `fresh.js` in `index.html`;
  `Changes.init()` in app.js right after `Live.init( me )`; `Api.changesPath`.
  `jobs.js` drops `refreshMs`, `timer` and its `nav` listener for
  `Changes.watch( "jobs" , { screen: "jobs" , refresh } )`.
- `route_support.asgi_request` takes an optional `query`.
- An app with its own polling screen can move it over the same way: see Live
  updates in `references/architecture.md`. Leave the app's own screens alone
  unless the user asks.
- **Test:** `test_changes`, `test_sse` and `test_jobs` pass. On the Jobs screen,
  start a job from another tab: the row goes to running and back without a
  reload.

## After 6111608

Fixes only; the contract stays 4.

**Fix: docker/run.sh and the test of the control portal know the instances layout.**
Marks: `holds databases`, `feature:two_factor` on the `/reset-two-factor` line
Files: `docker/run.sh`, `scripts/login.sh`, `app/tests/test_control_portal.py`

- In `docker/run.sh` the data dir is this app's if it has `control.db`, `app.db`
  or the marker; a missing `secret.key` is refused if `control.db`, `app.db` or an
  `instances/` directory exists, so a moved data dir no longer gets a new key.
  The help text and the "Existing databases" line name `control.db` and
  `instances/`. `scripts/login.sh` prints the same.
- `app/tests/test_control_portal.py`: the `"/reset-two-factor": {},` line gets a
  trailing `# feature:two_factor`, so apps without two-factor pass the test.

**Fix: a missing secret.key is refused when only control.db or instances/ exist.**
Marks: `find_data`
Files: `app/core/config.py`, `app/core/config_secret.py`, `app/core/config_command.py`, `app/tests/test_config_secret.py`

- `app/core/config.py`: `CONTROL_FILE_NAME`, `INSTANCES_DIR_NAME` and `find_data(app_dir, database_path)`,
  which returns the legacy `app.db`, `control.db`, or a non-empty `instances/`, else None.
  `resolve_secret` (config_secret.py) refuses to create a key when `find_data` finds something, and
  the error names it; `database_exists` in config_command.py (read by `scripts/run.sh`) uses it too.
  Before, both looked only at the top-level `app.db`, so after instances a missing `secret.key`
  made the server write a key that cannot read `control.db`. New test:
  `test_control_db_alone_stops_a_new_key`.

## After 044fdd9

Fixes only; the contract stays 4.

**Fix: the ProjectPortal card is reachable in control.**
Marks: `Account screen, not the all-keys view`
Files: `static/index.html`, `static/js/portal.js`

- The card (`id="portal-card"`) sat in the all-keys view, which app.js hides
  in control, so the owner could not use Connect there and had to run
  `manage portal-connect --instance c`. Move the whole `<section
  id="portal-card">` block, unchanged, out of `data-view="all-keys"` to the
  end of the Account screen, just before its closing `<!-- <<< feature:api_keys -->`
  (after the `api-keys-panel` card). portal.js still shows it to the owner
  only; nothing else changes, and inside an instance it works as before.
- Update the card's comment and portal.js's header comment ("on the Account
  screen").

**Fix: a two_factor_needed refusal says to switch two_factor on first.**
Marks: `two_factor_off_hint`
Files: `static/index.html`, `static/js/portal.js`, `app/routes/helpers.py`, `app/routes/portal.py`, `app/routes/owner_instances.py`, `app/tests/test_owner_instances.py`

- With `auth.two_factor` off the two-factor panel is hidden, yet
  `instances.owner_two_factor_required` still refuses Connect in control and
  a second instance. Both refusals now append `two_factor_off_hint(request)` (in `app/routes/helpers.py`, inside `feature:two_factor`), which adds
  "; two-factor sign-in is off on this server, so switch two_factor on in
  Settings first" when two-factor is off, and nothing when it is on. Code
  and status are unchanged.
- Test: `pytest app/tests/test_owner_instances.py`.

## After 0c7946d

These land in every app that has `instances` (every app on contract v4). The
contract stays 4: `instance_admin_sign_in` is a new capability, which the
portal turns on only when it is listed. Run `scripts/api_docs.sh` after (two
routes change who may call them), and the tests named below.

**`instance_admin_sign_in`: the control-made portal account reissues instance admins' links.**
Marks: `"instance_admin_sign_in"`, `connect_portal_from_control`, `made_by_control`, `control_portal_signs_in_tx`
Files: `app/models/users.py`, `app/models/portal.py`, `app/models/login_tokens.py`, `app/routes/owner_instances.py`, `app/routes/account.py`, `app/tests/test_control_portal.py` (new), `app/tests/test_instance_ladder.py`, `app/tests/test_portal_contract.py`, `app/tests/test_portal_conformance.py`, `scripts/contract_check.sh`

- Spec INST-26, INST-33. When a control key creates an instance, the portal
  gets `portal_key` for a service account made inside it. Until now only the
  seat acted on an `instance_admin`, so the portal could not make a second
  login link for a group's admin, and Open failed after the first time.
- `User.made_by_control` (record key `made_by_control`) marks that account.
  It is set only by `portal.connect_portal_from_control`, which
  `portal_key_in` now calls in place of `connect_portal(store, None, ...)`.
  Accounts made by Connect are unchanged.
- The ladder gains one step, in `login_tokens.issue_login_link` only
  (`control_portal_signs_in_tx`): when `may_act_on_id_tx` raises
  `OwnerRequiredError` for an `instance_admin` target, an enabled
  `made_by_control` service account may still have the link. Nothing else on
  an instance admin changes: `/role`, `/expiry`, `/disabled`,
  `/revoke-access`, `/reset-two-factor`, `/delete`, `/rename` and the rest
  still answer `403` `owner_required`, and a Connect-made service account, an
  admin or another instance admin still gets `403` `owner_required` on
  `reissue-login`. The audit entry is the usual "login link reissued" with
  its actor fields.
- `/api/me` lists `instance_admin_sign_in` while API keys are on
  (`capabilities` in account.py, after `instances`).
- `scripts/contract_check.sh` prints a PASS line for it, or a WARN when
  `instances` is listed without it.
- Tests: `test_the_control_made_portal_reissues_instance_admin_links`,
  `test_the_control_made_portal_on_the_ladder`, the capability check in
  `test_portal_contract.py`, `test_the_portals_key_passes`.

**`owner_sign_in` is on for the control-made portal account.**
Marks: `connect_portal_from_control`
Files: `app/models/portal.py`, `app/routes/owner_instances.py`, `app/tests/test_control_portal.py`

- `connect_portal_from_control` starts the account with `signs_in_owner` on.
  A control key is the owner's own delegation, so the portal may sign the
  owner, as the seat, into an instance it made. Connect keeps today's default
  (off until the owner switches it on).
- Test: `test_the_control_made_portal_signs_the_owner_in`.

**A control key renames instances and appoints their instance admins.**
Marks: `"Renames an instance. For the owner's session in control`
Files: `app/routes/owner_instances.py`, `app/tests/test_owner_instances.py`, `app/tests/test_control_portal.py`, `config/api.json`, `config/api.md`

- `POST /api/owner/instances/{iid}/rename` and
  `POST /api/owner/instances/{iid}/admins` now take
  `RequireOwnerOrControlKey` (role `ADMIN`), like listing and creating. The
  portal renames an app instance it moved to another group, and appoints that
  group's admin. A service account is never appointed (`403`
  `service_account`), so the key cannot raise its own portal account. The
  other Instances routes still answer a control key `404`.
- Tests: `test_a_control_key_renames_and_appoints`,
  `test_a_control_key_lists_creates_renames_and_appoints_only` (renamed from
  `test_a_control_key_lists_and_creates_instances_only`).

**A 503 `instance_offline` reaches the caller as a 503, not a 500.**
Marks: `UNAVAILABLE_RETRY_SECONDS`
Files: `app/routes/helpers.py`, `app/tests/test_control_portal.py`

- `Refused.response` sent every status >= 500 through `server_error`, so the
  503 `acquire_instance` states while an instance is restored came out as the
  generic 500. A 5xx with a code now goes out as it is, and a 503 gets
  `Retry-After: 30`. A 5xx without a code is still a 500 whose cause goes to
  the log.
- Test: `test_an_offline_instance_answers_503_to_control`.

**`test_the_spec_says_who_may_call_each_route` calls the control-key routes with a control key.**
Marks: `takes only a control key`
Files: `app/tests/test_mcp_parity.py`

- The walk skipped `/api/owner/instances`, because the owner's own admin key
  is turned away there (INST-33: only a control key may call it). It now
  makes a control key and calls every key route under
  `/api/owner/instances` with it, and checks that the owner's own key gets
  the 404 there. An app that exempted that path in the walk drops the
  exemption.

## After 85a9128

**Upgrade `instances`: isolated tenants, each with its own database, files and log.**
Marks: `move_legacy`, `control_allowed`, `instances_migrate`
Files: `app/core/instances.py`, `app/core/instances_migrate.py`, `app/core/instance_export.py`, `app/core/restore_instance.py`, `app/routes/owner_instances.py`, `app/tests/test_instance_admin.py`, `app/tests/test_instance_ladder.py`, `app/tests/test_instances.py`, `app/tests/test_instances_isolation.py`, `app/tests/test_owner_instances.py`, `app/tests/test_restore_instance.py`

Spec INST-1..41 (`webserver-spec/spec/14-instances.md`). One server now hosts
several instances of the app. Each is a closed world, and above them sits the
container's one owner. A server with one instance looks and behaves as it did.
The portal contract goes from 3 to 4. Take it whole: it cannot be left out,
because every later template change reads the database through the request.
This is the largest change to an app's data and code the skill has made.
**Back up first** (`manage backup`, and copy the whole app directory), because
the move of the data below is one-way. Run `scripts/api_docs.sh` (it rewrites `config/api.json`, `mcp.json`, `api.md` and `mcp.md`)
after (new routes, new error codes, new fields on `/api/me`), and the app's
tests.

**What changes on disk and on the wire:**

- **Layout.** `<app dir>/app.db` and `<app dir>/storage/` move into
  `<app dir>/instances/<iid>/` (`app.db`, `storage/`, `logs/`). `<iid>` is 12
  base64url characters. A new `<app dir>/control.db` holds the owner, the
  registry of instances and the control service accounts; `config.yaml`,
  `secret.key`, `backups/` and `language.yaml` stay where they were. The
  `logs/` already in the app dir becomes the control log.
- **Keys.** Each instance seals its records, file keys, two-factor secrets and
  webhook secrets under its own root key, derived from `secret.key`. A record
  copied between instances fails to open. `secret.key` does not change.
- **Credentials.** Every new login link, session, API key and invite link has
  three parts, `<scope>.<id>.<secret>` (`/login/<scope>.<id>.<secret>`,
  `/join/<iid>.<id>.<secret>`, and the same in the session cookie). The scope is
  an `iid`, or `c` for control. There is no `Instance:` header: the credential
  alone chooses the scope, and a control credential never acts inside an
  instance. An unknown scope, an archived instance and a wrong secret all answer
  exactly like any other failed sign-in.
- **`/api/me`** gains `scope`, `instance` (`{id, name?}`) and the capability
  `instances`; `role` may be `instance_admin` and `kind` may be `owner`;
  `contract` is 4 (`app/routes/account.py` `PORTAL_CONTRACT`).
- **Sign-in.** `/i/<scope>` serves the sign-in page and sets the
  `instance_hint` cookie; `/i/c` is the owner's own. Usernames are unique per
  scope.
- **Roles.** `instance_admin` (rank 4) is new: appointed only by the owner,
  and it acts on `admin` and below inside one instance. Each instance has an
  owner seat, a user of `kind: "owner"` that stands for the owner in it.
- **Owner routes.** `/api/owner/instances*`, `/api/owner/storage` and
  `/api/owner/control` are new, with the owner's Instances screen
  (`/owner/instances`). They answer 404 to anyone but the owner's own
  control session (or, for `/api/owner/control`, the seat's session), except
  that listing and creating instances also take a control key: a service
  account's admin key in control, which is how ProjectPortal holds one
  (INST-33).
- **New codes:** `instance_full` (409), `instance_quota` (413),
  `instance_offline` (503), `instance_purged` (410), `owner_seat` (409),
  `two_factor_needed` (403).
- **Config** (`app/core/config.py`, `defaults.yaml` and `config.example.yaml`): `instances.owner_two_factor_required` (true),
  `instances.purge_after_days` (30), `instances.max_open` (64),
  `instances.default_max_accounts`, `instances.default_storage_bytes`,
  `instances.default_requests_per_minute` (each 0, no limit). Take them whole.
  The app's own `config.yaml` is not touched.
- **Manage:** `list-instances`, `migrate-instances [--dry-run]`,
  `restore-instance --from <file> --yes [--instance <iid>] [--key-file <old
  secret.key>]`, and `--instance <iid|c>` on the commands that act on
  accounts. `bootstrap-admin` and `transfer-owner` act on the owner in control.
  Python has no control socket: `manage restore-instance` works on the files itself, with the instance's `instances/<iid>/instance.lock` taken exclusive for the swap. A refusal is exit status 1 with the reason, where Go answers 409.
- **Backups** hold `control.db` and every instance directory, with the list of
  `iid`s in the manifest. An instance export (`.tar.gz`, from the Instances
  screen) holds one instance's `app.db` and `storage/`.

**How the move happens.** The first start of the upgraded app, before it
serves, finds an `app.db` with no `control.db` beside it and moves the data
(INST-40). It is automatic and one-way:

1. `app.db` is copied to `app.db.before-instances-<UTC stamp>`, and kept. This
   is the way back: stop the new build, put the old code back, and restore
   that copy (and `storage/`) from the backup taken above.
2. A new `iid` is made, and `app.db` and `storage/` move into
   `instances/<iid>/`, called "Default".
3. Every record and sealed field is re-sealed under the instance's keys. File
   bytes are not rewritten, only their per-file keys.
4. `control.db` is made. The owner's display name, username, password,
   two-factor secret and recovery codes move into it.
5. The owner's old account in the instance becomes its owner seat: same id,
   sessions and keys, so the owner's data, browser and scripts keep working.
   The seat has no password, PIN or two-factor.
6. Every other account keeps its role. Nobody becomes `instance_admin`.
7. `meta.legacy_instance` is set to the new `iid` and `meta.legacy_credentials`
   to true.

A step that fails stops the server with the reason and leaves the copy in
place; a move cut short resumes at the next start. To see the plan first, with
the server stopped, run `scripts/run.sh manage migrate-instances --dry-run`: it prints what it would do and changes
nothing. `manage migrate-instances` does the real move on demand.

**Legacy credentials.** Two-part credentials, which every link, key, session
and invite link made before the move still is, keep working in the moved
instance only, for as long as `legacy_credentials` is on. That includes
ProjectPortal's existing connection, which keeps working inside the moved
instance. The owner sees how many were used in the last 30 days on the
Instances screen, and ends them there. It cannot be turned back on. New
credentials are three-part.

**App checklist.** Template code is done; the app's own code is not. Work
through each item, and search the app's code for every one:

- **Every handler gets its store from the request:** `get_store( request )` (`app/routes/helpers.py`), never
  `app.state.store`, a module-level `Store`, or any other handle held outside the request. `get_store` raises a 500 on a request bound to no database, logged, and never falls back to another one. A public route that takes a credential in its body (sign-in, join) calls `security.bind` before it reads anything. Search for each place the app opens or keeps a
  store: models, helpers, jobs, startup code and tests. A function that
  reads or writes records takes the `Store` as an argument.
- **Jobs take the store they are given.** Template housekeeping runs once for
  control.db and once for each active instance: `per_scope( manager , job )` (`app/core/housekeeping.py`). An app job that
  touches app data registers the same way, so it runs once per instance, and
  one instance failing or panicking does not stop the others. A job that must
  run once for the whole container (not per instance) takes no instance data.
- **In-memory state is keyed by scope.** Caches, live-update hubs, websocket
  or SSE rooms, and guess limiters that hold instance data are keyed by the
  scope (`iid`), or they leak data between instances. Per-IP rate limits stay
  container-wide.
- **App-specific owner-only routes are sorted into three kinds** (INST-28 and
  INST-29):
  - Owner-only, in control or as the seat: anything that reaches outside one
    instance: `config.yaml`, backups and restore, webhooks, the portal
    connection, disk-wide figures, other instances' logs. Use
    the owner check (`is_owner( request )`, `app/core/security.py`); an `instance_admin` gets the 404 an unknown route gets.
  - Owner or `instance_admin`, inside one instance: acting on admins, per-account
    password access, letting a key mint keys, invite link settings, theme
    defaults, this instance's own log. Use `is_instance_admin( request )`, which also lets the
    owner's session through.
  - Ordinary admin: everything else the app's admins already did.
  Control scope reaches only the routes `security.control_allowed( method , path )` lists: an app route is
  unreachable from control until it is added there, which is the right
  default for anything that reads app data.
- **App files go under the instance's storage:** `store.storage_dir` (and `store.files_dir`), not a path built
  from the app directory. Anything the app reads directly from `cfg.database_path`, `cfg.storage_dir`, `config.STORAGE_DIR_NAME`,
  `app.db` or `storage/` (exports, generated files, scripts, cron jobs,
  docker volume scripts, backup tooling) is now looking at the wrong place.
  Those paths belong to control or to no instance.
- **Anything outside the server that touches the data:** scripts that open
  `app.db`, restore scripts, the app's own documentation and `scripts/` follow
  the layout above.
- **Role checks:** any code that compares a role to `admin`, or tests "is the
  owner", must also expect `instance_admin` (above `admin`) and the owner
  seat. A key never carries `instance_admin`: the highest role a key names is
  `admin`.
- **The app's own tests** build their fixtures through the template's helpers,
  which now create an instance; a test that opens a database by path must open
  the instance's.

**Test:**

1. The app's own tests, and its test suite. Every route test now runs with a bound
   store.
2. The isolation walk: `python -m unittest app.tests.test_instances_isolation`. It makes instances A and B, plants a canary in
   every kind of record in B, walks every route in `api.json` and tool in
   `mcp.json` with each of A's credentials and every id, and fails if any
   answer holds a B canary. New app routes are covered by it automatically,
   so a handler that reaches past the request's store shows up here.
3. `scripts/contract_check.sh <url>` (key on stdin) reports contract 4.
4. On a copy of the real data: `scripts/run.sh manage migrate-instances --dry-run`, then start the app once. The old keys,
   links and browser sessions still work in the moved instance, and the owner
   signs in to control and enters it from the Instances screen. Check the app's own screens in the moved instance, and again as a
   second instance made from the Instances screen, which must show none of the
   first's data.

## After 7cd4dfa

**Upgrade `agent-keys`: an agent on MCP mints a short-lived API key for itself.**
Needs: `api_keys`.
Marks: `mint_self_agent_key`, `status_agent`
Files: `app/tests/test_agent_keys.py`

Spec KEY-31..35, MCP-18. An MCP client holds its key out of the agent's sight, so
the agent can only make one tool call at a time. Now it can ask for an API key
of its own, an hour by default, and call the HTTP API from a script or VM for
bulk work or a route with no tool. Take it whole. Run
`scripts/api_docs.sh` after (two new routes, a new tool, a new key field).

- **Model** (`app/models/api_keys.py`): `APIKey.agent_key` (stored, read with a
  `False` default); `AGENT_KEY_MAX_PER_PARENT` (5),
  `AGENT_KEY_DEFAULT_TTL_SECONDS` (1h), `AGENT_KEY_MAX_TTL_SECONDS` (24h);
  `AgentKeyMintsError`, `AgentKeyLimitError`; `mint_agent_key( store , parent ,
  name , role , ttl_seconds )`; `issue_api_key` takes `agent=False` and calls the
  new `agent_key_allowed_tx` inside its transaction. An agent key records the
  calling key as `minted_by_key`, so revoking that key revokes it and it never
  outlives it; it never gets `may_sign_in` or `may_mint_keys`.
- **Routes** (`app/routes/api_keys.py`): `POST /api/keys/self/mint` (KEY_ONLY,
  tool `mint_api_key`, `mint_self_agent_key`, reply `AgentKey`: the key and
  credential plus `base_url`, `api_doc_url`, `revoke_url`, `usage`) and
  `POST /api/keys/self/revoke` (KEY_ONLY, http only, `revoke_self`). An agent key
  asking for another gets 403 `key_minting_off`; a role above the calling key's
  is 400 with `field: "role"`. The `APIKey` reply gains `agent_key`.
- **Viewers** (`app/core/security.py`, `VIEW_ONLY_ALLOWED`): both routes are let
  through.
- **MCP instructions**: `Server( registry , instructions )`
  (`app/mcp/protocol.py`), passed from `app/routes/mcp_manifest.py`;
  `instructions( request )` lives in `app/routes/mcp_tools.py`. `initialize`
  answers `instructions` pointing the agent at `mint_api_key`, `/api/api.md`
  and `/api/keys/self/revoke`.
- **Key list UI** (`static/js/keys.js` `statusCell`, `config/language.yaml`
  `api_keys.status_agent`, `api_keys.agent_minted_by`): an "agent key" badge and
  "made through MCP by key ...".
- **Tests**: `app/tests/test_agent_keys.py` (new); `test_mcp_parity.py`'s route
  walk skips `/api/keys/self/revoke`, which would revoke the key it walks with.

## After ad1a6f8

Fixes only, so Python matches Go where the two had drifted. No new route,
screen, setting or button, no config, no migration.

- **A key's stored role that is not admin, user or viewer acts as `viewer`**
  (it acted as `user`). `users.lower_role` falls to viewer for an unknown role,
  and `api_keys.narrow_role` no longer substitutes `user` first.
- **Maintenance is checked before the viewer guard** (`app/main.py`): a
  viewer's write during maintenance gets the 503, not the 403. The 503 JSON
  body now carries `"code": "maintenance"`, which joins `ERROR_CODES`
  (`app/core/error_codes.py`), `ErrorReply.code` and `MaintenanceReply` in
  `app/apidocs/__init__.py`, and the skill's list of codes.
- **Five more security headers** in `PLAIN_HEADERS` (so on every response):
  `x-xss-protection: 0`, `cross-origin-embedder-policy: require-corp`,
  `origin-agent-cluster: ?1`, `x-download-options: noopen`,
  `x-permitted-cross-domain-policies: none`. An app whose own pages load
  another origin's images or scripts without CORS or CORP headers needs a
  look at `cross-origin-embedder-policy`.
- **Revoking or deleting a key clears `may_sign_in` and `may_mint_keys` on the
  keys it minted, and revokes minted keys that were deleted** (`revoke_minted_tx`
  in `app/models/api_keys.py`), as Go's `revokeKeysMintedByTx` does.
- **`POST /api/logs/events` answers 400 `malformed request body`** when an event
  does not decode as Go's `uiEvent` (text where text goes, a list of text for
  `fields`, objects for `detail` and `client`), instead of skipping it
  (`decodes_as_events` in `app/routes/logs.py`).
- **MCP: a failure outside a tool call is a JSON-RPC `-32603` `internal error`**
  (`INTERNAL_ERROR` in `app/mcp/protocol.py`), detail in the log. A tool that
  raises is still a tool result with `isError`. The id and params checks stay.
- **`/api/me` capabilities end `admin_sessions, owner_sign_in, user_theme`**
  (`capabilities` in `app/routes/account.py`), the order Go lists them in.
- **A job whose `last_started` is in the future counts as due** (`Registry.run_due`
  in `app/core/jobs.py`).
- **Job notes in Go's words** (`app/core/housekeeping.py`): `purge` is
  `expired N accounts, removed N sessions, N login links, N keys, N invite links,
  N challenges, N webhook rows` (a part for each feature the app has, zeros
  included), and `backup` is `wrote <file>, removed N old`.
- **`/metrics` text matches Go's** (`app/core/metrics.py`): the HELP lines, the
  job gauges as whole seconds, and `_sum` and `app_uptime_seconds` written as
  Go's `%g` (`go_float`).
- **Webhooks: receivers dedupe on the payload's `id`.** A resend is a new delivery
  with a new `X-Webhook-Delivery` and the same payload `id`; the comment in
  `app/core/webhooks.py` and `references/architecture.md` said the opposite.
- **Route docs:** `GET /api/account/storage` no longer says 0 is no quota
  (`files.quota_bytes_per_user` must be above 0), and `GET /api/files` says it lists
  ready files only.
- **`docker/Dockerfile` also copies `config/api.md` (`openapi`) and
  `config/mcp.json` and `config/mcp.md` (`mcp`)**, which `app/core/assets.py`
  reads. The trailing `# feature:x` marker on a COPY line is removed by
  `prune.py` from every scaffolded Dockerfile, kept or not, so it never reaches
  Docker.
- **Turning sign-in on for a service account's key answers 403 `service_account`**
  (it was a 500): `set_my_key_sign_in` in `app/routes/api_keys.py`.
- **A viewer may call `POST /api/bulk/account/sessions/revoke`**, as it may end a
  single session (`VIEW_ONLY_ALLOWED` in `app/core/security.py`).
- **`manage`'s help lists `admin|user|viewer`** for `--role` on `create-login` and
  `create-key`. `set-disabled` keeps `--enable` to re-enable.
- `references/architecture.md` said files have no MCP tools; every file route has
  one except the chunk upload.
- Touches also `config/api.json`, `config/api.md`, `config/mcp.json` and
  `config/mcp.md` (regenerate with `scripts/api_docs.sh`).

**Test:** a viewer's write in `full` maintenance, a revoked parent key's minted
children, `/metrics`, `/api/me`, and the Webhooks screen's Resend.

**`static/` and `config/language.yaml` are now identical to go-webserver's** (fixes, taken with the frontend):
- The viewer UI is Go's: a `view-only-banner` above the screens (`app.view_only_badge`, `app.view_only_body`), the plain `display-name-text` in place of the rename form, and `data-write` on the Appearance and Shortcuts links. The sidebar `view-only-badge` and `nav.view_only` are gone; `App.showViewOnly` replaces the inline view-only code in `app.js`, and `style.css` takes Go's `[data-view-only] [data-write]` rule.
- A viewer's own file names are plain text (`files.js`). An invite link whose people join as viewers says so (`invite_links.viewer_note`).
- The Role picker lists user, viewer, admin with `admin.role_picker_label` and `admin.make_viewer_confirm`; the expiry note is `admin.expires_note`. `admin.role_select_label`, `admin.role_confirm`, `admin.expires_line` and `invite_links.role_user` / `role_viewer` are removed; an invite's role options use `admin.role_user` and `admin.role_viewer`.
- `api.js` gains `setUserExpiry`. The `index.html` navigation comment, `portal.js`, `settings.js` and `vendor/README.md` are reworded to match.
- `language.yaml` differs from go-webserver's only in `settings.apply_scripts_help` (no `scripts/build.sh` here).

## After bf763ee

**Upgrade `brand`: every app gets its own monogram icon and accent color, and a choice of two looks (`app.look`: style1 or style2).**
Marks: `app/core/brand.py`, `/js/brand.js`, `--app-radius`, `app-brand-mark`
- New `app/core/brand.py` (colors, initials, the icon drawn in plain Python,
  PNG and ICO writers), `app/core/brand_glyphs.py` (Go Bold's outlines of
  A-Z and 0-9, generated), `app/routes/brand.py` and `app/tests/test_brand.py`.
  The routes serve `/icon.svg`, `/favicon.ico`, `/icon-192.png`,
  `/icon-512.png`, `/apple-touch-icon.png`, `/site.webmanifest` and
  `/js/brand.js`, made from `app.name`, `app.accent` and `app.initials` (or a
  square `static/icon.png`), `private, no-cache` with an ETag. `build_routes`
  adds them just before `/api/{rest:path}` and the static catch-all. No new
  dependency.
- `static/favicon.ico` is deleted: the route answers it. An app with its own
  icon (a changed `favicon.ico`, a `static/favicon.svg`, `static/icon-512.png`,
  `misc/icon/icon.svg` and the like) must get a square 512px `static/icon.png`
  made from it, or the monogram replaces it. webserver-upgrade's `prepare`
  stages one (see "Keep the app's own icon" in its SKILL.md).
- Config: `app.accent` and `app.initials` (`[live]`, empty by default) and
  `app.look` (`[live]`, `style1` or `style2`, default `style1`) in
  `AppSection`, `Config`, `config_live`, `validate()`, `defaults.yaml` and
  `config.example.yaml`; `tests/support.py` gets sample values and
  `test_yaml_edit.py` a `comment_start` that ignores a `#` inside quotes.
- `apidocs/generate.py` leaves `brand.PATHS` out of the API docs;
  `test_no_store.py` skips them in the no-store sweep and checks they
  revalidate (its static-file check now uses the vendored font).
- Every page's `<head>` (index.html, docs.html, `core/error_page.py`): the four
  icon and manifest links, and `/js/brand.js` before `theme.js`. The navbar
  brand, the docs title and the error page show `/icon.svg` (`.app-brand`,
  `.app-brand-mark`). The error page's and docs pages' tab titles follow
  `nav.page_title`.
- `theme.js`: a new built-in theme, Mono (`id: "mono"`, `since: 4`, right
  after Default, inside the appearance block), takes `Brand.accent`,
  `Brand.second` and `Brand.second_dark`; it is left out when `brand.js` did
  not load. Default keeps its blue and teal. `language.yaml` gets
  `theme.preset_mono`. `scripts/check_themes.js` takes an optional JSON list
  of brands and checks each one's Mono.
- `style.css`: shape, depth, space and motion tokens (`--app-space-*`,
  `--app-radius*`, `--app-shadow*`, `--app-duration`, `--app-ease`) mapped onto
  Bootstrap's radius and shadow variables, and the style1 look (floating
  cards, rounder dialogs, menus, alerts, toasts and pill badges, eased
  transitions, pressed buttons, `.app-lift`), with `[data-look="style2"]`
  rules for the style2 look (smaller corners, grey shadows, no press or lift).
  `docs.css` gains `.app-brand-mark`.
- Docs: new `references/ui.md`; SKILL.md, frontend.md and architecture.md
  point at it.

## After 0c98e8d

**Upgrade `owner-sign-in`: the owner lets ProjectPortal's account sign them in
(portal contract capability `owner_sign_in`).**
Needs: `portal-account`.
Marks: `"owner_sign_in"`, `signs_in_owner`, `issue_owner_link`, `portal-owner-sign-in`
- Opt-in, and only the owner switches it on. The portal's service account may
  then make a one-time, 15-minute login link for the owner, so Join and Open
  in ProjectPortal sign the owner in as themselves. go-webserver has the same.
- User.signs_in_owner (service accounts only; older records read as off, so
  no data migration). `portal.set_signs_in_owner` (owner only,
  `OwnerRequiredError`; `NotServiceError` for a person) and
  `portal.issue_owner_link` (`OwnerSignInOffError` until switched on). The
  link is minted with the calling key's lineage (`actor.lineage_key`), so
  revoking the key voids it, and two-factor sign-in still asks for a code.
- Routes (app/routes/portal.py):
  - `POST /api/owner/portal/owner-sign-in` with user_id and on, owner session only.
  - `POST /api/portal/owner-login-link`, API key only, admin, service accounts
    only; 403 `forbidden` until switched on; answers the usual login-link reply
    plus `user_id` (the owner's id). It has an `mcp_http` reason, no MCP tool.
  - `POST /api/owner/portal/connect` takes an optional `owner_sign_in` bool.
  - `GET /api/owner/portal` rows gain `signs_in_owner`.
- `/api/me` lists `owner_sign_in` while API keys are on. The contract stays 3.
- UI: a switch on the Connect form (checked by default) and one per account in
  the card's status list (`portal.js`, `index.html`), with portal.owner_sign_in_*
  keys in `config/language.yaml` and a reworded `portal.description`.
- Touches: `app/models/users.py`, `app/models/portal.py`,
  app/routes/portal.py, app/routes/account.py, static/js/portal.js,
  `static/index.html`, `config/language.yaml`, `config/api.json`,
  `config/api.md`, `config/mcp.json`, `config/mcp.md`, and the tests
  `test_the_portal_signs_the_owner_in_only_once_allowed` and
  `test_switching_the_portal_off_stops_it_signing_the_owner_in`
  (test_portal_account.py).

## After 1337779

**Upgrade `user-theme`: ProjectPortal puts a person's shared theme on their account.**
Needs: `appearance`.
Marks: `"user_theme"`, `admin_set_user_theme`, `"change the theme of"`

- `POST /api/admin/users/{user_id}/theme`, body `{"theme": Theme}`, answers
  `{"ok": true, "theme_id": "..."}`. Admin key or admin session, with the
  ladder. It is a contract route, and `/api/me` lists `user_theme` while the
  `appearance` feature is in. The contract stays 3.
- It starts from the list the account sees (its own, else the admin's
  defaults, else the built-in themes), replaces the theme with the same id or
  adds it at the end (400 at 40), saves that as the account's own list, and
  makes it the pick. Audit-logged as "gave an account a theme".
- An account that followed the built-in themes gets the one theme with
  `themes_builtins: -1`. `theme.js` needs no change: `withNewBuiltIns` adds
  every built-in theme to a list that has seen fewer than all of them, and -1
  is fewer than the first ones (0). Callers of `POST /api/account/themes`
  still cannot send -1.
- `themes.set_user_theme_as` (with `ThemesFullError`, `THEME_BUILTINS_NONE`,
  `_defaults_seen_tx`) runs in one transaction behind `users.may_act_on_tx`;
  `set_user_theme` in `app/routes/themes.py` maps refusals through
  `act_on_refusals("change the theme of")`. `app/models/themes.py` now imports
  `may_act_on_tx` from `app.models.users`.
- `test_portal_conformance.py` gains the route (`# feature:appearance`).
- Touches: `app/models/themes.py`, `app/routes/themes.py`,
  `app/routes/account.py`, `config/api.json`, `config/api.md`,
  `config/mcp.json`, `config/mcp.md`, and the tests
  `test_an_admin_gives_an_account_a_theme` (test_theme_routes.py) and
  `test_portal_conformance.py`.

## After 608cadf

**Security fixes from the fifth review (2026-11-22, ProjectPortal + TodoBoard):
K1 to K5. Take them as one update.** Every item is a fix, and go-webserver has
the same five. Each one closes a way for an API key to leave behind access
that outlives revoking it or letting it expire. Run the app's tests after, then
check by eye the Users screen's "reissue" on your own row and the API keys card.

- **K1: a key reissuing its own account's login link follows the
  `/api/account/login-link` rules.**
  - Was: `reissue_login` with `user_id` set to the caller's own account got
    round `may_sign_in` and the once/15-minute cap, so an admin key got an
    unlimited link that never expires.
  - Now: those rules live in `key_login_link_options` (`app/routes/admin.py`),
    which `create_my_login_link` (`account.py`) shares. A browser session
    reissuing its own link is unchanged.
- **K2: whatever a key-born session makes answers to the key.**
  - Was: a session opened by a key's login link (`minted_by_key`) could make
    keys and links that survived revoking the key.
  - `Actor.lineage_key` (`app/core/security.py`) is the calling key, or the
    key behind the session. `Actor.key_born` says whether the session came
    from a key's link.
  - These record `lineage_key` as `minted_by_key`:
    - `link_options`
    - the four invite-link calls
    - minting keys
    - creating your own key and creating a key for a user. Both go through
      `issue_api_key_for(store, actor_id, lineage_key, user_id, ...)`, which
      has a new parameter.
  - `refuse_key_born` (`app/routes/helpers.py`) answers 403 `session_only`
    from a key-born session for:
    - setting a password or PIN
    - two-factor start, confirm and disable
    - `rotate_my_key`
  - Rotating its own key keeps `key_id`.
- **K3: a key's expiry ends the sessions its links opened.**
  - `load_session` (`app/models/sessions.py`) refuses a session once its
    `minted_by_key` key is no longer live (`key_born_session_dead`).
  - Before, only revoking the key did this.
- **K4: a minted key cannot outlive its parent.**
  - `cap_at_parent_tx` (`app/models/api_keys.py`) brings a key's `expires_at`
    forward to its parent's, at issue time and in `set_api_key_expiry`.
  - If the parent is gone or dead, it raises `ParentKeyDeadError`: 403 on the
    issuing routes, 400 on the expiry routes.
- **K5: nobody sets their own account expiry.**
  - `ExpirySelfError` (`app/models/credentials.py`) is answered with 403, and
    the route description says so.
  - Was: an admin could clear the expiry the owner gave them.
  - `test_portal_contract` now expects 403 there.
- **Afterwards:** regenerate the API docs.
- **Tests:** `app/tests/test_key_lineage.py` (new). They are security tests, so
  `prune.py` keeps them in apps stamped `tests: false` too.

## After 917bdb0

**Upgrade `admin-sessions`: ProjectPortal reads an account's signed-in devices.**
Needs: `sessions`, `portal-account`.
Marks: `"admin_sessions"`, `"see the sessions of"`, `shows_ip`, `seesSessions`
- Phase 3b of the portal plan: person -> accounts -> sessions across apps.
  `GET /api/admin/users/{user_id}/sessions` (already in the template) is now a
  contract route, and `/api/me` lists `admin_sessions` while the `sessions`
  feature is in. The contract stays 3.
- `_target_of` takes the calling user and goes through `users.may_act_on`
  (`act_on_refusals("see the sessions of")`): the owner's answers
  `owner_protected`, another admin's `owner_required` unless the owner asks.
  Before, any admin read another admin's. The revoke route shares it, and keeps
  the same answers.
- Addresses (`ip`) go to the owner and to service accounts (`is_service`), so
  the portal can match people by them. Other admins still get none, and
  `ip_name` stays the owner's.
- `static/js/app.js`: the Devices button follows the ladder (`seesSessions`).
- `test_portal_conformance.py` gains the route (`# feature:sessions`), and
  `contract_check.sh` GETs the first non-admin account's devices when the
  capability is listed: a PASS line for the devices, or a WARN when they come
  back without addresses.
- Touches: `app/routes/sessions.py`, `app/routes/account.py`, `static/js/app.js`,
  `scripts/contract_check.sh`, `config/api.json`, `config/api.md`,
  `config/mcp.json`, `config/mcp.md`, and the tests
  `test_reading_follows_the_ladder` (test_sessions.py),
  `test_the_portal_reads_an_accounts_devices` (test_portal_account.py).

## After ea9f39c

**Portal contract v3: ProjectPortal works through an account of its own.**
The binding wire format is now SKILL.md's "Portal contract" (the same in both
webserver skills), and ProjectPortal's `CROSS_PROJECT.md` points there.
`PORTAL_CONTRACT` is 3. The fixes below land in every app. `portal-account`,
`key-rotation` and `actor-audit` are upgrades. A v2 portal ignores the new
fields.

**Account routes keep to the ladder: an account's key list too.**
Marks: `"list the keys of"`
Files: `app/routes/api_keys.py`, `app/tests/test_portal_contract.py`, `SKILL.md`

- `list_user_keys` refuses the owner's keys (`owner_protected`) and another
  admin's (`owner_required`) unless the owner asks. Any other admin could list
  them before.
- SKILL.md, Step 3: "Don't narrow account routes to the owner", after Rook.
  An app with an owner-only guard on an account route moves it to the ladder.
- Tests: `AnyAdminRunsAccounts`.

**`/api/me` says what this caller may do: `owner`, `kind`, and the key's grants.**
Marks: `MeKey`, `KIND_SERVICE`, `"key_grants"`
Files: `app/routes/account.py`, `app/models/users.py`, `app/routes/admin.py`, `app/apidocs/reflect.py`

- `owner` (same as `is_owner`) and `kind` always. For an API key, `key`:
  id, name, role, may_mint_keys, may_sign_in, expires_at (left out when it
  never expires). Capability `key_grants`.
- Plumbing: `User.kind` (`KIND_PERSON`/`KIND_SERVICE`, a record without one
  reads as a person), `is_service`. Users list rows add `kind`. The schema
  reflector keeps `x-feature` beside a `$ref` (`reflect.py`).
- Tests: `MeSaysWhatThisCallerMayDo`.

**Every 4xx carries a machine-readable `code`.**
Marks: `CODE_OWNER_PROTECTED`, `error_body`, `decode_field`, `"error_codes"`
Files: `app/core/error_codes.py` (new), `app/routes/helpers.py`, `app/apidocs/route.py`, `app/apidocs/__init__.py`, `app/core/security.py`, `app/core/middleware.py`, `app/routes/meta.py`, `app/mcp/protocol.py`, `app/routes/admin.py`, `app/routes/api_keys.py`, `app/routes/sessions.py`, `app/tests/test_error_codes.py` (new), tests that compare a whole error body, `config/api.json`, `config/api.md`

- `"error": "<sentence>"`, ` "code": "<code>"`, plus `field` on a 400 about one
  field. `Refused` takes `code=`. Without one, the code follows the status
  (`status_code`). The guards, the error handler and the request decoder send
  theirs through `error_body`.
- `error` text is unchanged: `forbidden` (code `not_admin`), `view_only`,
  `key_minting_off`.
- An app's own `Refused(403, ...)` for the owner rule adds
  `code=CODE_OWNER_PROTECTED` / `CODE_OWNER_REQUIRED`. Its own
  `JSONResponse("error": ...)` moves to `error_body`.
  `EveryRouteRefusesWithACode` finds what was missed. A test that compares a
  whole error body adds `code`.
- `ErrorReply` documents `code` (closed enum) and `field`. Capability
  `error_codes`, always on.
- Tests: `test_error_codes.py`.

**Contract conformance in every app, and against a live one.**
Marks: `contract_calls`, `contract_check.sh`
Files: `app/tests/test_portal_conformance.py` (new, keep it verbatim), `scripts/contract_check.sh` (new), `app/tests/test_mcp_parity.py`

- One table of contract routes, run with a portal admin key, a user key
  (`not_admin`), a viewer key (`view_only`), and on the owner and another admin
  (`owner_protected` / `owner_required`).
- `scripts/contract_check.sh <base_url>` takes the key on stdin, makes GET
  calls only, and prints a PASS, WARN or FAIL line for each part.
  `ContractCheck` runs it against the test app, served by uvicorn.

**`/api/me` says which template it came from: `skill`, `skill_commit`.**
Marks: `skill_origin`, `SKILL_COMMIT`
Files: `app/core/skill_origin.py` (new), `app/main.py`, `app/routes/account.py`, `docker/lib.sh`, `docker/Dockerfile`

- Read at start from `.skill-origin.yaml`'s `skill` and `commit`. The image
  has no such file, so `docker/lib.sh` passes them and the Dockerfile writes
  them into `app/build_info.py`. Both are left out when unknown.
- Tests: `MeSaysWhichTemplateItCameFrom`.

**Upgrade `portal-account`: ProjectPortal's own service account, Connect, and `manage portal-connect`.**
Needs: `api_keys`.
Marks: `connect_portal`, `portal-connect`, `"service_accounts"`, `ServiceAccountError`
Files: `app/models/portal.py`, `app/routes/portal.py`, `app/tests/test_portal_account.py`, `static/js/portal.js` (new); `app/models/users.py`, `app/models/credentials.py`, `app/models/login_tokens.py`, `app/models/sign_in.py`, `app/models/two_factor.py`, `app/models/api_keys.py`, `app/routes/__init__.py`, `app/routes/admin.py`, `app/routes/helpers.py`, `app/manage.py`, `static/index.html`, `static/js/app.js`, `config/language.yaml`

- A service account is an admin, never the owner, and never signed into.
  `start_sign_in_tx`, `issue_login_link`, `set_api_key_sign_in`, two-factor
  setup, `transfer_owner`, role changes and create-user (`kind: "service"`)
  refuse it with `service_account` (`service_account_refusal`).
- `set_api_key_mint_keys` also takes a service account's admin key, from the owner.
- `GET /api/owner/portal`, `POST /api/owner/portal/connect` (`name?`, ` days`,
  201, the key and its credential) and `POST /api/owner/portal/disconnect`.
  The card on `/admin/api-keys` (`portal.js`, `#portal-card`) and the
  **Service** badge on the accounts list.
- `manage portal-connect [--name] [--days]` (straight to the database, like
  `create-key`).

**Upgrade `key-rotation`: a key rotates its own secret.**
Needs: `api_keys`.
Marks: `rotate_api_key`, `/api/keys/self/rotate`, `"key_rotation"`
Files: `app/models/api_keys.py`, `app/routes/api_keys.py`, `app/core/security.py`, `app/tests/test_key_rotation.py`, `app/tests/test_mcp_parity.py`

- `POST /api/keys/self/rotate` (any key; on the viewer allow-list) and
  `POST /api/keys/key_id/rotate` (the owner's session, the owner's own key)
  answer `"credential": "..."`.
- Only the secret changes. The id, grants, lineage and expiry stay, and the
  expiry is never extended.

**Upgrade `actor-audit`: every admin action says who did it.**
Needs: `logs`.
Marks: `actor_key_name`, `webhook_actor`, `via_named_key`
Files: `app/core/security.py`, `app/routes/logs.py`, `app/core/webhooks.py`, `app/models/webhooks.py`, `app/routes/admin.py`, `app/routes/api_keys.py`, `app/routes/files.py`, `app/routes/invite_links.py`, `app/routes/portal.py`, `static/js/logs.js`, `config/language.yaml`, `app/tests/test_actor_audit.py`

- Admin entries' detail carries `actor_user_id` and `actor_name`, and for a
  key `actor_key_id` and `actor_key_name` (`security.actor_fields`).
  `log_actor` adds `key_name`.
- Webhook payloads add `"actor"` with the same four fields
  (`emit(..., actor=webhook_actor(request))`).
- The Logs screen shows "*name* · key *keyname*".

## After 60335af

**Portal contract v2: the viewer role, account expiry, invite-link roles and key minting with lineage.**
Marks: `PORTAL_CONTRACT`, `ViewOnly`, `RequireKeyMinting`, `revoke_minted_tx`, `expire_due_accounts`, `data-write`
Files: `app/models/{users,api_keys,credentials,invite_links}.py`, `app/core/{security,housekeeping}.py`, `app/main.py`, `app/mcp/registry.py`, `app/manage.py`, `app/routes/{admin,account,api_keys,invite_links}.py`, `config/{api.json,api.md,mcp.json,mcp.md,language.yaml}`, `static/index.html`, `static/css/style.css`, `static/js/{app,api,keys,invites}.js`, `app/tests/{test_portal_contract,test_key_minting}.py`, `scripts/prune.py`

ProjectPortal's Manage screen runs an app from outside through the wire format in
its `CROSS_PROJECT.md` ("Portal contract v2"). It turns each part on only when
`/api/me` lists the capability, so an app without this keeps working with v1.

- **Discovery** (`app/routes/account.py`): `PORTAL_CONTRACT = 2`, and `Me` gains
  `contract` and `capabilities` (`viewer_role`, `account_expiry`, then
  `key_minting`, `invite_links`, `key_sign_in` while their switches are on).
- **Viewer role**: `users.ROLE_VIEWER`, `ROLE_RANK`, `role_rank`, `lower_role`;
  `valid_role` takes it. `api_keys.narrow_role` is now the lower of the two roles,
  and `issue_api_key` compares ranks. Every `role` Literal in the routes adds
  `"viewer"` ("role must be admin, user or viewer"). `security.ViewOnly` middleware,
  added in `main.py` right after `RequestLog` (inside `LoadActor`), answers 403
  `{"error":"view_only"}` to a viewer's non-GET request except `VIEW_ONLY_ALLOWED`
  (logout, own session revokes, cancelling its own login link, `/mcp`, the public
  sign-in routes). `Tool.visible_to` hides non-GET tools from a viewer. An app's own
  routes are covered without changes; an app write a viewer should still be able to
  make goes into `VIEW_ONLY_ALLOWED`.
  Page: `html[data-view-only] [data-write]` hides marked controls (`style.css`);
  `App.init` sets the attribute and shows `#view-only-badge`. Mark an app's own
  write controls with `data-write`. The Users table's role toggle button became a
  role `<select>` (admin, user, viewer); `admin.make_*_button` strings are gone.
- **Account expiry**: `User.expires_at`; `User.disabled` is true past it, so every
  existing disabled check refuses an expired account. `create_user(..., expires_at)`;
  `credentials.set_user_expiry` and `expire_due_accounts` (a new first step of the
  hourly purge); `transfer_owner` clears the new owner's expiry. Routes:
  `POST /api/admin/users` takes `account_expires_at`, new
  `POST /api/admin/users/{user_id}/expiry` (MCP `admin_set_user_expiry`), user rows
  add `expires_at` and `expired`. `credentials.revoke_all_credentials` now runs
  `_revoke_all_tx`, shared with expiry.
- **Invite links**: `InviteLink.role` (`INVITE_ROLES` user/viewer), create takes
  `role`, rows add it, joining uses it. A role picker on the create form.
- **Key minting**: `APIKey.may_mint_keys` and `minted_by_key` (on every key row);
  `set_api_key_mint_keys` (owner only, own live admin key, not itself minted) at
  `POST /api/keys/{key_id}/mint-keys`; `mint_api_key` at
  `POST /api/admin/users/{user_id}/keys` and `GET` the same path, behind
  `security.RequireKeyMinting` (403 `key_minting_off` for a key without the right);
  `POST /api/admin/keys/{key_id}/revoke` is no longer session-only and refuses the
  owner's keys through a key. A minted key can never get `may_mint_keys` or
  `may_sign_in` (`APIKeyMintedError`). `revoke_minted_tx` revokes the whole chain
  below a key and runs from revoke, delete, revoke-access, delete-user and expiry.
  `RequireSession`'s docstring says why. Page: a "Key minting" switch on the
  owner's own admin keys, and "mints keys" / "minted by key" on key rows.
- Regenerate `config/api.*` and `config/mcp.*` (`scripts/api_docs.sh`).

## After c1e33cb

**URLs are paths: screens move from `#hash` to `/area/name`.**
Marks: `data-path`, `signedOutReason`, `screen_paths`
Files: `static/index.html`, `static/docs.html`, `static/js/{nav,app,api,dom,jobs,sessions,logs,two_factor,settings,live,track}.js`, `app/core/static_files.py`, `app/routes/__init__.py`, `app/tests/test_frontend_rules.py`, `app/tests/test_static_files.py`

Screens were `#hash` routes (`#users`, `#two-factor`) and the signed-out
page read `?login=…`. Every screen and card a person can link to is now a
nested path, and a new hard rule in `references/frontend.md` (5, "URLs are
paths") with a test keeps it so.

- `static/index.html`: each `<section class="view">` gets `data-path`
  (`/account`, `/appearance`, `/shortcuts`, `/files`, `/about`,
  `/admin/users`, `/admin/invite-links`, `/admin/api-keys` for `all-keys`,
  `/admin/logs`, `/admin/jobs`, `/admin/webhooks`, `/admin/settings`); the
  Account cards `password-panel`, `pin-panel`, `two-factor-panel`,
  `api-keys-panel` get `/account/<name>`. Sidebar `href`s and
  `shortcuts-list-change` point at those paths; `docs.html`'s back link is
  `/account`. An app's own screens get a path the same way (its own area,
  e.g. `/boards/...`), and its own `href="#screen"` links become paths.
- `static/js/nav.js`: routes by `location.pathname` against `data-path`
  (`find`, `clean`, `pathOf`, `go`, `follow` for link clicks, `popstate`),
  rewrites `/` and unknown paths to `/account` with `replaceState`,
  `adoptHash` turns an old `#name` link into its path, and `render` sends a
  `nav` event on `window`. Copy it whole, keeping the app's own lines.
- `jobs.js`, `sessions.js`, `logs.js` and any app script listening for
  `hashchange`: listen for `nav` instead. `dom.js` scroll memory keys on
  `pathname`. `track.js` keeps only hrefs that are screen paths.
- `api.js`, `app.js`, `two_factor.js`: go to `/signed-out/ended|invalid|expired`;
  `App.signedOutReason` reads it. `settings.js`, `live.js`, `app.js` comments.
- `app/core/static_files.py`: `SCREEN_PATH`, `SIGNED_OUT_PATHS`,
  `StaticServer.screen_paths()` (re-read when index.html's mtime changes);
  `endpoint` serves index.html for those paths and still 404s the rest.
- Tests: `test_urls_are_paths` in `test_frontend_rules.py`, `ScreenPathTest`
  in `test_static_files.py`.
- Docs: the app's README/CLAUDE.md wherever it names a `#screen` link.

## After bf1644d

**Add `docker/restart.sh`, `docker/logs.sh`, `docker/update.sh`.**
Marks: `load_last_deployment`, `wait_healthy`
Files: `docker/restart.sh` (new), `docker/logs.sh` (new), `docker/update.sh` (new), `docker/lib.sh`, `docker/run.sh`

Restarting, following the log and redeploying after a pull meant typing the
container name and the steps by hand.

- `docker/lib.sh`: `load_last_deployment` evals `.run/docker.last` (the
  host-side copy `run.sh` writes after a healthy start) and checks the
  container exists; `wait_healthy` is the 30-second healthcheck wait and
  failure report, moved out of `run.sh`. Header comment: shared by all
  `docker/*.sh`.
- `docker/run.sh`: the inline wait loop is replaced by `wait_healthy`. An app
  whose `run.sh` changed that loop keeps its own version inside `wait_healthy`.
- New scripts copied as they are (mode 0755): `restart.sh` (`docker restart`,
  `wait_healthy`, prints the URL), `logs.sh` (`docker logs -f`, `--tail 200`
  when given no flags), `update.sh` (master/main only, `git pull --ff-only
  origin <branch>`, then `exec docker/run.sh "$@"`).
- Docs: the Docker command block in the app's README/CLAUDE.md, if it has one.

## After 145e4d4

**Fix: the config test's trust_proxy case matches the new proxy defaults.**
Files: `app/tests/test_config_live.py`

Since 145e4d4 the defaults ship `trusted_proxies` filled in, so turning
`server.trust_proxy` on alone is valid and the save-refuses-invalid-values
test failed in every app with the `settings` part. The case `{"server.trust_proxy": True}` is now
`{"server.trust_proxy": True, "server.trusted_proxies": []}`, which is still refused.

**Fix (S22): revoke-access and delete-user end the login links and sessions the account's API keys made.**
Marks: `test_revoking_or_deleting_ends_what_the_keys_made`
Files: `app/models/credentials.py`, `app/tests/test_ways_in.py`

Revoking a user's access, or deleting the user, stopped their API keys but
left what those keys had made in other accounts: unused login links still
signed in, and browsers those links had signed in stayed signed in. Disabling
and demoting already ended them (S20). Now these two do the same.

- `revoke_all_credentials` and `delete_user` call `void_what_keys_made_tx(tx, user_id)` inside the same transaction (feature `api_keys` only).
- `delete_user` calls it before deleting the `BUCKET_API_KEYS` rows, because it finds the keys by account.
- The new test covers both routes: the links stop redeeming, the browsers they
  signed in are signed out, and a session no key made stays.

## After 70b6415

**Upgrade `fresh-assets`: text assets revalidate by ETag, open pages pick up frontend changes (`server.live_reload`), and move onto a new build by themselves.**
Marks: `etag_matches`, `live_reload`, `Fresh.notice`, `X-App-Version`, `Fresh.swap`, `Live.init`
Files: `app/core/static_files.py`, `app/tests/test_static_files.py`, `app/core/live_reload.py` (new), `app/core/config.py`, `app/tests/support.py`, `config/defaults.yaml`, `config/config.example.yaml`, `app/core/middleware.py`, `app/routes/__init__.py`, `app/main.py`, `app/tests/test_no_store.py`, `static/js/live.js` (new), `static/js/fresh.js`, `static/js/api.js`, `static/js/nav.js`, `static/js/app.js`, `static/js/files.js`, `static/js/settings.js`, `static/index.html`

`no-store` made the browser download every script and stylesheet again on every
load (about 125 KB gzipped, plus Bootstrap), and nothing told an open page that
anything had changed.

- `app/core/static_files.py`: `_send` sends `cache-control: private,
  no-cache` and `etag(body)` (weak, blake2b-64 of the bytes), and answers `304`
  before gzipping when `etag_matches(if-none-match, tag)`. `_send` takes
  `keep`: `serve_login_page` (login and join pages, whose URLs hold a
  credential) and `serve_docs_page` pass `keep=False` and stay `no-store,
  private`. Module docstring updated. Images keep their week.
- `config/defaults.yaml` (and `config.example.yaml`): `server.live_reload:
  auto` after `announcement`, `[restart]`, with its comment. `config.py`:
  `ServerSection.live_reload`, `Config.live_reload`, `validate` refuses
  anything but auto/always/never, `Config.live_reloads(version)` (auto:
  `version == "dev"`). `app/tests/support.py`'s `sample_value` gets
  `"server.live_reload": "always"`. Values are not on/off: YAML 1.1 reads
  those as booleans.
- `app/core/live_reload.py` (new, core): `Watcher(dir)` polls mtimes and sizes
  every 0.3 s once the first request starts it; `endpoint` is a long-poll
  (`?boot=&since=`, held up to 25 s) answering `{boot, stamp, changed}`;
  `close` releases waiters.
- `app/core/middleware.py`: `AppVersion` sets `x-app-version` on `/api/`
  replies; added after `NoStore` in `build_app`.
- `app/main.py`: `serve` makes `live_reload.Watcher(bundle.static_dir)` when
  `cfg.live_reloads(version)` and passes it to `build_app(..., reload_watcher)`;
  `graceful.run`'s `on_stop` is now `stop_waiting`, which closes the log hub
  (feature:logs) and the watcher.
- `app/routes/__init__.py`: `build_routes(static_server, live_reload=None)`
  adds `GET /api/live` only when given one (never in tests, never in the
  API docs).
- `app/tests/test_no_store.py`: index.html must say `private` and `no-cache`;
  `app/tests/test_static_files.py` gains `RevalidateTest`.
- `static/js/live.js` (new, after `fresh.js` in index.html), `Live.init( me )`
  after `Fresh.init( me )` in `app.js`. It asks `/api/live` once and stops at
  a 404; waits while the tab is hidden; on a dev build reloads at once, on a
  stamped one calls `Fresh.notice( "live" )`.
- `static/js/fresh.js`: `heard`, `notice`, `holdWhile`, `safe`, `swap`, `offer`
  (replaces `noticeVersion`); `api.js` calls `Fresh.heard( X-App-Version )`
  on every reply; `nav.js`'s `hashchange` runs `Fresh.swap()` before
  `render()`; `files.js` and `settings.js` register their `beforeunload`
  tests with `Fresh.holdWhile`. App screens with their own `beforeunload`
  should do the same.

Check: `curl -I` a `.js` twice with the ETag: `200` then `304`. Run from
source, open the app, save `style.css`: the style changes with no reload; save
a `.js`: the page reloads onto the same screen. A stamped build (the Docker
image) answers 404 on `/api/live` unless `server.live_reload: always`, and then
a saved `.js` waits for the next screen change; deploying a new version under an open page makes the next
screen change a full load.

**Upgrade `theme-top-bar`: the navbar has its own colors, and OSU and WSU put their brand on it.**
Marks: `barText`, `--app-bar`, `--app-bar-muted`, `top_bar`, `muted(`
Files: `static/js/theme.js`, `static/css/style.css`, `static/js/themes_editor.js`, `config/language.yaml`, `app/models/themes.py`, `app/routes/themes.py`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

The navbar and the sidebar shared `chrome`, so a theme could not color the
bar across the top without painting the whole sidebar too. Ported from Rook's
game bar.

- `static/js/theme.js`: `bar` and `barText` in `derived()` (`chrome` and the
  mode's text) and `Theme.vars` (`--app-bar`, `--app-bar-text`); `colors()`
  keeps them following an edited `chrome` and `text` unless they are
  overridden; the pair `top_bar: [ "barText" , "bar" ]`; `Theme.muted( text ,
  ground )`, and `apply()` sets `--app-bar-muted` from it. OSU's overrides
  get `bar` Scarlet and `barText` White in both modes; WSU's get Green and
  White in light, Gold and Black in dark.
- `static/css/style.css`: the three tokens in both `:root` blocks (and the
  header comment); `.app-navbar` reads `--app-bar`, sets Bootstrap's navbar
  and nav-link colors to `--app-bar-text`, `.navbar-text` to
  `--app-bar-muted`; its `.app-icon-button`s stay in the bar's words and
  hover with a faint ground (the accent can be the bar itself).
- `static/js/themes_editor.js`: `bar`, `barText` in `fineFields` and `labelKeys`.
- `config/language.yaml`: `theme.color_bar`, `theme.color_bar_text`,
  `theme.check_top_bar`; `theme.color_chrome` is now "Sidebar".
- Server: `"bar"` and `"barText"` in `OVERRIDE_FIELDS` (`app/models/themes.py`) and `OVERRIDES` (`app/routes/themes.py`). Then refresh the API docs.
- An app that restyled its navbar keeps its own rules; point its background
  and text at the new tokens.

Check: Default looks as before. On Appearance, OSU has a scarlet bar with
white words in light and dark; WSU green in light, gold in dark.

**Upgrade `theme-builtin-changes`: changed built-in colors reach saved lists.**
Marks: `builtInChanges`, `applyBuiltInChanges`, `keptSeen`
Files: `static/js/theme.js`

A saved list (someone's own, or the admin's defaults) holds copies of the
built-ins, so changing a built-in's colors reached nobody who had saved. Now
`Theme.builtInChanges` lists each changed override as `{ since , id , mode ,
field , was , now }`; `applyBuiltInChanges( theme , seen )` makes the ones a
list has not seen, only while the field is still `was` (a color someone set
themselves stays). `withNewBuiltIns` runs it on every saved theme,
`builtInsSeen()` counts its `since`s, and `restore()` runs it on the theme
kept in this browser (`keep()` stores `<storageKey>.builtins`, read by
`keptSeen()`). Generalized from Rook's `withGame` / `withoutOldBar`.

- The first entries, `since: 2`, give saved OSU and WSU themes the brand bar
  above.
- An app with its own built-ins or changes gives each a `since` above the
  template's highest (now 2).

Check: an account that saved its list before this (builtins 1) sees OSU's
scarlet bar after a reload; set OSU's bar to another color, save, reload: it
stays.

**Fix: visitors' real addresses behind Docker + Cloudflare Tunnel (proxy trust on by default).**
Marks: `trusted_proxies: [172.17.0.1, 127.0.0.1, "::1"]`, `proxy_header: CF-Connecting-IP`
Files: `config/defaults.yaml`, `config/config.example.yaml`, `docker/run.sh`, `app/core/config.py`

With `cloudflared` on the host and the app in Docker, every visitor was logged
(and rate-limited) as the bridge gateway, 172.17.0.1, because
`server.trust_proxy` shipped off. The template now ships set up for that
deployment: `trust_proxy: true`, `trusted_proxies: [172.17.0.1, 127.0.0.1,
"::1"]`, `proxy_header: CF-Connecting-IP`. Cloudflare overwrites that header
with the visitor's address, and it is believed only from those addresses.

- `config/defaults.yaml`, `config/config.example.yaml`: the new values and the
  rewritten comment above them.
- `docker/run.sh`: the first-run note names `server.trusted_proxies` (the
  gateway cloudflared connects from) instead of asking to turn trust on.
- `app/core/config.py`: the `Config` dataclass defaults match (`trust_proxy=True`,
  the three addresses, `CF-Connecting-IP`).
- An existing app keeps its own `config/config.yaml`: set the same three keys
  there by hand. Use that host's actual bridge gateway, and keep
  `docker.bind_address` on loopback.

Check: behind the tunnel, the Logs screen shows each visitor's own address,
not 172.17.0.1.

**Fix: the readable API and MCP links show without `app.repo` (`/docs/api`, `/docs/mcp`).**
Marks: `api_doc_url`, `mcp_doc_url`, `/docs/`, `docs.js`
Files: `static/docs.html`, `static/js/docs.js`, `static/css/docs.css`, `static/vendor/marked/marked.min.js`, `static/vendor/dompurify/purify.min.js`, `static/vendor/README.md`, `static/js/keys.js`, `static/js/mcp.js`, `config/language.yaml`, `app/routes/api_docs_md.py`, `app/tests/test_api_docs_md.py`, `app/routes/__init__.py`, `app/routes/account.py`, `app/core/static_files.py`, `app/core/assets.py`, `app/apidocs/generate.py`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

The "readable version (api.md)" and "(mcp.md)" links on the API keys and MCP
cards only showed when `app.repo` was set, because they pointed at the
repository's rendering and the server kept no copy. An app with no repo
showed only the JSON links. Now `/api/me` says where each readable reference
is (`api_doc_url`, `mcp_doc_url`): the repository's file when `app.repo` is
set, else this server's `/docs/api` or `/docs/mcp` page, which fetches the
Markdown (signed in) and renders it with marked and DOMPurify, Bootstrap
tables included. TodoBoard has had this since its commit 49.

- Server: `app/routes/api_docs_md.py` (new: `GET /api/api.md`, `GET /api/mcp.md`, `api_doc_url`, `mcp_doc_url`), `app/routes/__init__.py` (the module in both lists, and `Route("/docs/{page:path}", ...)` after `/join/`), `app/core/static_files.py` (`serve_docs_page`), `app/core/assets.py` (`API_DOC`, `MCP_DOC`), `app/routes/account.py` (`api_doc_url`, `mcp_doc_url` in `/api/me`), `app/apidocs/generate.py` (`/docs/{page:path}` in `NOT_DOCUMENTED`), `app/tests/test_api_docs_md.py` (new). Then refresh the API docs.
- `static/js/keys.js` and `static/js/mcp.js`: show the link when
  `me.api_doc_url` / `me.mcp_doc_url` is set, with that as its href, in place
  of building it from `me.repo`.
- `static/docs.html`, `static/js/docs.js`, `static/css/docs.css`: new, whole
  file `feature:openapi|mcp`. The page is always light and links back to
  `/#account`.
- Vendor `marked` 15.0.12 and `DOMPurify` 3.2.6 (`misc/vendor.sh`, lines in
  `static/vendor/README.md`). An app that already has them, as TodoBoard
  does, keeps its own.
- `config/language.yaml`: a new `docs:` section (`api_title`, `mcp_title`,
  `back`, `loading`, `failed`), and the comments on `api_keys.doc_link` and
  `mcp.doc_link`.
- Skill only: `scripts/prune.py` takes a feature expression as a `DATA_FILES`
  key, and `scripts/scaffold.py` lists the two vendor files under
  `openapi|mcp`.

Check: with `app.repo: ""`, Account shows "readable version (api.md)" on
the API keys card, and it opens `/docs/api` with the routes as tables; the
MCP card's link opens `/docs/mcp`, and its route links jump into `/docs/api`.

**Fix: a fresh scaffold's API docs match its code (fields carry `x-feature`).**
Marks: `extra_json_schema={"x-feature":`, `outside = ("description", "x-feature")`
Files: `app/routes/account.py`, `app/routes/admin.py`, `app/routes/sessions.py`, `app/routes/passwords.py`, `app/apidocs/reflect.py`, `config/api.json`, `config/api.md`, `config/mcp.json`, `config/mcp.md`

The scaffold cut a left-out feature's routes from `config/api.json` but kept
its fields (`has_password`, `username`, ...) and left `api.md` and `mcp.md`
whole, so `test_api_docs` failed in a new app with `--tests`.

- Every reply field with a `# feature:X` marker is
  `Annotated[T, Meta(..., extra_json_schema={"x-feature": "X"})]` (`Me`,
  `UserRow`, `Revoked`, the session's `ip_name`, `LoginOptions.two_factor`).
  A new feature-only field in an app's own reply wants the same.
- `app/apidocs/reflect.py`: `nullable` keeps `x-feature` outside the `oneOf`,
  and a `T | None` field's `x-feature` is carried through like its description.
- `config/api.json` (and the other three, regenerated): the fields gain
  `"x-feature"`. An app runs `scripts/api_docs.sh` after taking the tags.
- Skill only: `scripts/prune.py` drops those fields from `api.json` and renders
  `api.md` and `mcp.md` again from what is left.

## After 3073105

**Fix: outline primary buttons stay readable in every theme (`accentText`).**
Marks: `accentText`, `--app-accent-text`, `outline_primary`
Files: `static/js/theme.js`, `static/css/style.css`, `static/js/themes_editor.js`, `config/language.yaml`, `app/models/themes.py`, `app/routes/themes.py`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

`.btn-outline-primary` drew its label and border in the raw accent, so a
deep accent on a dark card was unreadable (OSU dark: scarlet on gray, about
2:1). Now it uses `accentText`: the accent made readable on the card, like
every other variant's outline label.

- `static/js/theme.js`: `accentText` in `derived()` (`asText( accent , card )`),
  `Theme.vars.accentText` (`--app-accent-text`), and the pair
  `outline_primary: [ "accentText" , "surface" ]`. OSU dark overrides it to
  Gray Light 40. Of the built-ins only WSU dark changes, a shade lighter.
- `static/css/style.css`: `--app-accent-text` in both `:root` blocks, and
  `.btn-outline-primary` reads it for its color and border.
- `static/js/themes_editor.js`: `accentText` in `fineFields` and `labelKeys`.
- `config/language.yaml`: `theme.color_accent_text`, `theme.check_outline_primary`.
- Server: `accentText` is an override name `app/models/themes.py` (`OVERRIDE_FIELDS`) and `app/routes/themes.py` (`OVERRIDES`).
  Then refresh the API docs.

Check: on Appearance, OSU switched to Dark: the Use buttons read in gray.

**Upgrade `theme-builtins-seen`: new built-in themes reach saved theme lists.**
Marks: `builtins`, `themes_builtins`, `withNewBuiltIns`, `builtInsSeen`
Files: `app/models/themes.py`, `app/models/users.py`, `app/routes/themes.py`, `app/routes/account.py`, `app/tests/test_theme_routes.py`, `static/js/theme.js`, `static/js/api.js`, `static/js/themes_editor.js`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

Before this, a built-in theme added to `Theme.builtIn` (OSU, say) never showed
for anyone whose account, or whose admin defaults, had saved a list: the saved
list was a copy of the built-ins at the time. Now each saved list keeps which
built-in themes it has seen, and the browser adds newer ones.

- Server: `builtins` (0 to 1000) on `POST /api/account/themes` and `POST
  /api/admin/theme-defaults`; `themes_builtins` in `/api/me` and the account
  themes reply, `builtins` in both defaults replies. Stored as
  `themes_builtins` on the user and, for the defaults, `builtins` in the `theme_defaults` meta record; going
  back to the defaults or the built-ins drops it. Test:
  `test_lists_keep_the_built_ins_they_have_seen`.
- `static/js/theme.js`: `since` on built-ins added after the first ones (`osu`
  is `since: 1`), `builtInsSeen()`, `withNewBuiltIns( list , seen )`, used by
  `load( me )`; `store()` sends `builtInsSeen()`; `named()` drops `since`.
- `static/js/api.js`: `setThemes( themes , id , builtins )`,
  `setThemeDefaults( themes , builtins )`.
- `static/js/themes_editor.js`: `ThemeEditor.savedDefaults( reply )`; the
  defaults save sends `Theme.builtInsSeen()`.
- An app that added its own built-in themes gives each a `since` above the
  template's highest. Then refresh the API docs (`scripts/api_docs.sh`).

Check: with a saved list from before, reload Appearance: OSU is in My themes
(after WSU) and in Defaults for everyone. Delete it, reload: it stays gone.

**Upgrade `osu-theme`: a built-in OSU theme in Ohio State scarlet and gray.**
Marks: `ThemePalettes.osu`, `preset_osu`
Files: `static/js/theme.js`, `config/language.yaml`

- `static/js/theme.js`: `ThemePalettes.osu` (the brand's scarlet, gray, white,
  scarlet shades and gray tints and shades, by name), and an `osu` entry in
  `Theme.builtIn` after `wsu`; `cerise` moves up to sit above `pink` (and
  `preset_cerise` with it in language.yaml). Light: Scarlet accent, Gray Dark 40 second, Gray
  Light 90 page, white cards, Gray Dark 80 text. Dark: Scarlet on Gray Dark 80
  with Gray Dark 60 cards, Gray Light 60 text, and links pinned to Gray Light 40
  so nothing becomes a scarlet tint (the brand allows none).
- `config/language.yaml`: `theme.preset_osu: "OSU"`.
- `node scripts/check_themes.js` passes it in both modes. Accounts and admin
  defaults that already saved a list keep it; OSU shows up for those following
  the built-ins, and anyone else can add it from a new theme by hand.

**Fix: the Appearance screen's Use and Light/Dark now follow each other.**
Pressing Use on a theme in My themes opens that theme in the editor, and the
editor's Light/Dark switch puts the theme being edited to use as well as
switching its mode (one save, one undo step). The admin's "Defaults for
everyone" editor is unchanged. Take `static/js/themes_editor.js` (`listItem`'s Use button and
`actions.mode`).

## After bbf7241

**Upgrade `bulk-routes`: `bulk=True` gives a route a bulk version, `POST /api/bulk/...`, and its MCP tool `<tool>_bulk`.**
Marks: `bulk_declared`, `for_bulk`, `BulkReply`, `bulk_of`
Files: `app/apidocs/bulk.py`, `app/tests/test_bulk.py`

One request changes many things: `{"items": [...], "shared": {...}}`, up to
100 items, each run through the route's own handler and checks, in order,
with a result per item; one failing does not stop the rest (see "Bulk routes"
in `references/architecture.md`).

- `app/apidocs/bulk.py` (new): `BulkReply`/`BulkResult`, `check_bulk`,
  `bulk_declared`, `handle_bulk`, `run_bulk`, `call_bulk`, the bulk schemas.
- `app/apidocs/route.py`: `route(..., bulk=, bulk_path=)`, `Declared.bulk` and
  `bulk_of`, `input_schema`. `app/apidocs/__init__.py`: `Op.bulk_of`,
  `x-bulk-of`, the bulk body in `operation`.
- `app/routes/__init__.py` (`declared_routes` adds each bulk route),
  `app/routes/mcp_tools.py` (`build_registry` uses `Tool.for_bulk`),
  `app/mcp/registry.py` (`Tool.for_bulk`).
- `bulk=True` on the template's own single-thing actions: files delete and
  restore; admin disable, delete, revoke access, role, reset two-factor and
  cancel login link; session revokes (yours and an account's); invite link
  switch on, revoke, delete and restore. An app takes whichever of those it
  wants, and adds `bulk=True` to its own routes where people change many at
  once (TodoBoard: card update, move, archive, delete, label).
- Then `scripts/api_docs.sh`.

## After 4eb03a2

**Security fixes from the fourth review (2026-11-15): S19 to S21. Take them as
one update.** Every item is a fix. Run the app's tests after. No route,
MCP tool or API doc changes.

- **S19: a sign-in through a link an admin reissued says so.**
  `LoginToken.issued_by` (`app/models/login_tokens.py`, set by
  `issue_login_link` when `actor_id` is someone else's account, so only by
  `reissue-login`; never by the operator, account creation or the account
  itself), carried by `SignInRules`/`SignIn.issued_by` and the two-factor
  challenge (`app/models/sign_in.py`) onto `Session.issued_by`
  (`app/models/sessions.py`). `redeem_login_link` (`app/routes/auth.py`, new
  `issuer`) logs "signed in with a link issued by <name>", and
  `finish_sign_in` (`app/routes/two_factor.py`) "signed in with a two-factor
  code, through a link issued by <name>", both with detail
  `{"issued_by": id}` on the account's own entry. Test:
  `test_signing_in_through_an_admins_link_is_logged` (new
  `app/tests/test_ways_in.py`).
- **S20: disabling or demoting an account ends what its keys made.**
  `api_keys.void_what_keys_made_tx` runs `login_tokens.void_links_minted_by_key`
  for each of the account's keys: their usable login links, the sessions and
  two-factor challenges those made, and their invite links.
  `credentials.set_user_disabled` (disabling) and `set_user_role` (to user)
  call it in their own transaction. Test:
  `test_losing_the_right_ends_what_the_keys_made` (test_ways_in.py).
- **S21: the request log's skip list ignores case and a trailing slash.**
  New `middleware.normalise_path`, shared by `budget_for` and
  `RequestLog._skip` (`app/core/request_log.py`). The `RequireSession`
  docstring (`app/core/security.py`) now says a key makes its own account a
  link only with `may_sign_in`. Test:
  `test_the_skip_list_ignores_case_and_a_trailing_slash` (test_monitoring.py).

## After 2ad0dbf

**S9 gets an opt-in: a key may make sign-in links once you switch it on.**
A feature. Take it with the S9 fix, or after it. Off by default, so an app
that takes it behaves as after 236539f until someone flips the switch.

- `APIKey.may_sign_in` (`app/models/api_keys.py`), `set_api_key_sign_in`
  (only the key's own account; switching off voids the key's unused login
  links through `login_tokens.void_unused_links_minted_by_key`) and
  `KEY_LOGIN_LINK_TTL_SECONDS` (15 minutes).
- `POST /api/keys/{key_id}/sign-in` (`set_my_key_sign_in`, session-only, no
  admin version) in `app/routes/api_keys.py`; the `APIKey` reply gains
  `may_sign_in`.
- `POST /api/account/login-link` is no longer `SESSION_ONLY`: a key without
  the switch gets 403, a key with it gets a link that works once, for at most
  15 minutes. The `create_my_login_link` MCP tool is back
  (`app/routes/account.py`). Run `scripts/api_docs.sh`.
- The API keys card: a "Sign-in links: off/on" button on your own keys
  (`static/js/keys.js` `signInButton`, `statusCell`; `Api.setKeySignIn` in
  `static/js/api.js`) and the `api_keys.sign_in_*` and `status_sign_in`
  strings in `config/language.yaml`.
- An app that kept its own MCP tool for this points it at the same check
  instead of removing it.
- Tests: `test_a_key_makes_its_own_login_link_only_when_allowed`
  (test_admin_users.py, replaces `test_no_key_makes_its_own_login_link`),
  `test_mcp_parity.py`.

## After 236539f

**Security fixes from the third review (2026-11-15): S9 to S17. Take them as
one update.** Every item is a fix. Run the app's tests after, then check
sign-in, Settings and the API keys card by eye. Two of them sign everyone out
once (S12's cookie subkey, S16's cookie name); say so before deploying.

- **S9: no API key can make a login link for its own account.**
  `POST /api/account/login-link` is now `access=SESSION_ONLY`, and the
  `create_my_login_link` MCP tool is gone (a key got an unlimited link, redeemed
  it, and had a browser session: keyring, owner screens, minting keys). Take
  the declaration and handler in `app/routes/account.py`, run
  `scripts/api_docs.sh`. An app with its own
  MCP tool that mints a link for the caller (TodoBoard's `create_my_login_link`)
  removes it or makes its route session-only too. Tests:
  `test_no_key_makes_its_own_login_link` (test_admin_users.py), `test_account_tools`.
  Afterwards, look in the activity log for `own login link created` entries
  with `by_key`; revoke any key behind one nobody can explain.
- **S11: `Cache-Control: no-store, private` and `Vary: Cookie, Authorization`
  on every response that does not set its own.** New `NoStore` in
  `app/core/middleware.py`, in `app/main.py` right before `SecurityHeaders`.
  Test: `app/tests/test_no_store.py`.
- **S10: the rate limiter.** `RateLimit` takes `logger=` (main.py passes it;
  None is fine). An IPv6 client is counted by its /64 (`rate_key`); a request carrying `CF-Connecting-IP`, `X-Forwarded-For` or
  `X-Real-IP` while `server.trust_proxy` is off logs one warning per process;
  the first 429 a budget gives per window is logged, to the server log and as a
  `system` entry. Take `app/core/middleware.py`. Tests:
  `test_ipv6_is_counted_by_its_slash_64`, `test_proxy_headers_and_refusals_are_logged`.
- **S12: database records are bound to where they sit, and each purpose has
  its own subkey.** `encryption.subkey(secret, purpose)` (keyed BLAKE2b, the
  same keys as the Go template) for `db`, `logs`, `cookie`, `totp`, `files`,
  `webhooks`; every SQLite value is sealed with the `db` subkey and associated
  data `bucket || 0x00 || key` (an integer key as 8 bytes big-endian), so a
  record copied to another key no longer opens. Take `app/core/encryption.py`,
  `app/core/db.py` (`encode`/`decode` take bucket and key, a `sealing` table),
  `app/models/sealed.py` (fields now name their purpose), the subkey call sites
  in `app/models/two_factor.py`, `webhooks.py`, `files.py`,
  `app/core/security.py`, `app/core/logs.py`, and `app/core/backup.py`. An app
  field of its own sealed with the secret key goes into `SEALED_FIELDS` with a
  purpose, and its seal/open calls use `encryption.subkey`. An app table made
  through `connect()` is not touched. **The database re-seals itself once**:
  the first start on this version copies `app.db` to
  `app.db.before-reseal-<time>`, then rewrites every record in one transaction
  (`[reseal]` in the log); a `manage` command refuses to do it under a running
  server. Take a backup first. Old log lines still read. Restoring an older
  backup re-seals it too. Test: `app/tests/test_sealing.py`.
- **S13: `server.trusted_proxies` refuses any range wider than /8 (IPv4) or /16
  (IPv6)**, not only `/0` (`_narrow_enough_proxy` in `app/core/config.py`). The `trust_proxy` comment in `defaults.yaml` and
  `config.example.yaml` now suggests the exact Docker gateway (`172.17.0.1`)
  instead of `172.16.0.0/12`, and Cloudflare Tunnel's settings. An app whose
  config.yaml lists `172.16.0.0/12` or wider now refuses to start, naming the
  entry: change it to the gateway address. Test: `test_a_trusted_proxy_range_is_narrow`.
- **S14: renaming and restoring follow the ownership rules.** `rename_api_key`
  takes the actor and calls `may_act_on_id_tx` (the admin rename route answers
  403 for the owner's or another admin's key). `unmark_deleted` takes the
  owner's id: what the owner deleted only the owner restores
  (`RestoreOutrankedError`, 403), for keys, invite links, files and webhooks.
  Tests: `test_only_the_owner_renames_an_admins_key`,
  `test_what_the_owner_deleted_only_the_owner_restores`.
- **S15: turning two-factor on ends the account's other sessions, and an admin
  resetting it ends all of them.** `two_factor.confirm_setup` takes the session
  to keep. Tests: `test_turning_two_factor_on_ends_other_sessions`,
  `test_resetting_two_factor_ends_every_session` (test_passwords.py).
- **S16: small hardening.** Any `Authorization` header is a key attempt, split
  on any whitespace, and a bad one is nobody (`_has_bearer`, `_resolve_api_key`).
  The session cookie is `__Host-<cookie_name>` while `secure_cookies` is on
  (`Config.session_cookie_name`, used everywhere the cookie is read or written;
  **this signs everyone out once**). The `auth.two_factor` comment, and so the
  Settings screen, says that switching it off lets enrolled accounts in without
  a code. Tests: `test_a_bearer_header_wins_over_the_cookie`,
  `test_the_session_cookie_is_host_prefixed_when_secure`.
- **S17: `references/deploy-cloudflare.md`** in the skill: Tunnel or proxied DNS,
  and the dashboard settings. Nothing to take into an app beyond the S13
  comment.
- The new regression tests are security tests, so `prune.py` keeps them in apps
  stamped `tests: false` too.

## After c396a24

**Two template security fixes from the review (2026-11-14): F11 and F12.**

- **F11: `server.public_url` must be a plain origin.** `scripts\run.bat` and
  `login.bat` printed it unquoted, so `https://a&calc&b` ran `calc`. The
  check now takes only `http(s)://`, a hostname or IP (IPv6 in brackets), an
  optional port and an optional `/`. Take `_valid_public_url` and its pattern
  (`_ORIGIN`) in `app/core/config.py`, and the .bat lines that print a URL, which now
  use `setlocal EnableDelayedExpansion` / `echo(!url!` / `endlocal`. Test:
  `PublicURLTest in the new app/tests/test_public_url.py`. An app whose config.yaml has an odd `public_url` will now refuse
  to start, with a message naming it.
- **F12: a changed `docker:` section waits for a yes at the host.** config.yaml
  is writable from inside the container, so a compromised container could
  steer the next `docker/run.sh` (`docker rm -f` another container, publish on
  0.0.0.0, retag an image). `confirm_docker_changes` in `docker/lib.sh` runs
  inside `build_image`: if `.run/docker.last` exists and differs, it shows the
  change and asks; with no terminal it stops unless the script was run as
  `docker/run.sh --accept-docker-changes`. A yes is written to `docker.last` at
  once. `docker/run.sh` takes the flag (and now refuses other arguments) and
  drops its own "settings changed" notice. Take `docker/lib.sh` and
  `docker/run.sh`. Test: `DockerChangesTest in app/tests/test_scripts.py`. Tell the user: anything that runs
  `docker/run.sh` unattended (cron, CI) needs `--accept-docker-changes` after a
  `docker:` edit.
- Both regression tests are security tests, so `prune.py` keeps them in apps
  stamped `tests: false` too.

## After 3731d9a

**`config/openapi.json` is now `config/api.json`, served at `GET /api/api.json`
(2026-11-14). Required.** The four generated files now pair up: `api.json` and
`api.md` for the routes, `mcp.json` and `mcp.md` for the MCP tools, and the
server hands out `/api/api.json` beside `/api/mcp.json`. `/api/openapi.json` is
gone (404): an API client or script that fetched it must fetch `/api/api.json`.
`git mv config/openapi.json config/api.json`, then take every
`openapi.json` -> `api.json` change: `OPENAPI_SPEC` in `app/core/assets.py`, the Dockerfile `COPY`, the `@route` in `app/routes/openapi.py`, the `openapi_url` default in account.py, `app/apidocs`, the About link and
`spec_link`/`api_link` in language.yaml, keys.js, `scripts/api_docs.sh`, and the
tests. An app's own route descriptions that name `config/openapi.json` change the
same way. Then run `scripts/api_docs.sh`. A `.gitignore` or `.dockerignore`
exception for `config/openapi.json` names `config/api.json` instead.
`/api/me`'s `openapi_url` keeps its name; its value now ends in `api.json`.

**The MCP tools get their own readable page (2026-11-14). Optional, cheap.**
`scripts/api_docs.sh` now also writes `config/mcp.md`: the MCP tools section
that used to end `config/api.md`, moved to its own file (each tool's route
links back into api.md, and api.md's "MCP tool" rows link into mcp.md). The
MCP card on Account gets "readable version (mcp.md)" beside the mcp.json link
when `app.repo` is set (`mcp.doc_link` in language.yaml, `mcp-doc-part` in
index.html, mcp.js). Take the renderer, the docs test/generator line and the
card changes, then run `scripts/api_docs.sh` and commit `config/mcp.md`.

**New apps leave the tests out (2026-11-14). Nothing changes in existing
apps.** `scaffold.py` takes `--tests` / `--no-tests`, defaulting to `tests:` in
`~/.claude/skills/config.yaml` (off). The stamp gets `tests: true|false`; a stamp
without the key means the app has tests, and updates keep it that way. An app
stamped `tests: false` keeps only the security and sign-in tests in updates.

**Routes: one declaration per route (2026-11-13). Required, and an app's own
routes need converting too.** Each route is declared once, as a typed handler
beside its code, with its method and path first:

```python
@route(
    "POST /api/admin/users/{user_id}/cancel-login-link", summary="Stop an account's login link working",
    tag="Admin", role=ADMIN, errors=(404,),
    description="Void an account's live login link without making a new one: a link that went somewhere it "
    "should not have.",
    mcp_note="Devices it already signed in stay signed in; admin_revoke_access ends those too. Answers with "  # feature:mcp
    "removed: 0 or 1.",  # feature:mcp
    mcp="admin_cancel_login_link", destructive=True,  # feature:mcp
)
def cancel_login_link(request: Request, body: UserIDPath) -> CancelLoginLinkReply:
```

`mcp="tool_name"` gives the route its MCP tool, with `read_only`,
`destructive`, `admin_only` (on by default for `role=ADMIN`), `enabled` and
`call`. The tool's title is the summary, with ` (admin)` for an admin-only
tool, and its description is the description, then `mcp_note`: words only the
tool shows (tool names, `login_url`). `mcp_title`/`mcp_description` replace
them for a tool whose words must differ from its route's. Each tool line ends
with `# feature:mcp`, so pruning mcp cuts exactly those. Go declares its
routes with the same words, in a `// @route(...)` comment.

The second parameter's type is the request and the return type the reply,
both msgspec Structs. They parse and check every request, encode the reply,
and are the only source of `config/openapi.json`, `api.md`, and each MCP
tool's input schema. `app/routes/__init__.py` builds the route list from the
declarations in `MODULES`, the most specific path first, each behind the
guards its declaration implies. The template has no `*_api.py` files, no
hand-written `input_schema` and no route groups left.

- **Guards are derived, in this order:**
  1. the feature's switch, from `FEATURE_GUARDS` (404 while it is off;
     `no_switch=True` opts a route out);
  2. `RequireLogin`, or `RequireAdmin` (`role=ADMIN`), `RequireOwner`
     (`role=OWNER`, which is session-only too) or `RequireAPIKey`
     (`access=KEY_ONLY`);
  3. `RequireSession` for `access=SESSION_ONLY`;
  4. then `use=[...]`, Guard classes.
- **Error statuses are derived** from the same facts: 400 for a request with
  fields or a csrf token, and each guard's `statuses`. `errors=` lists only
  what the handler itself answers.
- **Framework.**
  - New: `msgspec==0.22.0` in `requirements.txt`. It has wheels for musl,
    glibc, macOS and Windows.
  - New: `app/apidocs/route.py` (`route`, `Request`, `Reply`, `PATH`, `QUERY`,
    the request checks, `reply_response`, MCP argument decoding) and
    `app/apidocs/reflect.py` (schemas from `msgspec.json.schema_components`,
    `Schemas`, `one_of`).
  - `@route(..., mcp="name", ...)` declares a route's tool (the keys are
    `TOOL_KEYS` in `app/apidocs/route.py`), and `build_registry` makes one
    `Tool.for_route` for each, by name, with the title and description rules
    above. A tool's
    `call` is `call(call, body, serve)`, given the route's handler:
    `with_login_url`, `with_join_url`.
  - Removed: `app/apidocs/schema.py`, `doc()`, `load_docs`, the TypedDict
    schemas, `Op.method`/`params`/`body`/`reply`, `Tool.input_schema`/`route`,
    `Call.bind`, `group()`, `mounted()`, `mcp_tools_accounts.register`, and
    the `cfg` argument of `build_routes`.
  - Added to `Op`: `no_csrf` and `raw_body`. A Guard has `statuses`.
  - New `RequireLogs`: the log's routes are always in the list, and answer
    404 while logs are off.
  - Removed from `helpers.py`: `read_json`, `parse_id`, `whole_number`,
    `send_page`, `page_body` and `emit`. Added: `Page`, `Dir`, `Paged`,
    `Limit`, `Offset`, `cut_page`, `sorted_page`, `field_of` and `DateTime`.
  - CSRF is checked by the framework (body `csrf_token`, or `X-CSRF-Token` for
    a raw body), so handlers no longer call `check_csrf`.
  - Same-origin sign-in is a guard: `auth.SameOriginLogin` / `SameOriginJoin`,
    given in `use=[...]`.
- **Every template route and tool converted.** Named schemas are `Reply`
  Structs with `api_name` / `api_doc` ClassVars, next to their routes.
- **Doc changes, all from the code now being the docs.**
  - Every JSON request body has `additionalProperties: false`.
  - Limits that only the handlers knew are now documented: `display_name` and
    label lengths, the login-link and invite maximums, webhook name/url/events.
  - A field the code required is required in the docs. `role` on create-user
    is one.
  - An optional pointer / `| None` field may be null.
  - Path ids are integers or strings with a description of where they come
    from, and `?limit` has `default: 200`.
  - A reply field the route always sends is required. That covers `User`,
    `Me`, `Revoked`, `Job`, the log and settings schemas, and more.
  - Replies that were `allOf [X, {extra}]` are one flat object: `NewAPIKey`,
    the create-invite-link, create-file and create-webhook replies, and the
    admin file rows. `JoinPath` is gone.
  - The `/mcp` 405s document no body.
  - MCP tools take their route's whole request, so the list tools gain
    `q`/`sort`/`dir`, and some tools gain `limit`/`offset` too.
  - The derived error statuses add what the old lists missed: 400 on
    `GET /api/files/{file_id}`, its download, the admin download,
    `GET /api/owner/logs/days` and `/stream`, and `POST /api/join/info`; 403
    on `POST /api/join/info`, `/match`, `/create` and `POST /mcp`; 404 on
    `POST /api/account/pin` and `GET`/`POST /api/admin/invite-links`.
  - `config/mcp.json` lists the tools by name.
  - **One text per route.** A route with an MCP tool shares its words with
    the tool, so 41 routes' summaries and descriptions in `openapi.json` and
    `api.md` are now their tool's: the summary is the tool's title less
    ` (admin)`, and the description is the tool's, less the closing words only
    the tool needs (`mcp_note`). Two tools gain words their route had:
    `admin_set_user_role` (becoming an admin ends the account's sessions and
    live login link) and `files_delete` (it can be restored for ten minutes).
    `revoke_my_other_sessions`, `files_start_upload` and `files_download_url`
    keep their own words (`mcp_title`/`mcp_description`), since a browser
    and an agent get different things from those routes.
    `LOGIN_LINK_ANSWER` is gone: its words are in each route's `mcp_note`.
- **Behavior changes.**
  - An unknown body field is a 400 "unknown field: x" (it was ignored).
  - A body value of the wrong JSON type, or `null` where null is not allowed,
    is "malformed request body". Some routes gave a field message before.
  - A required field that is missing answers its own message, or
    "x is required". Some handlers read a missing field as "" before:
    `credential`, two-factor `code`, `pin` (send `""` to clear it),
    `theme_id`, `shortcuts`.
  - A path id of 0 is 400 "invalid ... id" (it was 404).
  - `?live=` on the key lists takes only `true`.
  - Theme button choices are case-sensitive.
  - MCP tools run their route's handler, so they now also write the audit
    log and fire the webhooks the route does.
  - A malformed or unknown MCP argument is JSON-RPC invalid params, and a
    field's own message is a tool error.
  - `POST /api/admin/users/{user_id}/reset-two-factor` is 404 while
    two-factor is off.
  - The log's routes exist while logs are off, and answer 404.

**Converting an app's own routes** (their docs are gone with `doc()`, and
`test_api_docs.py` fails until they are declared). For each `doc(module.x, ...)`
in an app `*_api.py`:

1. **Request type.** Write the route's request type, a
   `class XRequest(Request)`:
   - turn the body TypedDict's fields into Struct fields, with a default for
     each optional one;
   - add `Annotated[int, PATH]` / `Annotated[str, QUERY]` fields for what it
     read from the URL;
   - `Field(doc=..., minimum=..., enum=...)` becomes
     `Meta(description=..., ge=...)` / `Literal[...]`;
   - put each hand check's 400 text in `Meta(extra={"error": "..."})`;
   - drop `csrf_token`.
2. **Reply type.** Write a `class XReply(Reply)` from the reply TypedDict. A
   field the handler always sends has no default.
3. **Handler.** Decorate the handler, or its `*_checked` helper, with
   `@route("METHOD /path", ...the old doc() fields, less params/body/reply...)`,
   as `def x(request: Request, body: XRequest) -> XReply`.
   - `errors=` keeps only what the handler itself answers, and `use=[...]`
     any guard its group had beyond what the op implies.
   - Make it a plain function if an MCP tool calls it: it runs in a worker
     thread.
   - Delete the `read_json`, the CSRF check, the id parsing and the checks
     the type now makes.
   - Return the reply Struct, and `raise Refused(...)` to refuse.
   - Bytes and streams return their Response, with `reply_type=`.
   - `await emit(...)` becomes `request.app.state.webhooks.emit(...)`.
4. **Route list.** Delete its line in `build_routes`, and add its module to
   `MODULES`. A feature of the app's own that can be switched off while the
   server runs gets a switch in `FEATURE_GUARDS`, and its routes `feature=`.
5. **MCP tool.** Replace `Tool(route=..., input_schema=..., call=...)` with
   `mcp="its_name"` and its flags in the route's `@route(...)`, each tool line
   ending `# feature:mcp`. Its title becomes the summary (` (admin)` is added
   for an admin-only tool) and its description the route's description: move
   the words only the tool needs (tool names, `login_url`) to the end, in
   `mcp_note`, and use `mcp_title`/`mcp_description` only where a browser and
   an agent really get different things. Give `call=` only to add to the
   reply.
6. **Finish.** Delete the `*_api.py` file, then run `scripts/api_docs.sh` and
   the tests. Check each route's guards (`declared_routes()`) against its old
   group. Tests that post unknown fields, or that rely on the behavior changes
   above, need updating.

`app/routes/admin.py` is the worked example.

## After 5c06754

**Security fixes S1-S8 (2026-11-13 review).** All fixes, so every app gets all
of them; none adds a route, screen or setting. S1 and S2 chained let a leaked
non-owner admin key download `secret.key`, so take this before anything else.
Then, per app: check the activity log for `login link reissued` entries that
target the owner or another admin, and if `server.static_dir` was ever changed
from Settings, rotate `secret.key` (`docker/rotate-key.sh` or `manage`).

- **S1 (high): reissuing or cancelling a login link follows the owner rule.**
  `app/models/users.py` gains `may_act_on_tx`, `may_act_on_id_tx` and
  `may_act_on`: nobody acts on the owner, and only the owner acts on another
  admin (the operator, `None`, and acting on yourself pass).
  `OwnerProtectedError` and `OwnerRequiredError` move there from
  `credentials.py`, which still re-exports them. `delete_user`,
  `reset_two_factor`, `set_user_role`, `issue_api_key` and
  `set_api_key_expiry` call the helper instead of their own copies.
  `LinkOptions` gains `actor_id`, checked inside `issue_login_link`'s
  transaction; `reissue_login_checked` sets it (`create_user_checked` does
  not: anyone may make an account). `cancel_login_link` gains
  `actor_id=None`. `app/routes/helpers.py` gains `act_on_refusals`, the
  shared 403 wording. The MCP tools go through the same helpers.
- **S2 (medium): paths are file-only, and static_dir may not serve secrets.**
  Outside a container, `locked()` used to be false for every key, so the
  owner's Settings could point `static_dir` at the config folder.
  `app/core/config_live.py` gains `FILE_ONLY_KEYS` (`server.app_dir`,
  `server.static_dir`, `server.language_file`, `docker.data_dir`),
  `file_only`, `FileOnlyError` (a `LockedError`); `locked()` is true for them
  everywhere and the snapshot gains `file_only`. `routes/settings.py` answers
  `settings_file_only`; `language.yaml` gains `settings.file_only` and
  `errors.settings_file_only`; `static/js/settings.js` shows the note;
  `routes/schemas_api.py` documents the field. `app/core/assets.py` gains
  `check_static_dir`, which `main.serve` calls before `assets.resolve`: the
  server refuses to start when `static_dir` is, holds, or sits inside the
  config dir, the state dir, `secret.key` or the database.
  `app/core/static_files.py` never serves a path with a segment starting with
  `.` (`has_dot_file`), except `.well-known/`. **An app with its own
  path-typed key** (`*_dir`, `*_file`, `*_path`) must add it to
  `FILE_ONLY_KEYS`; `test_every_path_key_is_file_only` fails until it does.
- **S3 (low): the owner rule for every other admin action.** Through the web,
  disabling or re-enabling, revoking access, ending one session, and revoking,
  deleting or restoring someone else's API key now refuse another admin's
  account unless the owner asks, and refuse the owner's.
  `set_user_disabled`, `revoke_all_credentials`, `sessions.revoke_session`
  and `revoke_api_key` gain `actor_id=None` (None is the operator, so the CLI
  is unchanged); `delete_api_key` and `restore_api_key` check the key's
  account. `routes/api_keys.py` gains `_owner_refused`. **App routes that
  change another account** should do the same with `may_act_on_tx`.
- **S4 (low): guess limits can no longer be raced.** `AttemptGuard` gains
  `reserve()`, which returns an `Attempt` (a context manager; mark it
  `failed()` or `passed()`, or it settles as void) or None when locked: an
  attempt is counted in flight before the guess is checked. Every caller in
  `routes/two_factor.py`, `join.py` (PIN) and `passwords.py` (password and
  code) uses it; `set_password` is split by `feature:two_factor` and gains
  `_set_password_refused`. `locked()` and `record()` stay for app code but
  have the race.
- **S5 (low): `.run/` is private.** `scripts/lib.sh` gains `private_run_dir`
  (umask 077, then `chmod 700 .run`, `chmod 600 .run/server.log`), called by
  `start_in_background`. `scripts/run.bat` writes no log file and says so.
- **S6 (info): log redaction ignores case.** Starlette's routes are
  case-sensitive, so `/LOGIN/<credential>` is a 404 here and never opens the
  page (a test pins it), but the request log still wrote the path:
  `logs.redact` now matches `/login/` and `/join/` in any case.
- **S7 (info): a Bearer header wins over the cookie.**
  `security.resolve_actor` reads only the key when `Authorization: Bearer` is
  present (`_has_bearer`); a bad key is no one.
- **S8: revoking a key signs out what its login links signed in.** `Session`,
  `SignInRules` and the two-factor challenge gain `minted_by_key`;
  `redeem_login_token` copies the link's key into the rules, and
  `void_links_minted_by_key` also deletes those sessions and waiting
  challenges. Sessions from before this have no key and stay. Invite-link
  joins are not covered: those are new accounts. The MCP login-link
  description says so; `config/openapi.json`, `config/mcp.json` and
  `config/api.md` are regenerated (also for `file_only`).
- New tests, copied whole: `app/tests/test_attempts.py`,
  `app/tests/test_static_files.py`, `app/tests/test_scripts.py`; new cases in
  `test_admin_users.py`, `test_api_keys.py`, `test_sessions.py`,
  `test_settings_routes.py`, `test_mcp_parity.py`, `test_passwords.py`,
  `test_config_live.py`, `test_config_schema.py`, `test_logs.py`,
  `test_login_tokens.py`. `test_container_locks_script_keys` now uses
  `docker.memory`, since `docker.data_dir` is file-only.

**Test:** the tests pass. As a second, non-owner admin: reissuing the owner's
link answers 403; Settings shows `static_dir` as "A path, so it can only be
changed in config/config.yaml"; disabling another admin answers 403.
`scripts/run.sh`, then `ls -ld .run .run/server.log` shows `drwx------` and
`-rw-------`. Setting `static_dir: ./config` in `config.yaml` stops the server
at startup with a `refusing to start` message. `GET /.env` answers 404.

## After d943458

**Upgrade `bootstrap-grid`: layout is Bootstrap's grid, mobile first, and a test keeps it that way.**
Marks: `aside-sticky`, `phone-only`

The hand-written CSS grids are gone; every side-by-side layout is a Bootstrap
`.row`. Media queries only add from a breakpoint up, except the stacked phone
tables, now marked `phone-only`. Files puts Upload above its table instead of
beside it, so the table gets the width. A new test fails on a `max-width` query
without `phone-only`, a `grid-template-columns` outside the log calendar, the
theme preview and the shortcut list, or a table not right inside a
`.table-responsive`. An app with its own screens should run the test after
taking this and fix what it reports the same way.

- `static/css/style.css`:
  - The touch block is mobile first: `.btn-sm` and `.dropdown-item` get the
    44px floor as the base, and `@media (min-width: 576px) and (pointer: fine)`
    sets them back to `display: inline-block` / `block` with `min-height: 0`
    (and `min-width: 0` on `.btn-sm`). This replaces
    `@media (pointer: coarse), (max-width: 575.98px)`.
  - `.about-facts` (and its `feature:about` markers), `.view-cards`,
    `.card-span`, `.view-split`, `.view-aside`, `.mcp-clients`,
    `.theme-layout`, `.theme-edit-body` / `-aside` / `-main`, `.theme-list`,
    `.theme-colors`, `.theme-choices`, `.theme-choice` and `.settings-label`'s
    own flex rule are removed. In their place, after `.view .card-title`'s
    measure rules: `@media (min-width: 1400px) { .aside-sticky { position:
    sticky; top: calc(var(--app-navbar-height) + 1rem); } }`.
  - The scroll margin rule is `.view .card { scroll-margin-top: ... }`.
  - The stacked phone tables comment gains a `phone-only:` paragraph; the query
    itself is unchanged.
- `static/index.html`:
  - Files: the `.view-split` div and the `view-aside` class go; Upload is a
    plain card above the Files card, its contents after the `h3` wrapped in
    `<div class="row"><div class="col-md-8 col-xl-6">` so the picker does not
    stretch across the card.
  - About: `<dl class="row mb-0">`, each `dt` `col-sm-4 col-lg-3`, each `dd`
    `col-sm-8 col-lg-9 text-break`.
  - MCP: `#mcp-clients` is `class="d-flex flex-wrap gap-2"`.
- `static/js/themes_editor.js`: a `colorGrid` constant (`row row-cols-1
  row-cols-sm-2 row-cols-xxl-3 g-3`) is the class of the base, fine and button
  color groups, the button colors wrapped in a `div.mt-3`; the editor body is
  `row g-4 align-items-start` with the aside `col-12 col-xxl-4 order-xxl-last
  aside-sticky` and the main `col-12 col-xxl-8`; the theme list and the editor
  are `row g-3 align-items-start` with `col-12 col-md-4 col-xxl-3` and `col-12
  col-md-8 col-xxl-9`; the theme list is `d-flex flex-column gap-1`, the
  choices `d-flex flex-wrap row-gap-2 column-gap-4`, each choice `d-flex
  flex-column gap-1`.
- `static/js/settings.js`: the setting label is `form-label settings-label
  d-flex flex-wrap align-items-center gap-2`.
- `app/tests/test_frontend_rules.py`: new, copied whole.
- `references/frontend.md` (skill only): new "Hard rules" section; Desktop
  layout and CSS structure rewritten in Bootstrap's terms.

**Test:** the new test passes. At 375px every screen is one column with no
sideways scroll; tables stack as cards. At 1440px Files shows Upload above a
full-width table; Appearance shows the theme list beside the editor, and from
1400px the preview to the right of the colors, staying in view while they
scroll. About lines its facts up in two columns from 576px.

**The API reference is written from the code: `config/openapi.json`, `config/mcp.json` and a new `config/api.md`.**

Nothing in `config/` is edited by hand any more. Each handler declares its docs
once with `doc()` in an `app/routes/<area>_api.py` beside it, with TypedDicts
for its body and reply; `scripts/api_docs.sh` (`python -m app.apidocs`) writes
the three files, byte for byte what the Go template writes. The template's
`openapi.json` is the old one regenerated: same content, keys sorted, `required`
lists sorted, nullable numbers as `"type": [T, "null"]`, and `x-feature` kept on
paths. A few things the old file had wrong are fixed: `Me` gains
`files_enabled`, `invite_links_enabled` and `webhooks_enabled`; `Session` gains
`label` and `ip_name`; `SettingsResult`'s lists may be null.

- `app/apidocs/` (`__init__`, `__main__`, schema, generate, markdown, check): new, copied whole.
- `app/routes/*_api.py` (22 modules, one per area, `schemas_api.py` for the
  shared shapes): new, copied whole. An app's own routes need a doc() too.
- `app/tests/test_api_docs.py`: new: every route documented, and the three
  files current.
- `app/tests/route_support.py`: `request()` passes each reply to the new
  `check_reply`, which holds every 2xx JSON reply against its docs.
- `app/tests/test_mcp_parity.py`: `operations()` takes the spec built from the
  code; the manifest test moves to `test_api_docs.py`.
- `app/tests/test_openapi.py`: the route-table test goes (replaced above).
- `app/mcp/manifest.py`: `main()` and `spec_or_none()` go; the description names `api_docs.sh`.
- `scripts/api_docs.sh`: new. `scripts/mcp_json.sh`: removed.
- `config/api.md`: new, generated. `config/openapi.json`, `config/mcp.json`: regenerated.
- Comments naming `mcp_json.sh` or a hand-written spec: `app/core/assets.py`,
  `app/routes/openapi.py`, `mcp_manifest.py`, `mcp_tools.py`, `app/mcp/registry.py`.

An app with routes of its own: `test_every_route_is_documented` names each one
without docs. Write their doc() calls from the app's old `openapi.json` entries
(same summary, fields and limits), run `scripts/api_docs.sh`, and compare the
new spec with the old.

**Test:** `scripts/api_docs.sh`, then `python -m unittest discover app/tests`
passes, and a second `scripts/api_docs.sh` changes nothing.

**Upgrade `keys-manage-accounts`: API keys and MCP agents can make accounts, login links and invite links, and sign devices out; revoking a key voids the links it made.**
Marks: `void_links_minted_by_key`, `minted_by_key`

`RequireSession` comes off the account, login-link, device and invite-link
routes, so an admin key (and the matching MCP tools) can create, rename,
re-role and delete accounts, reset two-factor, hand out and cancel login links,
manage invite links, and list or end an account's sessions; any key can list
and end its own sessions and make its own account a login link. Key
management, your own password/PIN/two-factor, other people's files and the
owner's screens stay browser-only. Two rules keep it contained: a key whose
role is below its account's may not make its own login link, and every login
link and invite link records the key that made it (an invite link a key grows,
switches on or restores becomes that key's), so revoking or deleting the key
voids the ones still usable. The MCP login-link tools answer with a full
`login_url`; the HTTP routes still answer with `login_path`.

- `app/models/login_tokens.py`: `LoginToken.minted_by_key` and
  `LinkOptions.minted_by_key` (default `""`, stored as `minted_by_key`),
  passed through by `issue_login_link`; new `void_links_minted_by_key(tx,
  key_id)` before `delete_login_tokens_for_user`, its invite-link half in a
  `feature:invite_links` block.
- `app/models/invite_links.py`: `InviteLink.minted_by_key`;
  `issue_invite_link`, `set_invite_link_limits`, `switch_on_invite_link` and
  `restore_invite_link` gain a last `minted_by_key: str = ""` and set it when
  non-empty; new `revoke_invite_links_minted_by_key(tx, key_id)`.
- `app/models/api_keys.py`: imports `login_tokens`; `revoke_api_key` and
  `delete_api_key` run in `store.transaction()` and call
  `login_tokens.void_links_minted_by_key` in it.
- `app/core/security.py`: new `Actor.key_id`; `RequireSession`'s docstring
  rewritten.
- `app/routes/__init__.py`: the `sessions_only`, `admin_sessions` and
  `admin_invite_sessions` groups go; their routes move to `signed_in`,
  `admins` and `admin_invites`, and the comments are rewritten.
- `app/routes/admin.py`, `account.py`, `sessions.py`, `invite_links.py`: each of
  those handlers keeps only reading the request and calls a new synchronous
  helper through `run()` that raises `Refused` (`create_user_checked`,
  `reissue_login_checked`, `cancel_login_link_checked`, `rename_user_checked`,
  `set_user_role_checked`, `delete_user_checked`, `reset_two_factor_checked`,
  `create_my_login_link_checked`, `cancel_my_login_link_checked`,
  `my_session_rows`, `user_session_rows`, `label_one_checked`,
  `revoke_one_checked`, `revoke_others_checked`, `revoke_user_session_checked`,
  `create_invite_link_checked`, `rename_invite_link_checked`,
  `set_invite_link_limits_checked`, `switch_on_invite_link_checked`,
  `delete_invite_link_checked`, `restore_invite_link_checked`). Webhooks in
  them go through `request.app.state.webhooks.emit` directly.
  `admin.link_options` raises `Refused` and sets `minted_by_key` from
  `actor.key_id`; `create_my_login_link_checked` refuses a key whose
  `actor.role != actor.user.role`. In `sessions.py`, `_target_of` takes the
  parsed id and raises `Refused`, `_name_rows` is synchronous, and a new
  `current_session_id(request)` is `""` through a key.
- `app/routes/mcp_tools_accounts.py`: new, copied whole; `mcp_tools.build_registry`
  imports it and calls `mcp_tools_accounts.register(registry)` after the
  appearance tools, before files. Its header and `admin_revoke_access`'s
  description change.
- `app/routes/*_api.py`: those routes lose `access=SESSION_ONLY` (drop the
  import where unused); `cancel_my_login_link` and `cancel_login_link` lose
  their `mcp_http`.
- Tests: `test_an_admin_key_cannot_change_an_account`,
  `test_a_key_cannot_reopen_or_grow_a_link`, `test_needs_a_session` and
  `test_a_key_cannot_name_a_device` are replaced by tests that the key can,
  plus `test_only_a_full_role_key_makes_its_own_login_link`,
  `test_revoking_a_key_voids_the_links_it_made`,
  `test_deleting_a_key_switches_off_the_invite_links_it_made` and
  `test_account_tools`; `AdminSessionTest.test_the_routes_refuse` checks the
  user-scoped key. An app with its own tests that expect 403 from these routes
  for a key flips them.
- `config/`: run `scripts/api_docs.sh`.
- `SKILL.md`, `references/architecture.md` (skill only): "Why a key cannot
  create credentials" becomes "Keys and the ways in they hand out".

**Test:** `python -m unittest discover app/tests` passes. With an admin key,
`POST /api/admin/users` answers 201 and its `login_path` signs in; revoking the
key, a second such link no longer does. The admin's user-scoped key gets 403
from `POST /api/account/login-link`. Over `/mcp`, `admin_create_user` answers
with a `login_url`.

## After 2028ee4

The Claude Code command on the MCP card now adds the server with `--scope user`,
so it is set up for every project, not just the folder it was pasted in.

- `static/js/mcp.js`: in `snippet()`, the `claude_code` case returns
  `"claude mcp add --scope user --transport http " + ...`.

**Test:** on Account, the MCP card with Claude Code picked shows
`claude mcp add --scope user --transport http <name> <url> --header ...`.

## After 981a796

**Upgrade `logs-date-centred`: the Logs date button sits in the middle of the search bar.**
Marks: `dropdown-center log-date-picker`, `justify-content-md-end`

The search field stays on the left and Live/Prune move to the right end, with
the date button centred between them; its calendar opens centred under it.
On a phone the three stack, the buttons centred. Bootstrap columns only, no CSS.

- `static/index.html`: in `#logs-search-form` (still `row g-2
  align-items-end`) the field's column becomes `col-md`. The
  `.log-date-picker` dropdown moves out of the `.row-actions` div into its own
  `col-md-auto text-center` column between them, and gains `dropdown-center`.
  That div, now holding only `#logs-live` and `#logs-prune`, becomes
  `col-md row-actions justify-content-center justify-content-md-end`. The two
  `col-md` columns being equal is what centres the button.

**Test:** at 1400px wide the date button is centred in the Logs card, Live and
Prune at its right edge; the calendar opens centred under the button. At
375px the field, the date button and Live/Prune stack, the buttons centred.

**Upgrade `theme-mode-colors`: every theme has light and dark colors, Light and Dark are one theme called Default, and WSU dark is WSU switched to dark.**
Marks: `setMode(`, `modeFields`, `id: "default"`, `def _colors(`

The Light/Dark switch on a theme used to change only the mode, leaving its
light colors on a dark page. Now a theme can keep its colors for the mode not
in use (a light theme's `dark`, a dark theme's `light`) and the switch swaps
them in; switching back brings the old ones back. Every built-in carries both,
so the separate Light, Dark and WSU dark built-ins are gone: Default (first,
light) and nine others, 10 in all (was 12).

- `static/js/theme.js`: `builtIn` is replaced whole -- `default` first
  (light, with `dark`), and each of the others with its other mode's colors
  (`dark` on the light ones, `light` on midnight, slate, cerise); `wsu` takes
  the old WSU dark colors as its `dark`. `copy()` copies `light`/`dark`; new
  `modeFields` and `setMode( theme , mode )`; `current` starts `"default"`.
  `restore()` reads a kept `"light"` or `"dark"` (an id from before) as
  Default in that mode. `keep()` treats Default in light as plain. Without
  `appearance`: new `shown`, and `set`/`pick` take a mode and build Default
  in it; `watchToggle` reads `shown.mode`. Comment tweaks in the header and
  `derived()`.
- `static/js/themes_editor.js`: the mode radio calls the new `actions.mode`,
  which runs `Theme.setMode` on the edited copy.
- `scripts/check_themes.js`: also checks each built-in switched to its other
  mode.
- `app/models/themes.py`: new `_colors()` checks one mode's colors; `check()` uses it for the theme and for the kept `light`/`dark` (the one for the mode in use is dropped). `app/tests/test_theme_routes.py`: three refused shapes and a kept-`dark` case in `test_bad_shapes_are_refused`.
- `config/openapi.json`: the `Theme` schema gains `light` and `dark`.
- `config/language.yaml`: `theme.preset_light`, `preset_dark` and
  `preset_wsu_dark` go; `theme.preset_default: "Default"` comes in.

**Once, for this app's data (not a template change), only with
`appearance`:** saved lists keep what they had. Look at the admin's defaults
(meta `theme_defaults`) and each account's `themes` and `theme_id`. Nothing
saved anywhere: nothing to do. Otherwise ask the owner, then mend them once --
by a migration appended to this app's own migrations list, or by hand with the
server stopped (snapshot the database first). In each saved list:

- `light` and `dark` become one `default`: `light`'s theme (name "Default"
  unless renamed) with `dark`'s colors (`accent`, `second`, `background`,
  `surface`, `overrides`) as its `dark`. `wsu` and `wsu_dark` the same way: the
  gold-on-black colors are `wsu_dark`'s own while its `mode` is `dark`, else
  its `dark` set if it has one, else its own. Names and button styles stay with
  the theme that is kept. A pair missing one half is left alone.
- Each other built-in by id (ocean ... cerise) that keeps no colors for its
  other mode, or keeps a copy of its own (switched to Dark and back before
  this), gets the built-in's.
- An account whose `theme_id` was `dark` or `wsu_dark` gets `default` or
  `wsu`; if that account has its own list, that theme is also switched to dark
  (its light colors move to `light`, the dark ones on top), so it looks as it
  did. `light` becomes `default`.

"Restore the built-in themes" does the same for the defaults, at the cost of
any edits. Apps without `appearance` keep nothing on the server: a browser's
kept `"light"`/`"dark"` is read by `restore()`, and a kept whole theme from
before paints as it was until the button is pressed.

**Test:** `node scripts/check_themes.js` says `ok: 10 themes`; `python -m unittest app.tests.test_theme_routes`
passes. On Appearance the list starts with Default and has no Light, Dark or
WSU dark. Edit WSU and press Dark: gold on black with dark green cards; Light:
green on off-white again. Do the same on Ocean (dark teal page) and Midnight
(press Light: purple on pale lavender). Undo after each puts the other back.
Without `appearance`: a fresh browser opens light; the navbar button goes dark
and back, and the choice survives a reload.

## After ceb3221

**Upgrade `mcp-parity`: every route a key may call has an MCP tool, `config/mcp.json` lists them, and the MCP card links it.**
Marks: `x-mcp-http`, `mcp_url`, `mcp-spec-link`, `files_start_upload`, `test_every_key_route_is_an_mcp_tool`

The rule is now "whatever a key can do over HTTP, an agent can do through
`/mcp`": 17 new tools (`rename_account`, `set_shortcuts`, `set_themes`,
`set_theme`, `admin_get_theme_defaults`, `admin_set_theme_defaults`, and for
files `files_list`, `files_get`, `files_start_upload`, `files_finish_upload`,
`files_download_url`, `files_rename`, `files_delete`, `files_restore`,
`my_storage`, `admin_list_files`, `admin_storage`). File bytes still go over
`/api/files` with the same key; the tools answer the addresses. Route guards
are unchanged: nothing a key could not do before.

- `app/mcp/registry.py`: `Tool.route`, `Registry.tools()`; the docstring
  states the rule. New `app/mcp/manifest.py` (`python -m app.mcp.manifest`).
- `app/routes/helpers.py`: `Refused` (with `Refused.internal`) and
  `restore_refusal`, which `restore_refused` now calls.
- Handlers split into a synchronous helper both doors call, same answers as
  before: `rename_checked` (account.py), `set_shortcuts_checked`
  (shortcuts.py), `set_my_themes_checked`, `set_my_theme_checked`,
  `theme_defaults`, `set_theme_defaults_checked` (themes.py), and in files.py
  `my_storage_row`, `all_storage_row`, `my_file_rows`, `all_file_rows`,
  `create_file_checked`, `get_my_file_row`, `finish_file_checked`,
  `rename_file_checked`, `delete_file_checked`, `restore_file_checked` (and
  `_remove` is now synchronous). An app that changed one of these handlers
  keeps its change inside the helper.
- `app/routes/mcp_tools.py`: `route=` on every tool, the new tools,
  `_shared()`. An app's own tools need a `route` too, or the parity test
  fails: add it, or an `x-mcp-http` reason on the operation.
- `app/routes/account.py`: `mcp_url` in `/api/me` and `mcp_url()`.
- `app/core/assets.py`: `MCP_MANIFEST`. New `app/routes/mcp_manifest.py`,
  routed at `GET /api/mcp.json` (`RequireLogin`, `RequireMCP`) in
  `app/routes/__init__.py`. New `config/mcp.json` (generated) and
  `scripts/mcp_json.sh`. Run it in the app after merging (its own tools then
  appear in the file) and commit the result.
- `config/openapi.json`: `/api/mcp.json`; `x-mcp-http` on logout,
  `logs/events`, `openapi.json`, `mcp.json`, `/mcp`, `/metrics`, the file
  chunk route and both login-link cancels; `Me.mcp_url`. Fixed: invite link
  `rename`, `limits` and `switch-on` listed `apiKey` but need a session.
- `static/index.html`: `mcp-spec-line` on the MCP card, `about-mcp-*` on
  About. `static/js/mcp.js` and `about.js` fill them. `language.yaml`:
  `mcp.spec_text`, `mcp.spec_link`, `about.mcp_reference`, `about.mcp_link`.
- Tests: new `app/tests/test_mcp_parity.py` (every key route has a tool or a
  reason; the spec's `security` matches the guards; `config/mcp.json` is
  current; `/api/mcp.json` signed in only; `mcp_url`; a file up and down
  through the tools and HTTP).

**Test:** `python -m unittest discover app/tests` passes (an app route with no tool fails
here, naming it). `scripts/mcp_json.sh` leaves `config/mcp.json` unchanged.
Account, MCP card: "What an agent can call: MCP reference (mcp.json)" opens
`<repo>/blob/HEAD/config/mcp.json`, or `/api/mcp.json` with no repo. With an
MCP client, `files_start_upload`, a curl of the piece to `chunk_url`, then
`files_finish_upload` makes a file that downloads intact.

## After 99445cc

**Upgrade `theme-buttons`: every Bootstrap button is drawn in the theme, and each theme has a button style.**
Marks: `--app-btn-radius`, `btnDanger`, `buttonChoices`, `theme-preview-buttons`

Until now only `btn-primary`, `btn-outline-primary`, `btn-outline-secondary`
and `btn-link` followed the theme; danger, success, warning, info, secondary,
light and dark (solid and outline) were stock Bootstrap. Now each has a fill,
label and outline color worked out per theme (readable, overridable), and a
theme can carry `button: { shape , weight , depth , case }`. Left out (as
in every built-in theme) it is `buttonDefault`: rounded corners, normal
weight, raised, as written -- so buttons change shape in every app that takes
this, not just their colors. The Appearance editor gains a Buttons
section and its preview shows every variant as real buttons.

- `static/js/theme.js`: `variants`, `semantic`, `buttonHarmony`,
  `buttonDefault`, `buttonChoices`; `button`, `buttonStyle`, `buttonField`,
  `asFill`; `derived()` adds `btn<V>`, `btn<V>Fg`, `btn<V>Text`; `apply()` sets
  the shape properties; `copy()` copies `button`; `keep()` compares it; a loop
  after `Theme` adds the new `vars` and `pairs`. Take the file whole if the app has not changed it.
- `static/css/style.css`: `--app-btn-*` tokens in both `:root` blocks; the
  token mapping selector gains `.theme-preview[data-bs-theme]`; a
  `.btn-<v>`/`.btn-outline-<v>` block per variant and the `.btn` shape rules
  before `.btn { --bs-btn-focus-box-shadow`; `.theme-preview-button` is
  replaced by `.theme-preview-buttons`, `.theme-choices`, `.theme-choice`.
- `static/js/themes_editor.js`: `colorLabel`, `checkLabel`, `actions.button`,
  `choiceGroup`, the Buttons section in `editPane`, and `preview()` drawing
  real buttons. Take the file whole if the app has not changed it.
- `app/models/themes.py`: button choices checked (`button`), and `btn<V>`, `btn<V>Fg`,
  `btn<V>Text` added to the override names.
- `config/language.yaml`: `undo.theme_button`; under `theme:` the
  `buttons_*`, `button_*`, `variant_*`, `color_btn_*` and
  `check_button_variant`/`check_outline_variant` keys.
- `config/openapi.json`: `Theme` gains `button`; the `overrides` description
  names the button fields.
- "Colour" is spelled "color" everywhere, in what people read and in code:
  `language.yaml` keys `theme.colour_*` -> `theme.color_*` and
  `undo.theme_colour` -> `undo.theme_color` (and "Colours" -> "Colors" in the
  text); `Theme.colours()` -> `Theme.colors()`; style.css classes
  `.theme-colours`, `.theme-colour-row`, `.theme-colour-input` -> `.theme-color*`;
  `colourRow`, `colourLabel` in themes_editor.js; the model's `themeColour` /
  `_colour` helpers and error messages. An app's own code or language.yaml
  that uses the old names needs them renamed too (search the app for
  `colour`). Older entries below keep the names as they were then.
- Tests: `app/tests/test_theme_routes.py` (bad button choices refused; a button style and `btnDanger`
  kept; an empty `button` not stored). `scripts/check_themes.js` is unchanged
  and now covers the button pairs.

**Test:** `node scripts/check_themes.js` says `ok: 12 themes`. Every screen's
buttons are rounded and raised. On Appearance, pick WSU: the preview shows
every variant in WSU colors with Corners Rounded, Weight Normal, Depth Raised,
Letters As written selected. Switch Corners to Pill and Use the theme: buttons
on every screen (Users' row buttons, the danger buttons) are pill-shaped. Set
a danger fill to a pale color: the hard-to-read box names it, and Reset puts
the worked-out color back.

## After cce0220

**Upgrade `app-repo`: `app.repo` says where the source lives, and the API keys card links the API reference.**
Marks: `repo:`, `openapi_url`, `key-spec-link`

Three new `app:` keys in `config/defaults.yaml`, all `[live]`: `repo` (empty, or
an https repository address; a trailing `/` or `.git` is dropped), `description`
(one line, 500 characters at most) and `show_about` (see `about` below). The
API keys card gains one line under its description, "What a key can call: API
reference (openapi.json)", linking `<repo>/blob/HEAD/config/openapi.json` when
`app.repo` is set and this server's own `/api/openapi.json` otherwise. `scripts/scaffold.py` takes `--repo`.
webserver-upgrade keeps an app's own `app.repo` through its renders, like the port.

- `config/defaults.yaml`: the `repo` and `description` keys after `app.name`,
  then the `show_about` block in `# >>> feature:about`. Regenerate
  `config/config.example.yaml`.
- `app/core/config.py`: `AppSection` gains `repo`, `description` and `show_about` (`# feature:about`); `_valid_repo`, `clean_repo`, `repo_file`, and the three on `Config`. `app/core/config_live.py`: `live_config` copies them.
- `app/routes/account.py`: `me_row` gains `repo`, `description`, `show_about` (`# feature:about`) and `openapi_url` (`# feature:openapi`, from the new `open_api_url`), after `announcement`.
- `config/openapi.json`: the `Me` schema gains `repo`, `description`,
  `show_about` and `openapi_url` (strings, `show_about` boolean).
- `static/index.html`: the `feature:openapi` `#key-spec-line` paragraph after
  `api_keys.description`.
- `static/js/keys.js`: the `feature:openapi` block in `init` that fills
  `#key-spec-link` from `me.openapi_url`.
- `config/language.yaml`: `api_keys.spec_text` and `api_keys.spec_link`, in
  `# >>> feature:openapi`.
- Tests: `app/tests/test_config_live.py` (`test_repo_is_live_and_cleaned`), `app/tests/support.py` (a valid `app.repo` sample), `app/tests/test_about.py` (new).

**Test:** with `app.repo` empty, the API keys card's link opens
`/api/openapi.json`. Set `app.repo` to `https://github.com/you/app.git` in
Settings and reload: the link is
`https://github.com/you/app/blob/HEAD/config/openapi.json`. `http://...` or
`github.com/you/app` is refused with a message.

**Upgrade `about`: an About screen in the menu, switched on by `app.show_about`.**
Needs: `app-repo`
Marks: `about-panel`, `About.init`

A new screen, About, in the sidebar after Files, shown only while
`app.show_about` is on (off by default; the Settings screen has the switch).
It shows `app.description`, the running version, the repository link and the
API reference link (`feature:openapi`), each row only when it has a value. It
is all `feature:about`, a part every project has unless `--without about`.

- `scripts/scaffold.py`: `"about": ()` in `PIECES`.
- `static/js/about.js`: new, whole file.
- `static/index.html`: the About sidebar link after Files (`<!-- feature:about -->`),
  the `feature:about` `#about-panel` section after the Files screen, and
  `<script src="/js/about.js">` after `files.js`.
- `static/js/app.js`: `About.init( me ); // feature:about` after `Files.init`.
- `static/css/style.css`: the `feature:about` `.about-facts` block after
  `.view-description`.
- `config/language.yaml`: `nav.about`, and the `feature:about` `about:` section
  after `mcp:`.

**Test:** turn on Show About in Settings and reload: About appears in the menu
for every signed-in account, with the description, version, Source and API
reference rows. With `app.repo` empty the Source row is gone. Off again and
reloaded, the menu entry is gone and `#about` lands on Account. At 375px a
long repository address wraps instead of scrolling sideways.

## After b132ece

**Upgrade `mcp-card`: an MCP card on Account sets up Claude and other agents.**
Marks: `mcp-panel`, `mcp_enabled`, `Mcp.init`

A new card on Account, right after API keys, for connecting an agent to
`/mcp`. It shows the endpoint, lets you pick the client (Claude Code, Claude
Desktop, Other), makes an API key with the API keys card's
own create call, and shows the setup to paste for that client with the key
already in it: the `claude mcp add` command, Claude Desktop's config through
`mcp-remote`, or the plain JSON other clients read. Until a key is made there
the setup shows `YOUR_API_KEY`. The key is shown once, held only in the page,
and is listed under API keys like any other. Nothing new on the server beyond
one flag; the card is all `feature:mcp`, so an app without MCP gets none of it.

- `app/routes/account.py`: `/api/me` gains `"mcp_enabled": cfg.mcp_enabled,  # feature:mcp`, after
  `api_keys_enabled`.
- `config/openapi.json`: the `/api/me` schema gains `mcp_enabled` (boolean).
- `static/js/mcp.js`: new, whole file.
- `static/index.html`: the `feature:mcp` `#mcp-panel` section after the API
  keys card, and `<script src="/js/mcp.js">` after `keys.js`.
- `static/js/app.js`: `Mcp.init( me ); // feature:mcp` after `Keys.init`.
- `static/css/style.css`: the `feature:mcp` block (`.mcp-clients`,
  `.mcp-snippet`) after `.link-box code`.
- `config/language.yaml`: the `feature:mcp` `mcp:` section after `api_keys:`.
  An app that renamed itself in `app.title` gets that name, as a slug, as the
  server name in the setup.

**Test:** on Account, the MCP card sits under API keys and shows
`<origin>/mcp`. Each client button changes the hint and the setup, and the
key name follows until you type your own. Create key fills the real key into
the setup, shows the notice, and the key appears in the API keys table;
closing the notice puts `YOUR_API_KEY` back. The Claude Code command, run as
shown, lets `claude` list the app's tools. With `server.mcp: false` (or
`auth.api_keys: false`) the card is gone. At 375px the client buttons wrap
and nothing scrolls sideways.

## After 8232d6e

**Upgrade `desktop-layout`: screens lay out for a desktop by what they are.**
Marks: `.view-full`, `logs-date-button`, `#signed-in) {`

Each screen's desktop layout now follows what the screen is (the table in
`references/frontend.md`, "Desktop layout"). Tables get the whole width,
and a screen goes wider only together with a layout that uses the room.
Screens nobody has laid out keep their 60rem column and look exactly as
before. Three screens change:

- Appearance (`view-full`) shows the colours in two to four columns, with the
  preview and the hard-to-read warning beside them, staying in view.
- Files (`view-wide`) puts the list in the main column and Upload in a sticky
  aside on the right from 1440px. Below that, it is exactly as before.
- Logs (`view-full`) gives the day's log the whole width. The month calendar
  moves into a popup that opens from a date button in the search bar.

Phones look the same as before.

- `static/css/style.css`:
  - In `.app-main`, drop `max-width: 60rem` and `margin: 0 auto`, and add the
    `.app-main > :not(#signed-in)` rule after it.
  - Replace the `.view` block (from "A screen is its heading" to the
    `[role="search"]` rule) with the template's: the width tiers (default
    60rem, `view-narrow` 48rem, `view-wide` 80rem, `view-full` 120rem), the
    70ch prose rule, `.view-cards`, `.card-span`, `.view-split` /
    `.view-aside` (side by side from 1440px), and the search-input cap.
  - In `feature:appearance`, take the template's `.theme-layout` media rules,
    `.theme-edit-body` / `-aside` / `-main`, `.theme-colours` and
    `.theme-colour-row`, and delete the old under-576px `.theme-colours` rule.
  - In `feature:logs`, `.log-calendar` loses its `margin-bottom`, and
    `.log-cal-menu` is added.
- `static/js/themes_editor.js`: `colourRow` answers one element (label and
  controls together) instead of two cells, and its two callers append it.
  `editPane` puts the preview and the warning box in `.theme-edit-aside` and
  the colour sections in `.theme-edit-main`, both inside `.theme-edit-body`.
  An app that changed this file merges by hand.
- `static/js/logs.js`: `init` creates the date button's `bootstrap.Dropdown`
  (`autoClose: "outside"`, 16px from the window's edges). `pick` closes it and
  focuses the button for a pick made on the calendar, instead of focusing the
  picked cell. `renderCalendar` writes the day shown into `#logs-date-label`.
- `static/index.html`:
  - Appearance gets `view-full`.
  - Files gets `view-wide`, and its two cards go in
    `<div class="view-split">`, with `view-aside` on the Upload card.
  - Logs gets `view-full`, and the search field's column becomes
    `col-md-6 col-xl-4`. The `.log-calendar` block moves out of the day card
    into a `.dropdown.log-date-picker` before `#logs-live`: a
    `#logs-date-button` toggle (with a `#logs-date-label` span) and a
    `.dropdown-menu.log-cal-menu` holding the calendar. `#logs-empty` and
    `#logs-day` stay in the day card.

An app's own screens keep their 60rem column. Each one can be given a
desktop layout later by deciding what it is, using the guide's table, and
looking at it.

**Test:** at 1600px wide:

- Appearance shows the theme list, the colours in two or more columns, and
  the preview beside them, still in view after scrolling down. Changing a
  colour to something unreadable shows the warning beside the colours, and
  Ctrl+Z puts it back.
- Files shows the list on the left and Upload on the right.
- Logs shows the day's log across the whole card. The date button opens the
  calendar; the month arrows leave it open; picking a day closes it, shows
  that day, and puts the new date on the button.
- Account, Shortcuts and Users are unchanged.

At 1280px, Files looks as it did before. At 375px, every screen is one column
with no sideways scroll, Files shows Upload first, and the calendar popup
stays inside the screen.

## After 990d33f

**`static/js/api.js`, the admin theme defaults:** `themeDefaults()` and
`setThemeDefaults()` sat inside the `feature:files` block, so an app built or
updated without `files` lost them. Its Appearance screen then failed at sign-in
with `Api.themeDefaults is not a function`, and the page stayed on the spinner.
They now sit in the `feature:appearance` block after `setTheme`. An app without
`files` that took `editable-themes` adds the two lines there by hand, unless it
already has them. An app with `files` needs nothing.

**Test:** in an app without `files`, sign in: the signed-in screens load, and
an admin's Appearance screen shows the "Defaults for everyone" tab.

## After 3d4ff05

**Upgrade `editable-themes`: Themes are kept on the account, editable, with admin defaults.**
Marks: `themes_editor.js`, `Theme.builtIn`, `/api/admin/theme-defaults`, `--app-text`

The Appearance screen was a row of fixed presets remembered in one browser.
Now each person has their own list of themes on their account -- use, new,
duplicate, rename, delete -- and edits any colour with a colour picker: the
mode, the four base colours, and every colour worked out from them (text,
links, borders, tints, sidebar...), each with a Reset back to the readable one
and a warning for text that falls under 4.5:1. Admins get a "Defaults for
everyone" tab: the list everyone starts from. People who have not changed
their own list follow it, later edits included; the first change someone
makes saves the whole list as theirs, and "Go back to the defaults" undoes
that. Light is still the first theme and the first-load default.

Server: add `app/models/themes.py`, `app/routes/themes.py` (+ `app/tests/test_theme_routes.py`) whole; add `themes` / `theme_id` on `User` in `app/models/users.py`; in `app/routes/account.py` (`me_row`) answer
`themes`, `themes_custom` and `theme_id`; in `app/routes/__init__.py` add
`POST /api/account/themes`, `POST /api/account/theme`, and
`GET`/`POST /api/admin/theme-defaults` (admin group). `config/openapi.json`:
take the four paths, the `Theme` schema, and the three new `Me` properties.

Frontend: take `static/js/theme.js` and `static/js/themes_editor.js` whole, and
`scripts/check_themes.js`. `Theme.presets` is now `Theme.builtIn`, each `key` is
now `id`, `Theme.render` is gone (`ThemeEditor.init( me )` in `app.js` instead),
and `localStorage["theme"]` now holds the whole theme as JSON (an old preset
key is still read). An app that added its own presets moves them into
`builtIn` with `id` for `key`. In `static/js/api.js` add `setThemes`,
`setTheme`, `themeDefaults`, `setThemeDefaults`. In `static/index.html` take
the Appearance section (tabs, `#theme-editor-mine`, `#theme-editor-defaults`)
and the `themes_editor.js` script tag. In `static/css/style.css` add
`--app-text` to both `:root` blocks and `--bs-body-color: var(--app-text);` to
the hand-on block, and take the `feature:appearance` block. In `language.yaml`
take the `theme:` block and the `theme_*` labels under `undo:`.

**Test:** Pick a theme, reload, and sign in from another browser: it follows.
Make a new theme, duplicate, rename and delete one, undoing each. Set Links to
the card colour under Fine-tune: the row and a box flag it, and Reset brings
back the readable colour. As an admin, duplicate a theme on "Defaults for
everyone": a user who never changed their list sees it at once; a user who
did, does not; that user's "Go back to the defaults" brings it. A fresh
browser still opens light.

**Upgrade `steady-scroll`: Nothing moves under the reader.**
Marks: `Dom.steady`, `Dom.swap`, `Dom.reveal`, `scrollbar-gutter`

A press no longer makes the page jump. Before, toggling a kind button on Logs
("System", "Sign-in") cleared the day, waited for the server, and filled it
again, so the page shrank for a moment and the scroll position was lost. Live did
the same every two seconds and threw away loaded "Load more" pages.

Now every press goes through `Dom.steady`, which keeps the pressed button (or what
replaced it) at the same spot on screen. New content is built first and put in
with `Dom.swap`, which never lets the page shrink. Logs flips its kind buttons in
place, reads a day's first page before showing it, and Live adds only the new
rows above the ones being read. Deliberate scrolls (login link box, webhook
secret, error banner, Settings jump links, changing screen) go through
`Dom.reveal` / `Dom.movedOnPurpose`, so the guard stands back for them. A dev
build warns `[steady]` in the console when it had to correct.

Take `static/js/dom.js`, `pager.js` and `logs.js` whole. In `app.js`,
`sessions.js` and `webhooks.js`, each `scrollIntoView( { block: "nearest" } )`
becomes `Dom.reveal( element )`. In `nav.js` `render()`, the card scroll is
`Dom.reveal( card , "start" )` and the `scrollTo( 0 , 0 )` follows
`Dom.movedOnPurpose()`. In `settings.js` `jumpTo()`, call `Dom.movedOnPurpose()`
before `window.scrollTo`. In `jobs.js` the rows go in with `Dom.swap`. In
`shortcuts.js` the two refocus calls pass `{ preventScroll: true }`. In
`style.css`, add `html { scrollbar-gutter: stable; overflow-anchor: auto; }`
above `#error-banner`. An app's own screens should follow the rules in
"Nothing moves under the reader" in `references/frontend.md`: in particular, a
`Dom.clear` followed by an `await` and a fill becomes fetch, build, `Dom.swap`,
and its own `scrollIntoView` calls become `Dom.reveal`, or `Dom.steady` will
undo them.

**Test:** On Logs, scroll partway down a long day and toggle System, Sign-in and
Request a few times: the kind buttons stay put and nothing jumps. Pick another
day on the calendar while scrolled: the calendar stays put. With Live on and a
"Load more" page open, make requests elsewhere: rows being read stay where they
are and the loaded pages remain. Create a login link from a row far down Users:
the link box still comes into view. No `[steady]` warnings in a dev build's
console while doing this.

**Upgrade `logs-calendar`: Logs shows one day and a calendar to pick others.**
Marks: `log-calendar`, `log-cal-grid`, `logs.day_empty`

The Logs screen no longer lists every day on disk, which grew without end. Its
days card shows a month calendar and one day under it: today unless another
date is picked. Dates with entries are shaded, a red dot marks a day with
errors, and while searching only matching dates can be picked and the screen
moves to the newest match. The server is unchanged.

Take `static/js/logs.js` whole. In `static/index.html`, take the inside of the
Logs days card (the `.log-calendar` block, `#logs-empty`, `#logs-day`; the old
`#logs-days` is gone). In `static/css/style.css`, take the `feature:logs` block
(`.log-days` is gone, `.log-cal-*` is new). In `language.yaml` under `logs:`,
`empty` is gone and `calendar_label`, `prev_month`, `next_month`,
`today_button`, `day_button`, `day_matches` and `day_empty` are new. An app's
own code that read `#logs-days` or `details.log-day[open]` must follow.

**Test:** Logs shows only today, open, with today ringed and picked on the
calendar. Picking a shaded date shows that day; Load more, Download and Delete
day still work, and deleting returns to today. Searching `status:5xx` leaves
only matching dates pickable. No horizontal scroll at phone width.

**Upgrade `account-cards`: One Account screen, and a card per job on every screen.**
Marks: `card-collapse`, `sessions-card`, `sessions-open`, `account.profile_heading`

Password, PIN, Two-factor and API keys are no longer screens. They are cards on
Account, which now reads: your name, sign in on another device, password, PIN,
two-factor, API keys, where you're signed in (folded away until opened,
remembered in this browser, fetched only while open), sign out. Their sidebar
links and the `nav.pin`, `nav.password`, `nav.two_factor` and `nav.api_keys`
keys are gone. `#password`, `#pin`, `#two-factor` and `#api-keys` still work:
`Nav.moved` opens Account and scrolls to the card.

Every screen changes shape. `<section class="card view">` becomes
`<section class="view">` holding an `<h2 class="view-title">`, an optional
`<p class="view-description">`, and one `<section class="card">` per job with an
`<h3 class="card-title">`. Users, Invite links, All API keys and Webhooks split
their create form from their list. Files splits upload from the list. Logs
splits search, address names (a folding card) and the days. The user-sessions
and webhook-deliveries panels become cards. Element ids are unchanged, so screen
JS only needs the edits listed here.

Take the signed-in `<section>` and the sidebar of `static/index.html` whole. Take
the `.view` and `.card-collapse` rules in `static/css/style.css`, `moved`,
`card()` and the scroll in `render()` in `static/js/nav.js`, and `init`,
`savedOpen`, `saveOpen` and the guard at the top of `refresh` in
`static/js/sessions.js`. In `language.yaml`, take `account.profile_heading`,
`account.logout_description`, `admin.create_heading`/`list_heading`,
`files.upload_heading`/`list_heading`, `invite_links.create_heading`/`list_heading`,
`admin_keys.list_heading` and `webhooks.create_heading`/`list_heading`, each
under its feature. An app's own screens become views of cards the same way. Any
of its own code that styled `.card.view`, or looked for a screen's `h2`, must
follow the new shape.

**Test:** Account shows the cards in order, and a feature that is off has no
card. "Where you're signed in" starts shut, loads when opened and stays open
after a reload. `#two-factor` lands on Account at that card. Users, Webhooks,
Files and Logs show separate cards, with no horizontal scroll at phone width.

## After 3f84d17

**`docker/run.sh`, the settings-changed notice:** the `diff … | sed …` line now
ends in `|| true`. `diff` exits 1 whenever the `docker:` settings changed, which
is the only time the line runs, so under `pipefail` the script used to print the
was/now lines and stop with status 1, after building the image and before
replacing the container. An autodeploy reported a failed deploy; by hand it
stopped with no error.

**Test:** deploy once, change `docker.memory` in `config/config.yaml`, and run
`docker/run.sh` again: it prints the was/now lines, replaces the container and
reaches `Ready:`.

**`docker/run.sh`, the data-directory marker:** `touch "${DATA_DIR}/${DATA_MARKER}"`
is now `|| true`, and the root container that chowns the data directory touches
the marker too. On Linux the second run used to stop there, because the first had
handed `data/` and the marker to uid 10001 and the host user could no longer touch
them.

**Test:** on a Linux host, run `docker/run.sh` twice: the second run gets past the
data-directory step and `data/.<slug>-data` exists. On macOS both runs still work.

## After b286bc2

**Navbar light/dark button:** an app with the Appearance screen no longer has
the navbar's light/dark button, since the screen already picks the theme. In
`static/index.html` the `#theme-toggle` button, in `static/js/app.js` the
`Theme.watchToggle` call, in `static/js/theme.js` the `watchToggle` method, and
in `language.yaml` `nav.theme_toggle` are now `feature:!appearance`. In an app
with `appearance`, remove all four together. An app without it keeps them.

**Test:** with `appearance`, the navbar has no moon/sun button and the
Appearance screen still switches themes, with no error in the console.

**Settings highlight class:** the class that marks a changed field on the
Settings screen is now `.settings-changed`, in `static/css/style.css` and
`static/js/settings.js`. Take both files' lines together. An app with its own
CSS for the class needs the same rename.

**Test:** change a field on the Settings screen: it is highlighted until saved
or changed back.

**`scripts/login.sh` and `login.bat`:** with nothing running they now print the
link and start the server in the foreground, where Ctrl-C stops it, instead of
detaching it. A running server still just gets a link. The old behaviour is
`--background`, so any automation of the app's own that calls `login.sh` with no
server up needs that flag, or it will not return.

**Test:** `scripts/login.sh` with the server stopped: the link works and Ctrl-C
stops the server. Run it again with the server up: it prints a link and exits.

**`static/js/pager.js`:** Load more is busy until its page is in, so a double
click no longer appends the same rows twice.

**Disable on the Users screen (`static/js/app.js`):** it now asks first, and
Disable and Enable both end with a toast. Add `admin.disable_confirm`,
`admin.disabled_toast` and `admin.enabled_toast` to the app's `language.yaml`,
reworded to match the app. An app that left the keys out would get an empty
question, which skips asking, and no toast.

**Test:** in a list long enough to page, double-click Load more: no row appears
twice. Disable a user: the question appears, Cancel changes nothing, and
confirming shows the toast. Enable them: the toast appears with no question.

**Saying when something worked (`static/js/app.js`, `pin.js`, `logs.js`, `files.js`):**
Revoke access, Reset 2FA, Delete day, Remove PIN and a finished upload now end with
a toast, and saving an unchanged name says so. Remove PIN and New link now ask
first, which is a change in behaviour to name in the report. New link's box says
whose link it is and scrolls into view: `App.showLoginLink` takes the name as a
second argument, so an app's own calls need it. Add `ui.unchanged`,
`admin.revoked_toast`, `admin.two_factor_reset_toast`, `admin.reissue_confirm`,
`admin.link_for`, `pin.clear_confirm`, `pin.cleared`, `files.uploaded` and
`logs.deleted` to `language.yaml`, reworded to match the app.

**Field errors beside the field (`static/js/dom.js`, `app.js`, `password.js`,
`pin.js`, `two_factor.js`, `join.js`, `settings.js`):** `Dom.fieldError`,
`Dom.clearFieldError` and `App.showFieldError` put a refusal about one field under
that field, with `aria-invalid` and `aria-describedby`, instead of in the banner.
The Settings screen uses them too, so its old problem text no longer survives a
failed re-save. `fields[ key ].problem` is gone from `settings.js`.

**Upgrade `reusable-login-links`: Login links that work more than once, with a chosen expiry.**
Marks: `live_login_links`, `multi_use_login_token_ttl_seconds`, `cancel-login-link`, `login_links.cancel_button`
Files: `static/js/login_links.js`, `app/tests/test_login_tokens.py`

A login link can now work once (still the default), up to N times (1-1000) or any
number of times, until a chosen expiry or never, always for the same account. The
create-user form gains Works and Expires selects, **New link** and **Sign in on
another device** open a dialog with the same two, and a user's row and the Account
screen show the live link with **Cancel link**. Take `app/models/login_tokens.py`
whole; its records gain `max_uses`, `unlimited` and `uses`, and old records still
read as once, so there is no migration. Callers move to `issue_login_link`:
`app/routes/admin.py` (`link_options`, `link_response`, `cancel_login_link`,
`login_link` on user rows) and `account.py` (`cancel_my_login_link`, `login_link`
in `me_row`), `app/manage.py` (`--uses`, `--expires`) and `app/core/bootstrap.py`
(`print_login_link` takes the link's info; `describe_seconds` is gone). Two new
routes, `POST /api/admin/users/{user_id}/cancel-login-link` and
`POST /api/account/login-link/cancel`, in `app/routes/__init__.py` and
`config/openapi.json` (plus the `LoginLink` schema and the new request and response
fields). New config key `auth.multi_use_login_token_ttl_seconds` (default 604800)
in `config/defaults.yaml`, `config.example.yaml`, `app/core/config.py` and
`config_live.py`. The printed banner now says `LOGIN LINK` rather than `ONE-TIME
LOGIN LINK`, so take the grep change in `docker/run.sh` with it;
`scripts/login.sh` and `login.bat` gain `--uses` and `--expires`. On screen,
`static/index.html` (the selects, `#my-live-link`, `#login-link-notice`,
`#my-link-notice` and the `login_links.js` script tag), `static/js/app.js` and
`static/js/api.js` change. In `language.yaml`, add the `login_links:` section and
`admin.reissue_heading`; `admin.link_notice` and `account.device_link_notice` now
take `{summary}`, and every string that said "one-time" or "unused login links"
is reworded (`app.tagline`, `signed_out.*`, `login_confirm.body`,
`account.device_description`, `admin.description`, `admin.reissue_confirm` and
the revoke, make-admin and disable confirms). An app that changed those strings
keeps its wording but must add `{summary}` to the two notices.

Disable, revoke access, promotion to admin and reissue now delete a link that
could still be used, not only an unused one. Without that, a reusable link that
had been used once would outlive all four, so do not take the model without it.

**Test:** create a user with Works 3 times: the link signs in three times and the
fourth is refused, and their row reads "Link: 2 of 3 used" after two. **New link**
with Any number of times and Never, use it twice, then **Cancel link**: it is
refused. Use a reusable link once, then disable and re-enable the account: the
link is refused. `python -m app manage reissue-login --user-id 2 --uses unlimited
--expires 7d` prints a banner saying so, and `scripts/login.sh 2 --uses 5` passes
the flag on.

**Upgrade `dismiss-boxes`: Close buttons on shown-once boxes and the error banner.**
Marks: `data-box-close`, `error-banner-text`

All six shown-once boxes get a close button, which also clears the value from the
page. The error banner stays until it is closed or replaced, where it used to
vanish after 12 seconds, and gains a copy button. Take the markup in
`static/index.html`, the click listener at the end of `static/js/dom.js`,
`App.showError` in `static/js/app.js`, and `ui.copy` in `language.yaml`. The banner
is now a `div` holding `#error-banner-text`, so an app's own code that writes to
`#error-banner` must write there instead.

**Test:** make a user and press New link: it asks, and the box names them. Close
the box. Remove a PIN: it asks, then a toast. Set a password with two different
entries: the problem shows under the confirm field and goes as you type. Cause an
error: the banner stays past 12 seconds, Copy works, and the close button hides it.

**Small fixes (`static/js/webhooks.js`, `sessions.js`, `pager.js`, `files.js`,
`keys.js`):** the previous endpoint's or person's rows no longer show while the next
one's load, through the new `Pager.reset`. Webhook deliveries scroll into view. A
drop during an upload now says so, with `files.drop_busy` in `language.yaml`. The
days field clears after a key is made. Two leftover comments about delete
confirmations that don't exist are gone from `language.yaml`.

**Accessibility (`static/index.html`, `static/js/dom.js`, `pager.js`, and every
screen with row buttons):** headers have `scope="col"`, and both `nav` elements have
names, from `nav.top_label` and `nav.sidebar_label`. `Dom.rowActions( name , buttons )`
groups a row's buttons under the row's name, in place of a bare `.row-actions` div.
In `logs.js` that `div` moves inside an `mb-2` wrapper, and in `files.js` the download
link loses `me-1`. `Pager.load` now puts the focus back after a redraw, so an app's
own table through `Pager` gets this for free.

**Upgrade `panel-buttons`: A close button on Webhook deliveries, and Copy on log entries.**
Marks: `webhook-deliveries-close`, `log-copy`

Take the deliveries heading in `static/index.html`, the listener in
`static/js/webhooks.js`, and the button in `appendEntry` in `static/js/logs.js`. Copy
uses `ui.copy`, so it needs `dismiss-boxes`' key if that was left out.

**Upgrade `keyboard-shortcuts`: A Shortcuts screen where each person changes every key, saved to their account, with keys shown for the OS they are on.**
Marks: `shortcuts-modal`, `Shortcuts.register`, `set_my_shortcuts`
Files: `static/js/shortcuts.js`, `app/models/shortcuts.py`, `app/routes/shortcuts.py`, `app/tests/test_shortcuts.py`

Take `static/js/shortcuts.js`, its `<script>` tag after `undo.js`, the `#shortcuts`
sidebar link, the `shortcuts` screen section and the modal in `static/index.html`, the
`Shortcuts.init()` call in `App.init` and `Shortcuts.signedIn( me )` in
`renderSignedIn`, `Api.setShortcuts`, the `pressed` helper in `Dom.editable`, the
`typeof Shortcuts` line in `Undo.onKey`, the `.shortcut-*` rules, `nav.shortcuts`,
`undo.shortcuts` and the `shortcuts` section of `language.yaml`, the `shortcuts`
field on `User` in `app/models/users.py` (and its `field` import's marker),
`shortcuts` in `me_row`, the route and import in `app/routes/__init__.py`, and
`/api/account/shortcuts` plus `Me.shortcuts` in `config/openapi.json`. An app that
had the earlier version drops its sidebar button (`shortcuts-button`,
`.sidebar-shortcuts`). An app with its own keys should move them into
`Shortcuts.register` so people can change them too. Nothing to migrate: an account
with no `shortcuts` uses the defaults.

**Test:** with two webhooks, open one's deliveries then the other's: the first's rows
never show under the second's name, and the close button works. Open a log entry and
Copy it. Press `/` on Users, and `?` anywhere. On Shortcuts, change search to
⌘K (Ctrl+K off a Mac): it works on Users, `/` no longer does, it is still there after a
reload and in another browser, and Ctrl+Z puts it back. Give Undo a key Help has and
accept the swap. Put every key back. Delete a row by keyboard and keep
tabbing: the focus stays in the table.

**Upgrade `row-menu`: A menu for row buttons, tables that stack on phones, and full-size taps.**
Marks: `row-menu-toggle`, `ui.more_actions`, `Pager.label`

`Dom.rowActions` keeps a row's first two buttons and puts the rest in a ⋯ menu, on
every screen width. A row with three keeps all three. Order an app's own rows with the
most used first. A button in the menu becomes a `.dropdown-item`, so an app that
restyles a row button through its class must stop. Below 576px each table row turns
into a card with its column names beside the values, through `Pager.label`, which
`Pager.load` calls by itself. An app's own table filled without `Pager` should call
`Pager.label( id )` after it. The Logs table is left alone. On touch screens `.btn-sm`
and menu items are now 44px, so an app's own layouts with small buttons need a look at
phone width. Take `static/js/dom.js`, `pager.js`, `jobs.js`, `webhooks.js`,
`static/css/style.css` and `ui.more_actions` in `language.yaml`.

**Test:** on Users, open the ⋯ menu on a row at the bottom of the table: it is not
cut off. Use Revoke access from it by keyboard: the focus returns to the ⋯ button.
At phone width, every table but Logs is cards, sort buttons still work, and no page
scrolls sideways.

**Upgrade `settings-tools`: A filter, jump links and Use default on the Settings screen.**
Marks: `settings-filter`, `settings.reset_button`

Take `static/js/settings.js`, the `.settings-tools` block in `static/index.html`, the
rules after `.settings-help` in `static/css/style.css`, and the new `settings` keys in
`language.yaml`. Use default fills the field in, and Save writes it, so nothing new
reaches the server. If a save fails on a field the filter is hiding, the filter clears.

**Test:** type `rate` in the filter: only matching settings and their jump links stay,
and a change made before filtering still saves. A jump link lands with the section's
heading in view. Use default appears only on a value that differs, marks the field as
changed, and writes nothing until Save.

**Brand colours (`static/js/theme.js`):** `ThemePalettes` keeps all ten Wright State
colours by name, and the two WSU presets now draw from it. Their colours are
unchanged. Take the block above `Theme`.

**Upgrade `theme-layers`: A second colour, layered cards and tinted chrome in every theme.**
Marks: `--app-second`, `check_themes.js`
Files: `scripts/check_themes.js`

Every preset gains `second`, for where you are: the active nav item, headings,
progress bars, info badges and info boxes. The main colour stays on buttons and links.
`Theme.colours( preset )` works out the rest, and the page, a card, a nested card
(`.app-nested`) and the navbar and sidebar each get their own shade. Take
`static/js/theme.js`, the new rules and the token block in `static/css/style.css`, and
the two `.app-nested` panels in `static/index.html`. An app's own presets need a
`second`, and need `accent` even for a plain mode. An app's own CSS using
`--app-accent` for a heading or the active nav item should move to `--app-second-text`
or `--app-second`. Forest's main colour darkened a little (`#28843b`) to pass contrast.
`.text-bg-primary` now follows the theme. It used to stay Bootstrap blue.
`.btn-outline-secondary` is stronger, because Bootstrap's grey was too faint on dark
cards, and `--app-border` is now drawn from the card rather than the page.
`scripts/check_themes.js` holds every preset to 4.5, and the tests run it when Node is
there.

**Test:** go through every theme on the Appearance screen: the active nav item and
headings take the second colour, buttons the main one, and a saved dark theme still
does not flash light. Opening with nothing saved is light.

**Upgrade `ip-names`: Nicknames for addresses and ranges.**
Marks: `BUCKET_IP_NAMES`, `ip-names-table`
Files: `app/models/ip_names.py`, `app/tests/test_ip_names.py`, `app/tests/test_ip_names_routes.py`

Names an address or a range on the Logs screen, so the log says who is who. Clicking
an address names it, and a list under the search manages them. The most specific name
wins, and `ip:` and free text search them. Names are applied as the log is read, so
the files do not change and old entries get names too. Downloads gain `ip_name` beside
`ip`. Only the owner sees names, on Logs and on Sessions. No migration: the bucket is
created at start. Take the model, the three routes under `/api/owner/logs/ip-names`
and their `config/openapi.json` entries, the `.log-ip` rules, the panel in
`static/index.html`, the changes to `static/js/logs.js`, `sessions.js` and `api.js`,
and the `logs.ip_*`, `logs.table_ip_*`, `undo.ip_name`, `errors.bad_ip_*` keys in
`language.yaml`. `logs.Query` takes the names as a second argument, and `Logger.download` takes a query.

**Test:** click an address in the log and name it, then try a range. Search `ip:` with
part of the name. A narrower range beats a wider one. Download a day: `ip_name` is
there and the file on disk has none. Sign in as someone else: their Sessions show no
names.

**Parts can be cut (`scripts/prune.py`, every template file):** the template now carries
markers saying which code belongs to which part, and `scaffold.py` removes them all, so
none reach an app. Some code moved so that parts can stand alone, with no change in
behaviour. An app from before this has no `pruned:` in its stamp, keeps everything it
has, and goes on getting fixes in all of it. The moves arrive as ordinary changes, so
expect conflicts where an app edited those files.
Cutting `backups` removes only the schedule: `manage backup` and `manage restore` stay in
every app.

**Plumbing `edit-helpers`: Dom.editable and Dom.form.**
Marks: `Dom.editable`, `inline-edit`

Shared helpers for editing
something in place or in a dialog. They need the `#form-modal` block from
`static/index.html`, the `.inline-edit` rules from `static/css/style.css`, and
`ui.save` and `ui.edit` in `language.yaml`.

**Upgrade `rename-keys`: Renaming API keys and changing their expiry.**
Needs: `api_keys`, `edit-helpers`.
Marks: `rename_my_key`, `undo.rename_key`, `rename_key:`

Four new routes
(`/api/keys/:id/rename` and `/expiry`, and the same under `/api/admin/keys`), so
take the key model and route changes and the `config/openapi.json` entries. On
screen, `static/js/keys.js` and `static/js/api.js` change, and All keys gains an
Expires column in `static/index.html`. Add `undo.rename_key` and the
`api_keys.expiry_*` keys to `language.yaml`.

**Test:** rename a key by clicking its name, then Ctrl+Z puts the old name back.
Press Expiry on a live key and enter 30: the date moves. An expired or revoked
key has no Expiry button. As a plain admin, the owner's keys have none either.

**Upgrade `edit-invites`: Editing invite links.**
Needs: `invite_links`, `edit-helpers`.
Marks: `switch-on`, `undo.rename_invite`, `rename_invite:`
Files: `app/tests/test_invite_links.py`

Three new routes under `/api/admin/invite-links/:id`
(`rename`, `limits`, `switch-on`), so take the invite model and route changes and
the `config/openapi.json` entries. On screen, `static/js/invites.js` and
`static/js/api.js` change. Add `undo.rename_invite` and the new `invite_links`
keys to `language.yaml`. A switched-off link can now be switched back on: an app
that promised its users otherwise should empty `invite_links.switch_on_button`
and take the route out.

**Test:** rename a link by clicking its label, then Ctrl+Z puts it back. Press
Edit, change Places, and leave the days blank: the expiry stays. Places below the
number joined is refused. Switch a link off, then Switch on: the same link joins
again.

**Upgrade `edit-webhooks`: Editing webhooks.**
Needs: `webhooks`, `edit-helpers`.
Marks: `rotate-secret`, `undo.rename_webhook`, `rename_webhook:`

Three new routes under `/api/owner/webhooks/:id` (`rename`,
`target`, `rotate-secret`), so take the webhook model and route changes and the
`config/openapi.json` entries. On screen, `static/js/webhooks.js` and
`static/js/api.js` change, and the secret box's notice in `static/index.html` gains
the id `webhook-secret-notice`. Add `undo.rename_webhook`, `undo.edit_webhook` and
the new `webhooks` keys to `language.yaml`. An app with its own events needs nothing
extra: the dialog offers what `/api/owner/webhooks/events` lists.

**Test:** rename a webhook by clicking its name, then Ctrl+Z puts it back. Press
Edit, change the address and tick one event: the row shows the new address, and
Undo restores both. An `http://` address is refused in the dialog. Press New secret:
it asks first, then the box shows a new secret, and the next test delivery is signed
with it.

**Upgrade `rename-files`: Renaming files.**
Needs: `files`, `edit-helpers`.
Marks: `rename_my_file`, `undo.rename_file`, `rename_file:`

Two new routes (`/api/files/:id/rename`, and the same under
`/api/admin/files`), so take the file model and route changes and the
`config/openapi.json` entries. On screen, `static/js/files.js` and `static/js/api.js`
change. Add `undo.rename_file` to `language.yaml`.

**Test:** rename a file by clicking its name, then Ctrl+Z puts it back. Rename it to
`a/b.txt`: the row shows `b.txt`. Download it: it has the new name and the same
contents. As an admin, Show everyone's files and rename someone else's.

**Upgrade `edit-users`: Admins editing a user's name and role.**
Needs: `edit-helpers`.
Marks: `set_user_role`, `role_changed_toast`
Files: `app/tests/test_admin_users.py`

Two new routes
(`/api/admin/users/:id/rename` and `/role`), so take the user and credential model
changes, the admin routes and the `config/openapi.json` entries. On screen,
`static/js/app.js` and `static/js/api.js` change. Add the `admin.make_*` keys and
`admin.role_changed_toast` to `language.yaml`. An app whose admin rights mean more
than the template's should check that "any admin may make an admin" suits it.

**Test:** on the Users screen, click someone's name, rename them, and Ctrl+Z puts it
back. Press Make admin: it asks first, and that person is signed out. Press Make
user on them: their next request is an ordinary user's. As a plain admin, another
admin's row has neither.

**Upgrade `name-sessions`: Naming your sessions.**
Needs: `edit-helpers`.
Marks: `label_on`, `undo.rename_session`, `rename_session:`

One new route (`/api/account/sessions/:id/label`), so take
the session model and route changes and the `config/openapi.json` entry. The record
gains an optional `label`, and sessions from before it simply have none. On screen,
`static/js/sessions.js` and `static/js/api.js` change. Add `undo.rename_session` to
`language.yaml`.

**Test:** on the Account screen, click a device's name, type "Work laptop", and the
browser and system stay underneath. Ctrl+Z puts it back. Clear the name and the
worked-out one returns. An admin's Sessions view shows the name but cannot edit it.

**Upgrade `sort-columns`: Sorting table columns.**
Marks: `Pager.sortable`, `th-sort`, `sort_rows`

List routes take `?sort=` and `?dir=`, so take the paging
code (the sorting in `server/routes/pagination.go` or `app/routes/helpers.py`), each
list route's field list, and the `config/openapi.json` parameters. On screen, take
`static/js/pager.js`, `static/js/api.js`, the sortable `th`s in `static/index.html`,
the `.th-sort` rules in `static/css/style.css`, and the `Pager.sortable` calls.

**API keys now list newest first,** in the routes and `manage`, like every other
list. Anything of the app's own that reads the first key as the oldest needs a look.

**Test:** press a column header on Users: up, down, then back to the list's own
order. Sort All keys by Last used: keys never used stay last both ways. Sort a list
long enough to page, press Load more: the order carries on.

**Upgrade `search-lists`: Search on keys, invites, files and webhooks.**
Marks: `Pager.search`, `match_rows`

Those lists take `?q=`, and the key
lists take `?live=true`, so take the routes, `matchRows` or `match_rows`, and the
`config/openapi.json` parameters. On screen, take `static/js/pager.js`,
`static/js/dom.js` (`Dom.typed`), `static/js/api.js`, the search boxes in
`static/index.html`, and the `Pager.search` and `Pager.filter` calls. `Api.listUsers`
now takes `Pager.params`, so an app's own call with a search string needs changing.
Add `ui.no_matches` and the `search_label` keys to `language.yaml`.

**Test:** type in the search box on each screen: the list narrows as you pause, and
Load more stays inside the search. A search with no matches says so rather than
"No API keys yet." Tick Hide revoked and expired keys: only working keys stay.

**Upgrade `show-more`: Showing more on each list.**
Marks: `table_created`, `two_factor_badge`

The Users rows gain `username` and `created_at`, so take
the row in `server/routes/admin.go` or `app/routes/admin.py` and the `User` schema in
`config/openapi.json`. An admin key and the MCP `admin_list_users` tool get them too.
Invite links also search by maker. On screen, `static/js/app.js`, `keys.js`,
`invites.js`, `files.js` and `webhooks.js` change, and Users gains a Created column
in `static/index.html`. Add `admin.table_created`, `admin.two_factor_badge`,
`api_keys.created` and `invite_links.made_by` to `language.yaml`.

**Test:** Users shows a username under a name, a 2FA badge for someone with it on,
and a Created column that sorts. A key shows when it was made, an invite link who
made it, a file its type, and a webhook its events.

**Upgrade `busy-buttons`: Buttons show when they are working.**
Marks: `Dom.onPress`, `.modal-open .btn`

A button made with `Dom.el` now goes busy by itself while an async click handler
runs, and `Dom.onPress` does the same for a button in the page's HTML. Take
`static/js/dom.js`, the `.modal-open` rule in `static/css/style.css`, and the
`Dom.onPress` calls in `app.js`, `two_factor.js`, `pin.js`, `password.js`, `logs.js`,
`sessions.js` and `settings.js`. An upgrade, though it adds no button, because it
changes every button: an app's own `Dom.el` button that calls `Dom.busy` on itself
in its click handler must stop, since the press is already busy and that inner call
would skip its work. `Dom.busy` no longer sets `disabled`, so check any code of the
app's that reads it.

**Test:** on a slow connection, press a row button: it shows a spinner and a second
press does nothing. Press one that asks first: no spinner behind the question, Cancel
puts the button back and the focus on it. Load more still loads.

## Since ceeb9cf (the oldest commit a managed app is on)

**Switches added:** `auth.passwords`, `auth.two_factor`, `auth.invite_links`,
`backups.enabled`, `metrics.enabled`, `webhooks.enabled`, `files.enabled`.
An app that already had invite links from before the switch must list
`invite_links` in its stamp, or the update turns them off.

**New capabilities:** background jobs (`app/core/jobs.py`, `app/models/jobs.py`,
`app/routes/jobs.py`, `static/js/jobs.js`), maintenance mode, passwords, two-factor
sign-in, webhooks, file uploads (`app/routes/files.py`), metrics, backups and key
rotation (`app/core/backup.py`, `app/core/rotate.py`, `docker/restore.sh`,
`docker/rotate-key.sh`), OpenAPI (`config/openapi.json`), sessions, a server lock,
graceful shutdown, request ids.

**Whole features.** Each is its own choice. Everything else in this entry is
foundation that later fixes are built on, so it always lands.

**Upgrade `passwords`: Password login.**
Marks: `passwords:`
Files: `app/models/passwords.py`, `app/routes/passwords.py`, `app/tests/test_passwords.py`, `static/js/password.js`

**Upgrade `two_factor`: Two-factor sign-in.**
Marks: `two_factor:`
Files: `app/models/two_factor.py`, `app/routes/two_factor.py`, `static/js/two_factor.js`

**Upgrade `webhooks`: Webhooks.**
Marks: `webhooks:`
Files: `app/core/webhooks.py`, `app/models/webhooks.py`, `app/routes/webhooks.py`, `app/tests/test_webhooks.py`, `app/tests/webhook_cases.json`, `static/js/webhooks.js`

**Upgrade `files`: File uploads.**
Marks: `files_enabled`
Files: `app/models/files.py`, `app/routes/files.py`, `app/tests/test_files.py`, `app/tests/test_files_routes.py`, `static/js/files.js`

**Upgrade `metrics`: Metrics.**
Needs: `api_keys`.
Marks: `metrics:`
Files: `app/core/metrics.py`, `app/routes/metrics.py`

**Upgrade `backups`: Backups and key rotation.**
Marks: `backups:`
Files: `app/core/backup.py`, `app/core/rotate.py`, `app/tests/test_backup.py`, `app/tests/test_rotate.py`, `docker/restore.sh`, `docker/rotate-key.sh`

**Name collision:** an app with its own jobs feature already has files at the
template's jobs paths. They arrive as `both-added` and need a rename, not a merge.
It may also use the same `BUCKET_JOBS = "jobs"` database bucket, so the two would
read each other's records. Rename the template's side, including its bucket, so
stored app data doesn't have to move.

**Migrations:** the list in `app/core/db.py` is empty, so nothing to append yet.
Later template steps go after the app's own.

**`.gitignore`:** tracked in the template from 6ce90b0. Apps have their own, so
it arrives as `both-added`. Compare by hand: it protects `config/secret.key`. An
app that ignores `*.json` needs an exception for `config/openapi.json`.

**Test:** sign in, an invite link, an API key, the MCP endpoint, and the app's
own features.

## Entry format

Newest first. Each entry says which commits it covers, then only what a merge
can't tell you: new config, migrations to append, renamed files, what to test.
Use SHAs, because the numbered commit messages have restarted before.

**Label everything that isn't a fix.** An unlabelled item is a fix and lands in
every app without asking. Anything that adds a route, screen, setting or button is
an upgrade, and the user chooses it, so write it like this, with no blank line
inside the block:

```
**Upgrade `rename-keys`: Renaming API keys and changing their expiry.**
Needs: `api_keys`, `edit-helpers`.
Marks: `RenameMyAPIKey`, `undo.rename_key`
Files: `server/routes/keys_extra.go`
```

- `Needs` (optional) is a feature switch or another item. An upgrade whose feature
  is off is left out without asking.
- `Marks` are strings found only in that item's code, and in no earlier template.
  They decide whether the item is new to an app, and `apply` refuses while a
  left-out item's marks are in the staged files.
- `Files` (optional) are whole files that exist only for this item.
- Use `Plumbing` in place of `Upgrade` for shared helpers that nobody would choose
  on their own. They are never offered, and come with whatever needs them.
- An upgrade named after a feature switch is that whole feature. Taking it switches
  it on and adds it to the stamp.
- `Needs` can also be a part an app can be scaffolded without, such as `logs`. An
  upgrade to a part cut out of an app is left out without asking.
