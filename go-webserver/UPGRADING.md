# Upgrading apps built with go-webserver

Read by the `webserver-upgrade` skill. Add an entry whenever
`assets/template/` changes. Changes to `static/` and `config/language.yaml` are
in `../webserver-frontend/UPGRADING.md` from 37994d2 on.

## After cd3768e

**Indentation only, in every shell script.** A level is now one tab, shown 5 wide by
`.editorconfig` in the skills repo. Nothing behaves differently. Run
`restyle.py` at the top of that repo on the app before merging and it causes no
conflicts.

## After 7e58581

Fixes only, no upgrade; the contract stays 4. Every app needs them. They make
the template follow rules of the spec it did not follow. The rest of the diff
is spacing (`f( a , b )`), done by `restyle.py` at the top of the skills repo;
run it on the app first and the spacing causes no conflicts.

- **Rate limits** (`server/middleware/middleware.go`): fiber's default window
  starts afresh each time, which let twice the budget through around the moment
  one ended. `limiter.SlidingWindow{}` now (HTTP-16).
- **Jobs** (`server/jobs/`, `server/webhooks/webhooks.go`, `main.go`): the
  webhook `job.failed` was queued in control, which has no webhooks, so nobody
  got it. It is queued in each instance the job failed in, whose own log also
  gets the entry (JOB-4). `registry.OnFailure` now takes the instances' ids too:
  set it to `dispatcher.JobFailed`. The due check allows a second of slack
  (JOB-2).
- **Purging** (`server/instances/instances.go`): an instance brought back while
  the purge ran lost its files; the status is read again first (INST-34).
- **Restores.** A second restore in the same second renamed over the first
  one's kept copy of `control.db`; the stamp now gets `-2`, `-3`, ... (BAK-10). A
  backup whose manifest has no `schema_version` is refused. An instance left
  `offline` by a crash during its restore is put back at the next start
  (INST-38).
- **Key rotation** (`server/config/secret.go`, `server/rotate/rotate.go`,
  `docker/rotate-key.sh`): given a different key than the pending rotation's,
  it is refused and names the pending one's fingerprint (CRYPTO-30). The script
  writes the new key before it stops the container (OPS-39).
- **Control** (`server/security/security.go`): `/api/changes` and `/metrics` are
  reached from control, so the owner's Jobs screen updates by itself (INST-8).
- **MCP** (`server/mcp/`, `server/apidoc/`): a tool's refusal is the route's
  whole error body, with `code` and `field`, not only its sentence (MCP-9). The
  GET tools `admin_list_mirrors` and `admin_list_view_links` are marked read
  only (MCP-11), which changes `config/mcp.json` and `mcp.md`.
- **Scripts** (`server/config/command.go`, `docker/run.sh`): `config shell` names
  `control.db`, so `scripts/login.sh` works with the server stopped (OPS-2).
  `run.sh` reads the config and key files to check they can be read, and waits
  for its own port to come free (OPS-33).

Code of the app's own that has to change if it uses these:

- `apidoc.Sender`'s `Refused()` answers `( status int , body fiber.Map )`, and
  `apidoc.DecodeArguments` also answers the field.
- `mcp.Refuse( status , message )` takes the status a route would give.
- `config.MarkRotation( app_dir , old_key , new_key )`.
- `logger.PruneAll()` answers a map of failures by scope.

No config, no migration. New tests: `server/encryption/cases_test.go` and
`server/models/recovery_code_test.go`, which read vectors shared by every
template (`server/encryption/testdata/crypto_cases.json`).

## After f3c0de6

Security fix, no upgrade; the contract stays 4. Every app needs it.

`server/security/security.go`: a renewed session cookie went out on whatever
reply came next, including an image or font marked `Cache-Control: public`. A
proxy or CDN that kept that reply with its cookie could sign the next visitor
in. The session is now renewed after the route, once the reply's headers are
known, and not at all when a shared cache may keep the reply; the next reply
that may carry the cookie renews both (spec AUTH-9, HTTP-32). It covers an
app's own cacheable routes too, with nothing to add to them. Also fixed: a
session ended by its own request, or left behind in another instance, could be
sent its cookie again.

- `renewSession` and `sharedCacheMayKeep` are new, `answer` is the second half
  of `LoadUser`, and `resolveSession` no longer calls `models.TouchSession` and
  also returns the cookie's value.
- A streamed reply (a file download, a live stream, an export) does not renew:
  the write could wait for a read transaction the stream holds.
- `server/models/session.go`: a comment only.
- Code of the app's own that expects `LoadUser` to have recorded use before the
  route runs has to change. The template has none.
- An app whose own `main.go` does not use `middleware.NoStore` never renews on a
  reply without a `Cache-Control`; add it, as the template has it.

No config, no migration, no change to the generated docs. Tests:
`server/routes/sessions_test.go`, and `server/routes/fixture_test.go`, whose app
now has `middleware.NoStore` and a font.

## After 2291077

Fixes only, no upgrade; the contract stays 4.

`server/instances/migrate.go`: the move to instances (INST-40) refused an
`app.db` sealed the old way, from before records were bound to their place, and
asked for "the previous version" to be started first. An app updated straight
past that version had none, so it could not start. The move now reads such a
database itself, in one start, and leaves the kept copy as it was. `manage
migrate-instances --dry-run` used to re-seal such an `app.db` (keeping an
`app.db.before-reseal-*` copy); it now reads a temporary copy, which it removes.
No config, no migration. An app that has already moved is not affected. Test:
`server/instances/instances_test.go`.

An app without API keys (`api_keys` pruned) compiles and passes its tests again.
`server/routes/account.go`: `meInstance` is outside the `api_keys` block, and
the three portal capabilities are inside it. `twoFactorOffHint` moved from
`server/routes/portal.go`, which such an app does not have, to
`server/routes/owner_instances.go`. An app with API keys behaves as before. The
tests that use a key are marked (`instances_test.go`,
`instances_isolation_test.go`, `user_data_test.go`), and so is what
`user_data_test.go` and `transfer_test.go` read only for shortcuts or themes.

`server/brand/brand_test.go`: `TestEveryAccentIsReadable` checks the Mono theme,
so it is marked `appearance`: an app without that part has only Default, and the
test failed there. `server/routes/instances_isolation_test.go` takes its routes
from the code, as Python's does, not from `config/api.json`, which an app without
`openapi` lacks.

`server/routes/owner_instances.go`: the `portal_key` field's schema is tagged
`x-feature=api_keys`, so an app without API keys does not keep `NewAPIKey` in
`config/api.json`. Run `scripts/api_docs.sh`.

## After 96c5cac

Test fix only, no upgrade. `server/routes/mcp_parity_test.go`: the test that `/api/me` gives
`mcp_url` as `/api/mcp.json` without a repo now clears the repo first, so it
passes in an app whose own `config/defaults.yaml` sets `app.repo`.

## After be179bf

One upgrade; the contract stays 4.

**Upgrade `account-transfer`: move an account to another instance or server (`POST /api/admin/users/{user_id}/export` and `/import`, capability `account_transfer`), or to another instance of the same container in one call (`POST /api/owner/instances/{iid}/users/{user_id}/move`, capability `account_move`).**
Needs: `user-data-copy`. It is core (its files part comes and goes with the files feature).
Marks: `"account_transfer"`, `"account_move"`, `DeleteMovedUser`, `ExportUserData`, `ImportUserData`, `MoveUserData`, `PartWriter`, `EventUserExported`, `transfer:`
Files: `server/models/transfer.go` (new), `server/models/transfer_files.go` (new, whole-file feature:files),
`server/models/move.go` (new), `server/routes/account_move.go` (new), `server/routes/account_move_test.go` (new),
`server/routes/audit.go`, `server/routes/admin.go`, `server/models/credentials.go`,
`server/models/testdata/transfer_cases.json` (new, shared with python-webserver byte for byte),
`server/routes/transfer.go` (new), `server/routes/transfer_test.go` (new),
`server/routes/transfer_files_test.go` (new, whole-file feature:files), `server/middleware/body_limit.go` (new),
`server/models/user_data.go`, `server/models/user_data_files.go`, `server/models/webhook.go`, `server/db/db.go`,
`server/apidoc/apidoc.go`, `server/apidoc/codes.go`, `server/config/config.go`, `server/config/live.go`,
`server/config/schema.go`, `server/config/yamledit.go`, `server/config/yamledit_test.go`, `main.go`, `config/defaults.yaml`, `config/config.example.yaml`, `server/routes/account.go`,
`server/routes/contract_test.go`, `server/routes/portal_conformance_test.go`,
`server/middleware/body_limit_test.go`, `scripts/contract_check.sh`, the generated docs

The export streams one account's data as a gzip'd tar (`manifest.json`,
then `files/<id>`, then `parts/<name>.jsonl`) from one read transaction; the
import reads that bundle into an existing account on another instance or
server, in one write transaction, with `on_name_clash` and `dry_run` as the
copy has them (spec AUTH-79 to AUTH-88, FILE-33). ProjectPortal uses it only
while `/api/me` lists `account_transfer`, so an app without it keeps
working: the portal just cannot move accounts there.

- Copy the six new files and the `testdata` file from the template as they
  are (cut `transfer_files.go` and `transfer_files_test.go` in an app without
  `files`, and the `// feature:...` lines of the tests with their features).
- `db.go`: `Store.Read`, a read-only transaction (the export's snapshot).
- `user_data.go`: `UserData` gains `Export` and `Import` (and the unexported
  `fileBytes`); `CopyOptions` gains `transfer`. `templateUserData()` gives
  themes `Export: exportThemes , Import: importThemes`, shortcuts
  `exportShortcuts` / `importShortcuts`, files `Export: exportFiles , Import:
  importFiles , fileBytes: filesBytes{}`; `RegisterUserDataRecords` sets
  `Export: records.export , Import: records.importPart`. The records helper's
  copy is split into `fields`, `each`, `namesOf` and `add`, which the import
  shares. `user_data_files.go`: `fileCopyName` and `stageSealed` come out of
  `copyFiles` / `copyFileBytes`, which the import shares.
- `webhook.go`: `EventUserExported`, `EventUserImported`, after
  `EventUserDataCopied` in both places (`// feature:webhooks` app only).
- `codes.go`: `bad_bundle`, `format_unsupported`, `app_mismatch`,
  `unknown_part`, `too_large`, appended to the constants and `ErrorCodes`;
  `apidoc.go`: the same five in the `Code` enum after `forbidden`, and
  `binaryTypes` so `application/x-transfer+gzip` documents as binary.
- `config.go` / `live.go`: `transfer.max_bytes` (`Transfer.MaxBytes`, an
  `int64`, default 2 GiB, must be positive, live). 2 GiB does not fit an
  `int` on the 32-bit `linux/arm` target, so `schema.go` takes an `int64`
  field as an `int` key that may pass the 32-bit range (`KeySchema.wide`,
  in `fieldTypes`, `Coerce` and `ParseValue`), `yamledit.go`'s
  `encodeScalar` writes an `int64`, and `sampleValue` in `yamledit_test.go`
  adds one to an `int64` default. `defaults.yaml` and `config.example.yaml`:
  the `transfer:` section after `files:`.
- `main.go`: `StreamRequestBody: true`, `DisablePreParseMultipartForm: true`
  in `fiber.Config`, and `app.Use( middleware.BodyLimit( cfg.BodyLimit ) )`
  after `RequestLog`. `BodyLimit` holds every body to
  `server.body_limit_bytes` as before, except the import's, which
  `transfer.max_bytes` holds instead (HTTP-6). An app that added its own
  route reading a large body must add it to `streamedBody` too.
- `account.go`: `"account_transfer"` then `"account_move"` last in
  `capabilities()`, and the description ends `..., user_data_mirror,
  account_transfer, account_move.` `contract_test.go`: both in `wanted`.
  `contract_check.sh`: the PASS / WARN `account transfer:` and
  `account move:` lines after the `mirrors:` ones;
  `portal_conformance_test.go` checks for both PASS lines.
- **The move within one container** (INST-42 to INST-46). `move.go` pipes
  `ExportUserData` into `ImportUserData` through an `io.Pipe`, the export in
  a goroutine, with no `transfer.max_bytes`; whichever side stops closes its
  end, so the other stops too and the export's read transaction ends.
  Without `into_user_id` the import creates the receiving account in its own
  transaction (`createMovedUserTx`: display name, role, expiry, username);
  `transfer.go` gains `ImportReport.UserID` / `Created` and the unexported
  `create` / `maxAccounts` options for it. `CheckMove` has INST-44's account
  refusals; `account_move.go` the instances' (404, 400, 503/410/409) before
  them, and deletes the source after the commit unless `keep_source`.
  `audit.go`: `auditIn`, an audit entry in another scope's log (the source
  gets `user data exported`, the target `user data imported`, control
  `account moved`), with `audit` and `auditAs` now going through it. The
  route is declared like `/api/owner/instances/{iid}/admins` (control
  session or control key, `mcp_http`), so it is in `mcp.json`'s `http_only`.
- Run `scripts/api_docs.sh` for the route table and the docs (both routes are
  in `mcp.json`'s `http_only`: a transfer bundle is a binary stream).
- **The app's own parts.** A part registered with `RegisterUserDataRecords`
  moves with nothing more. A part registered as not copied stays behind with
  its own reason. A part with its own `Copy` and no `Export` / `Import` is
  left behind, listed in `not_transferred` as "not transferable yet", until
  it has both. Those are the parts that need hand work: anything whose
  records point at another part's, or live outside one bucket, or write
  outside the database. For the `entries` part above:

  ```go
  func init() {
  	models.RegisterUserData( models.UserData{ Name: "entries" , Copy: copyEntries , Export: exportEntries , Import: importEntries } )
  }

  // exportEntries writes one JSON object per entry. The records keep their
  // own ids, which the import maps to new ones.
  func exportEntries( tx *db.Tx , user *models.User , out *models.PartWriter ) ( err error ) {
  	theirs := []*Entry{}
  	err = tx.ForEach( db.BucketEntries , func() any { return &Entry{} } , func( _ []byte , item any ) bool {
  		if entry := item.( *Entry ); entry.UserID == user.ID && entry.Deleted() == false { theirs = append( theirs , entry ) }
  		return true
  	} )
  	for _ , entry := range theirs {
  		if err == nil { err = out.Write( entry ) }
  	}
  	return
  }

  // importEntries reads them back: each points at its playlist's new id,
  // from the id map the playlists part filled.
  func importEntries( tx *db.Tx , user *models.User , in *models.PartReader , ids *models.IDMap , options models.CopyOptions ) ( report models.PartReport , err error ) {
  	entry := &Entry{}
  	for in.Next( entry ) {
  		playlist , found := ids.GetID( "playlists" , entry.PlaylistID )
  		if found == false {
  			report.Skipped++ // its playlist was skipped as a clash
  			continue
  		}
  		id , seq_err := tx.NextSequence( db.BucketEntries )
  		if seq_err != nil {
  			err = seq_err
  			return
  		}
  		made := *entry
  		made.ID , made.UserID , made.PlaylistID = id , user.ID , playlist
  		if err = tx.Put( db.BucketEntries , encryption.Uint64ToBytes( id ) , &made ); err != nil { return }
  		ids.SetID( "entries" , entry.ID , id )
  		report.Copied++
  	}
  	return
  }
  ```

  **A part that is never copied can still move (AUTH-87).** Records shared
  inside one instance but owned by one person (a board) are registered with
  `NotCopied` and no `Copy`, so a copy hands out no second owner, but given an
  `Export` and an `Import` they move with their owner:
  `models.RegisterUserData( models.UserData{ Name: "boards" , NotCopied:
  "shared with the people on it" , Export: exportBoards , Import:
  importBoards } )`. Copy-from still lists it under `not_copied`, mirrors
  leave it out, and a transfer or move carries it. The house rule for what a
  part's `Export` writes: what the account owns alone moves; what it owns and
  shares is copied for it (the others keep the original); what others own
  stays.

  **Deleting an account that moved away (AUTH-89).** `POST
  /api/admin/users/{user_id}/delete` (and its bulk twin, per item) takes
  `{"moved": true}`; `models.DeleteMovedUser` then runs every part's `Left
  func( tx , user ) error` inside the delete's transaction, before the
  account goes, and the audit entry and `user.deleted` carry `moved: true`.
  The move within one container always deletes this way. Without `moved`
  nothing changes. `RegisterUserDataRecords` parts get a `Left` that removes
  the account's records; themes and shortcuts clear theirs; files remove
  their records, and their bytes once the delete commits (`Tx.OnCommit`, new
  in `db.go`). A part without `Left` keeps the plain delete's behaviour. Give
  each custom part with an `Export` a `Left` that removes what its `Export`
  carried, by the same house rule: what the account owned alone goes; what
  it owned and shared stays with the others (hand its ownership to one of
  them); what others own stays.

  `in.Next` stops at the end of the part or at a line that is not a JSON
  object; the import checks `in.Err()` and the line count itself. A record
  the part cannot take is refused with `models.BadBundle( "..." )` (400
  `bad_bundle`), never skipped silently. Never write a credential or a
  secret into a part.
- **Test:** `go test ./server/routes -run 'Transfer|AnAccountMoves|AnImport|ClashModesOnImport|DryRunImport|BundleIsHeld|BundleCase|FilesMove|FailedImport|Move|Moved|NotCopied|MeSaysTheContract|ContractCheck'`
  and `go test ./server/middleware` pass. Then export a real account,
  import it into an empty account on another instance with `dry_run=true`
  first, and check each part's counts and `not_transferred`.

## After 37994d2

Two upgrades; the contract stays 4.

**Upgrade `config-port`: one command sets the port everywhere.**
Needs: nothing.
Marks: `config port`, `func commandPort`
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

## After ccc7351

One upgrade; the contract stays 4.

**Upgrade `scripts-help-text`: the Settings screen's `[scripts]` tooltip reads the same in both templates.**
Needs: nothing.
Marks: `Read by the scripts in scripts/ and docker/`
Files: `config/language.yaml`

`language.yaml` is shared with python-webserver, which has no
`scripts/build.sh`, so the text names the folders instead of the scripts.

- `language.yaml` `settings.apply_scripts_help`: "Read by the scripts in
  scripts/ and docker/ the next time they run." An app that reworded it keeps
  its own text.

## After 6b19596

One upgrade; the contract stays 4.

**Upgrade `portal-switch`: `auth.portal` in config.yaml switches ProjectPortal off and on.**
Needs: nothing.
Marks: `PortalOn`, `RequirePortal`, `auth.portal: false`
Files: `config/defaults.yaml`, `config/config.example.yaml`, `server/config/config.go`,
`server/config/live.go`, `server/security/security.go`, `server/routes/portal.go`,
`server/routes/account.go`, `server/manage/manage.go`, `server/apidoc/routegen/routegen.go`,
`server/routes/routes_generated.go`, `static/js/portal.js`, `server/routes/portal_test.go`,
`server/routes/fixture_test.go`, `server/routes/instances_isolation_test.go`,
`server/routes/mcp_test.go`

Until now the only way to cut the portal off without breaking every other
API key was revoking its keys, which then had to be made and pasted again.

- Config: `auth.portal: true` [live] after `api_key_ttl_seconds`, inside the
  `feature:api_keys` markers, with its comment. `AuthSection.Portal`;
  `Config.PortalEnabled` (after `APIKeysEnabled`), filled in both
  `build` (config.go) and `live.go`; `Config.PortalOn()` (`APIKeysEnabled &&
  PortalEnabled`). An app's config.yaml without the key takes `true`, so
  nothing changes until the owner sets it.
- `security.go` `resolveAPIKey`: right after `models.LoadAPIKey`, a key whose
  account `IsService()` is not believed while `PortalEnabled` is false.
- `portal.go`: `handlers.RequirePortal` (404 unless `PortalOn()`), on every
  route as `use=[handlers.RequirePortal]`; `routegen.go` lists it in
  `guardStatuses` as a 404; `routes_generated.go` is regenerated (the five
  portal routes gain the guard; `api.json`, `api.md` do not change).
- `account.go` `capabilities()`: `service_accounts` only while
  `PortalEnabled`; `owner_sign_in` and `instance_admin_sign_in` on `PortalOn()`.
- `manage.go` `PortalConnect`: refuses while `PortalEnabled` is false.
- `portal.js`: the Connect card stays hidden unless `me.capabilities` lists
  `service_accounts`.
- Tests that build a `config.Config` by hand (`fixture_test.go`,
  `instances_isolation_test.go`, `mcp_test.go`) set `PortalEnabled: true`;
  a test config that leaves it out has the portal off.
- **Test:** `go test ./server/routes/ -run 'Portal' -count=1` passes,
  including `TestAuthPortalOffShutsThePortalOutAndBackIn`.

## After f209326

One upgrade; the contract stays 4.

**Upgrade `view-link-options`: a view link's banner is a choice, and a link can open without a click (`show_banner`, `auto_open`).**
Needs: `view-links-and-mirrors`.
Marks: `ErrViewLinkNeedsConfirm`, `ShowBanner`, `"view_links.auto_open_label"`
Files: `server/models/view_link.go`, `server/routes/view_links.go`, `server/routes/account.go`,
`server/routes/view_links_test.go`, `static/js/app.js`, `static/js/api.js`, `static/js/view_links.js`,
`config/language.yaml`, the generated docs

The viewing banner was always shown, and every view link asked the visitor
to press Open view (spec AUTH-77, AUTH-78, UI-65).

- `view_link.go`: `ShowBanner` and `AutoOpen` on `ViewLink`,
  `ViewLinkRequest` and `ViewLinkInfo` (and `Info()`); `IssueViewLink`
  refuses `AutoOpen` with a use limit (`ErrViewLinkAutoOpen`);
  `RedeemViewLink` takes `auto bool` and returns `ErrViewLinkNeedsConfirm`
  before `Uses++` when the link lacks `AutoOpen`. Records stored before read
  both as false, so **existing links lose their banner**: say so to the user.
- `view_links.go`: `viewRequest.Auto`; `redeemViewLink` answers 409 to
  `ErrViewLinkNeedsConfirm`, and its `@route` gains the sentence and
  `errors=(409,)`; `issueViewLink` answers 400 to `ErrViewLinkAutoOpen` and
  logs both choices.
- `account.go`: `meViewing.ShowBanner`; `Label` is filled only when the
  link has `ShowBanner`.
- Frontend: take the template's `renderViewConfirm` (now async, tries
  `Api.openView( credential , true )` first unless signed in to an own
  account), `showViewing` (banner only for `show_banner`), `labelAccount` (no role while viewing), `Api.openView`,
  `ViewLinks.body`/`fields`/`options`/`row`, and the `view_links:` strings
  `show_banner_*`, `auto_open_*`, `option_*`, plus the corrected
  `revoke_confirm`. Run `scripts/api_docs.sh`.
- **Test:** `go test ./server/routes -run ViewLink` passes.

## After 9548fd5

Three upgrades; the contract stays 4.

**Upgrade `user-data-copy`: copy one account's data to another (`POST /api/admin/users/{user_id}/copy-from`, capability `user_data_copy`).**
Needs: nothing; it is core (its files, themes and shortcuts parts come and go with those features).
Marks: `"user_data_copy"`, `RegisterUserData`, `CopyUserData`, `EventUserDataCopied`, `copyFiles`
Files: `server/models/user_data.go` (new), `server/models/user_data_files.go` (new, whole-file feature:files),
`server/routes/user_data.go` (new), `server/routes/user_data_test.go` (new),
`server/routes/user_data_files_test.go` (new, whole-file feature:files), `server/models/webhook.go`,
`server/routes/account.go`, `server/routes/contract_test.go`, `server/routes/portal_conformance_test.go`,
`scripts/contract_check.sh`, the generated docs

ProjectPortal's "Duplicate a person" and "Import data from someone" make the
account on each app and then call this, so the copy gets the person's records
too (spec AUTH-55 to AUTH-61). The portal uses it only while `/api/me` lists
`user_data_copy`, so an app without it keeps working: a duplicate there just
starts empty.

- Copy the four new files from the template as they are (cut
  `user_data_files.go` and its test in an app without `files`; cut the
  `// feature:appearance`, `// feature:shortcuts` and `// feature:files` lines
  of `templateUserData()` with their features). Run `scripts/api_docs.sh`.
- `server/models/webhook.go`: `EventUserDataCopied = "user.data_copied"`,
  added to `WebhookEvents` after `EventUserDeleted` (`// feature:webhooks` app only).
- `server/routes/account.go`: `result = append( result , "user_data_copy" )`
  last in `capabilities()`, and the field's description ends
  `..., user_theme, instances, instance_admin_sign_in, user_data_copy.`
- `server/routes/contract_test.go`: `"user_data_copy"` in `wanted`.
  `scripts/contract_check.sh`: the PASS / WARN `user data copy:` lines before
  `mints=""`; `portal_conformance_test.go` checks for the PASS line after the
  `PASS  instance admins:` check.
- **Then register the app's own records** -- this is the part only the app
  knows, so read its `server/models/` and ask the user when a kind of record
  is unclear. Every bucket whose records belong to one person gets a part,
  in the model's own file, in an order where a record comes after what it
  points at:

  ```go
  // A bucket whose records carry user_id and name: new ids, the clash rule
  // and the id map, in one call. Every other field is copied as it is.
  func init() {
  	models.RegisterUserDataRecords( models.UserDataRecords{ Name: "playlists" , Bucket: db.BucketPlaylists } )
  	models.RegisterUserData( models.UserData{ Name: "entries" , Copy: copyEntries } )
  	models.RegisterUserDataNotCopied( "games" , "shared with other players" )
  }

  // copyEntries is a part whose records point at another part's: each copy
  // points at the copied playlist, read from the id map.
  func copyEntries( tx *db.Tx , from *models.User , to *models.User , ids *models.IDMap , options models.CopyOptions ) ( report models.PartReport , err error ) {
  	theirs := []*Entry{}
  	err = tx.ForEach( db.BucketEntries , func() any { return &Entry{} } , func( _ []byte , item any ) bool {
  		if entry := item.( *Entry ); entry.UserID == from.ID && entry.Deleted() == false { theirs = append( theirs , entry ) }
  		return true
  	} )
  	if err != nil { return }
  	for _ , entry := range theirs {
  		playlist , found := ids.GetID( "playlists" , entry.PlaylistID )
  		if found == false {
  			report.Skipped++ // its playlist was skipped as a clash
  			continue
  		}
  		id , seq_err := tx.NextSequence( db.BucketEntries )
  		if seq_err != nil {
  			err = seq_err
  			return
  		}
  		made := *entry
  		made.ID , made.UserID , made.PlaylistID = id , to.ID , playlist
  		if err = tx.Put( db.BucketEntries , encryption.Uint64ToBytes( id ) , &made ); err != nil { return }
  		ids.SetID( "entries" , entry.ID , id )
  		report.Copied++
  	}
  	return
  }
  ```

  A part that supports `merge` checks `options.OnNameClash == models.ClashMerge`,
  adds the source's items to the target's record of that name, counts it in
  `report.Merged` and calls `report.Clash( name )`; `options.SuffixedName`
  gives the suffixed name otherwise. A part that writes outside the
  database takes it back with `options.Undo( fn )`, and writes nothing there
  when `options.DryRun`. Records shared between people (a game, a
  conversation) are `RegisterUserDataNotCopied`, never copied. Anything with
  a credential or a secret in it is never registered.
- **Test:** `go test ./server/routes -run 'Copy|Copied|Clash|Suffix|DryRun|MeSaysTheContract|ContractCheck'`
  passes. Then copy a real account to a new one with `dry_run` first, and
  check each part's counts are what the app's records say.

**Upgrade `view-links-and-mirrors`: read-only links to an account, and one account's data kept copied into another (capabilities `view_links`, `user_data_mirror`).**
Needs: `user-data-copy`. Both are core (the files part of a mirror comes and goes with the files feature).
Marks: `"view_links"`, `"user_data_mirror"`, `ViewLinkID`, `RedeemViewLink`, `ViewLinkMayCall`, `MirrorPart`, `SyncAllMirrors`, `EventMirrorCreated`
Files: `server/models/view_link.go` (new), `server/models/mirror.go` (new),
`server/models/mirror_files.go` (new, whole-file feature:files), `server/routes/view_links.go` (new),
`server/routes/mirrors.go` (new), `server/routes/view_links_test.go` (new), `server/routes/mirrors_test.go` (new),
`server/routes/mirror_files_test.go` (new, whole-file feature:files), `server/models/user_data.go`,
`server/models/session.go`, `server/models/credentials.go`, `server/models/webhook.go`, `server/db/db.go`,
`server/security/security.go`, `server/middleware/middleware.go`, `server/logs/redact.go`,
`server/jobs/housekeeping.go`, `server/routes/account.go`,
`server/routes/routes.go`, `server/routes/mcp_tools_accounts.go`, `server/routes/api_docs_test.go`,
`server/routes/contract_test.go`, `server/routes/portal_conformance_test.go`, `scripts/contract_check.sh`,
`static/js/view_links.js` (new), `static/js/mirrors.js` (new), `static/js/api.js`, `static/js/app.js`, `static/js/track.js`,
`static/index.html`, `static/css/style.css`, `config/language.yaml`, the generated docs

A view link shows one person's account to whoever holds it, read-only, with
no sign-in ("let Mum see my lists"). A mirror keeps what one account makes
copied into another, so one account can gather several people's data.

- `db.go`: buckets `BucketViewLinks`, `BucketMirrors`, `BucketMirrorLinks`, in
  `bucketNames`. No migration: they are created at startup.
- `view_link.go`: `IssueViewLink`, `RedeemViewLink`, `ListViewLinks`,
  `RevokeViewLink`, `GetViewLink`, `PurgeViewLinks`, and for other files
  `revokeViewLinksForUserTx`, `deleteViewLinksForUserTx`, `viewLinkSessionDead`.
- `session.go`: `Session.ViewLinkID`; `LoadSession` refuses a session whose
  link is dead, next to `keyBornSessionDead`.
- `security.go`: `resolveSession` caps a view link's session at
  `RoleViewer`; `Actor.Viewing`, `viewLinkHidden`, `ViewLinkMayCall`, and a
  first check in `ViewOnly` that answers 403 `view_only` for anything a view
  may not do; `signingIn` counts `/api/view`. `middleware.go`: `/api/view`
  in `signInPaths`, and `/view/` ruled out in `staticAsset`; `redact.go`:
  `/view/` in `secretPathPrefixes`, so a view link never reaches the log.
- `credentials.go`: `revokeAllCredentials` revokes view links; `DeleteUser`
  deletes them and the account's mirrors (`deleteMirrorsForUserTx`).
- `user_data.go`: `UserData` gains `Mirror MirrorPart` and `NotMirrored`;
  themes and shortcuts get `NotMirrored: settingsNotMirrored`, files
  `Mirror: filesMirror{}`; `RegisterUserDataRecords` sets `Mirror: records`.
- `housekeeping.go`: `purge` calls `PurgeViewLinks`; a `mirrors` job every
  `tick` (30 seconds), `PerScope( manager , syncMirrors )`.
- `routes.go`: `app.Get( "/view/*" , handlers.ShowViewPage )` beside
  `/i/:scope`; `api_docs_test.go`: `"GET /view/*"` in `notDocumented`.
  `mcp_tools_accounts.go`: `withViewURL`. `account.go`: `"view_links"` and
  `"user_data_mirror"` after `"user_data_copy"`, both in the capabilities
  description, and `viewing` (`meViewing`) in `/api/me`, with no
  `login_link` while viewing.
- `webhook.go`: `EventMirrorCreated`, `EventMirrorDeleted`, after
  `EventUserDataCopied` in both places.
- Frontend: take the template's `view_links.js` and `mirrors.js`, and its
  additions to `api.js`, `app.js` (`viewCredential`, `renderViewConfirm`,
  `showViewing`, the Users row buttons for a person's account only,
  `Keys`/`Portal`/`Sessions` skipped while viewing), `track.js` (off while
  viewing), `index.html` (`data-sign-in` on `mcp-panel`, the viewing banner, `view-confirm`, the View links
  card, `user-view-links`, `user-mirrors`, the script tags, `data-sign-in` on
  the sign-in cards), `style.css` (`[data-viewing] [data-sign-in]`) and
  `language.yaml` (`view_confirm`, `view_links`, `mirrors`, `app.viewing_*`,
  `admin.view_links_button`, `admin.mirrors_button`).
- Run `scripts/api_docs.sh` for the route table and the docs.
- **The app's own parts.** A part registered with `RegisterUserDataRecords`
  is mirrored with nothing more. A part with its own `Copy` is left out of
  mirrors (listed under `not_mirrored`) until it has a `Mirror`. Give it one
  when the records should follow; say `NotMirrored: "..."` when they should
  not. For the `entries` part above:

  ```go
  // entriesMirror keeps entries in step; each points at its playlist's copy.
  type entriesMirror struct{}

  func ( entriesMirror ) MirrorFields() ( fields models.MirrorFields ) {
  	fields = models.MirrorFields{ NameField: "-" } // entries have no name
  	return
  }

  func ( entriesMirror ) MirrorList( tx *db.Tx , user *models.User ) ( records map[ string ]models.MirrorRecord , err error ) {
  	records = map[ string ]models.MirrorRecord{}
  	err = tx.ForEach( db.BucketEntries , func() any { return &models.MirrorRecord{} } , func( _ []byte , item any ) bool {
  		record := *item.( *models.MirrorRecord )
  		var owner , id uint64
  		json.Unmarshal( record[ "user_id" ] , &owner )
  		json.Unmarshal( record[ "id" ] , &id )
  		if owner == user.ID { records[ strconv.FormatUint( id , 10 ) ] = record }
  		return true
  	} )
  	return
  }

  func ( entriesMirror ) MirrorWrite( tx *db.Tx , user *models.User , id string , record models.MirrorRecord , sync *models.MirrorSync ) ( new_id string , stored models.MirrorRecord , err error ) {
  	var playlist uint64
  	json.Unmarshal( record[ "playlist_id" ] , &playlist )
  	other , found := sync.Other( "playlists" , strconv.FormatUint( playlist , 10 ) )
  	if found == false {
  		err = models.ErrMirrorSkip // its playlist is not mirrored (yet)
  		return
  	}
  	number , _ := strconv.ParseUint( id , 10 , 64 )
  	if id == "" {
  		if number , err = tx.NextSequence( db.BucketEntries ); err != nil { return }
  	}
  	stored = models.MirrorRecord{}
  	for field , value := range record { stored[ field ] = value }
  	stored[ "id" ] , _ = json.Marshal( number )
  	stored[ "user_id" ] , _ = json.Marshal( user.ID )
  	stored[ "playlist_id" ] = json.RawMessage( other )
  	new_id = strconv.FormatUint( number , 10 )
  	err = tx.Put( db.BucketEntries , encryption.Uint64ToBytes( number ) , stored )
  	return
  }

  func ( entriesMirror ) MirrorDelete( tx *db.Tx , user *models.User , record models.MirrorRecord , sync *models.MirrorSync ) ( err error ) {
  	var id uint64
  	json.Unmarshal( record[ "id" ] , &id )
  	err = tx.Delete( db.BucketEntries , encryption.Uint64ToBytes( id ) )
  	return
  }

  // and register it: models.UserData{ Name: "entries" , Copy: copyEntries , Mirror: entriesMirror{} }
  ```

  The engine decides what changed (a hash of each record without its id,
  owner and name), names copies by the clash rule, links each copy to its
  original and never mirrors a copy onward; a part only lists, writes and
  deletes. Something written outside the database is taken back with
  `sync.Undo( fn )`; something removed outside it goes in `sync.After( fn )`.
- **Data people share** (a household, a team, a board) is not one person's:
  register it with `RegisterUserDataNotCopied( "households" , "shared by the
  household's members: add the person to the household instead" )`, and
  mirrors list it with that reason. When the app attaches a person's files
  to such a record (photos of a household's items), the template's files part
  would copy them as the other account's personal files: skip them in both
  `copyFiles` and `filesMirror.MirrorList` (for example `if
  file.HouseholdID != 0 { return true }`).
- **The app's own screens.** A view link's session is a viewer, and the
  server refuses every write, but a screen that decides its buttons by the
  app's own roles (a household owner, a board editor) still shows them.
  Hide them when `me.viewing` is set, or mark them `data-write`, so a view
  shows no buttons that only answer 403.
- **Test:** `go test ./server/routes -run 'ViewLink|Mirror|RevokingEverything|MeSaysTheContract|ContractCheck|Conformance'`
  passes. Then make a view link on the Account screen, open it in a private
  window, and check the banner and that nothing can be changed; and mirror a
  test account into another, change a record, and see it follow within a
  minute.

**Upgrade `live-screens`: screens refresh themselves when the server says what changed (`GET /api/changes`, `changes.js`).**
Needs: nothing; it is core (the Jobs screen's use of it comes and goes with the jobs feature).
Marks: `changes.New(`, `Changes.watch(`, `StillSignedIn`, `TellEveryone`, `OnChange`
Files: `server/changes/changes.go` (new), `server/changes/changes_test.go` (new),
`server/routes/changes.go` (new), `static/js/changes.js` (new), `server/stream/stream.go`,
`server/stream/stream_test.go`, `server/security/security.go`, `server/routes/routes.go`,
`main.go`, `server/jobs/jobs.go`, `server/jobs/jobs_test.go`, `server/routes/jobs.go`,
`static/js/jobs.js`, `static/js/api.js`, `static/js/app.js`, `static/index.html`, the generated docs

- `server/stream` is core now: drop `whole-file feature:logs` from `stream.go` and
  `stream_test.go`, and the `// feature:logs` from the `stream` import lines in an
  app whose Logs feature is cut (it is needed either way). New: `ServeOnly` (a
  per-client `accept` filter that `Publish` honours), `Hubs.PublishAll`, and a
  client that lost an event to a full queue gets one `changed` once the queue
  empties. `Serve` is unchanged for callers.
- `server/changes`: a `Notifier` with `Tell( scope , topic )`,
  `TellEveryone( topic )`, `Serve` and `Close`, plus `Valid` and `Parse` for
  topics (`^[a-z][a-z0-9_]{0,39}$`, at most 32 per page). Nil-safe.
- `GET /api/changes?topics=a,b` (`server/routes/changes.go`), browser session
  only, `400 bad_topics` for a bad list; `Guard.StillSignedIn( raw cookie )` is
  its re-check. `Handlers.Changes`; main.go makes it with `changesLimit = 256`
  right after `routes.New`, and closes it on shutdown before the log stream.
- `jobs.Registry.OnChange`, called after a run's start and finish are saved;
  main.go sets it to `notifier.TellEveryone( "jobs" )` (`// feature:jobs`).
- `static/js/changes.js`, loaded after `fresh.js` in `index.html`;
  `Changes.init()` in app.js right after `Live.init( me )`; `Api.changesPath`.
  `jobs.js` drops `refreshMs`, `timer` and its `nav` listener for
  `Changes.watch( "jobs" , { screen: "jobs" , refresh } )`.
- An app with its own polling screen can move it over the same way: see Live
  updates in `references/architecture.md`. Leave the app's own screens alone
  unless the user asks.
- Run `scripts/api_docs.sh` for the route table and the docs.
- **Test:** `go test ./server/stream ./server/changes ./server/jobs` passes. On
  the Jobs screen, start a job from another tab: the row goes
  to running and back without a reload. With the screen not showing, nothing is
  fetched until it is opened.

## After 6111608

Fixes only; the contract stays 4.

**Fix: docker/run.sh and the test of the control portal know the instances layout.**
Marks: `holds databases`, `feature:two_factor` on the `/reset-two-factor` line
Files: `docker/run.sh`, `scripts/login.sh`, `server/routes/control_portal_test.go`, `scripts/build.sh`

- In `docker/run.sh` the data dir is this app's if it has `control.db`, `app.db`
  or the marker; a missing `secret.key` is refused if `control.db`, `app.db` or an
  `instances/` directory exists, so a moved data dir no longer gets a new key.
  The help text and the "Existing databases" line name `control.db` and
  `instances/`. `scripts/login.sh` prints the same, and the notes in `scripts/build.sh` describe
  `control.db` and `instances/` instead of `app.db`.
- `server/routes/control_portal_test.go`: the `"/reset-two-factor": {},` line gets a
  trailing `// feature:two_factor`, so apps without two-factor pass the test.

**Fix: a missing secret.key is refused when only control.db or instances/ exist.**
Marks: `hasData`
Files: `server/config/config.go`, `server/config/secret.go`, `server/config/command.go`, `server/config/secret_test.go`

- `server/config/config.go`: `ControlFileName`, `InstancesDirName` and `hasData(app_dir, database_path)`,
  true for the legacy `app.db`, `control.db`, or a non-empty `instances/`. `resolveSecret` (secret.go)
  refuses to create a key when it finds something, and the error names it; `database_exists`
  (command.go, read by `scripts/run.sh`) uses it through `databaseExists`.
  Before, both looked only at the top-level `app.db`, so after instances a missing `secret.key`
  made the server write a key that cannot read `control.db`. New test: `TestControlDBAloneStopsANewKey`.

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
Marks: `twoFactorOffHint`
Files: `static/index.html`, `static/js/portal.js`, `server/routes/portal.go`, `server/routes/owner_instances.go`, `server/routes/owner_instances_test.go`

- With `auth.two_factor` off the two-factor panel is hidden, yet
  `instances.owner_two_factor_required` still refuses Connect in control and
  a second instance. Both refusals now append `handlers.twoFactorOffHint()` (in `server/routes/portal.go`, inside `feature:two_factor`), which adds
  "; two-factor sign-in is off on this server, so switch two_factor on in
  Settings first" when two-factor is off, and nothing when it is on. Code
  and status are unchanged.
- Test: `go test ./server/routes/ -run TestASecondInstanceNeedsTheOwnersTwoFactor`.

## After 0c7946d

These land in every app that has `instances` (every app on contract v4). The
contract stays 4: `instance_admin_sign_in` is a new capability, which the
portal turns on only when it is listed. Run `scripts/api_docs.sh` after (two
routes change who may call them), and the tests named below.

**`instance_admin_sign_in`: the control-made portal account reissues instance admins' links.**
Marks: `"instance_admin_sign_in"`, `ConnectPortalFromControl`, `MadeByControl`, `controlPortalSignsInTx`
Files: `server/models/user.go`, `server/models/portal.go`, `server/models/login_token.go`, `server/routes/owner_instances.go`, `server/routes/account.go`, `server/routes/control_portal_test.go` (new), `server/routes/instance_ladder_test.go`, `server/routes/contract_test.go`, `server/routes/portal_conformance_test.go`, `scripts/contract_check.sh`

- Spec INST-26, INST-33. When a control key creates an instance, the portal
  gets `portal_key` for a service account made inside it. Until now only the
  seat acted on an `instance_admin`, so the portal could not make a second
  login link for a group's admin, and Open failed after the first time.
- `User.MadeByControl` (json `made_by_control`) marks that account. It is set
  only by `models.ConnectPortalFromControl`, which `portalKeyIn` now calls in
  place of `ConnectPortal( store , 0 , ... )`. Accounts made by Connect are
  unchanged.
- The ladder gains one step, in `models.IssueLoginLink` only
  (`controlPortalSignsInTx`): when `mayActOnTx` answers `ErrOwnerRequired`
  for an `instance_admin` target, an enabled `MadeByControl` service account
  may still have the link. Nothing else on an instance admin changes:
  `/role`, `/expiry`, `/disabled`, `/revoke-access`, `/reset-two-factor`,
  `/delete`, `/rename` and the rest still answer `403` `owner_required`, and a
  Connect-made service account, an admin or another instance admin still gets
  `403` `owner_required` on `reissue-login`. The audit entry is the usual
  "login link reissued" with its actor fields.
- `/api/me` lists `instance_admin_sign_in` while API keys are on
  (`capabilities()` in account.go, after `instances`).
- `scripts/contract_check.sh` prints a PASS line for it, or a WARN when
  `instances` is listed without it.
- Tests: `TestTheControlMadePortalReissuesInstanceAdminLinks`,
  `TestTheControlMadePortalOnTheLadder`, `TestMeSaysTheContract`,
  `TestTheContractCheckPassesThePortalsKey`.

**`owner_sign_in` is on for the control-made portal account.**
Marks: `ConnectPortalFromControl`
Files: `server/models/portal.go`, `server/routes/owner_instances.go`, `server/routes/control_portal_test.go`

- `ConnectPortalFromControl` starts the account with `SignsInOwner` on. A
  control key is the owner's own delegation, so the portal may sign the
  owner, as the seat, into an instance it made. Connect keeps today's default
  (off until the owner switches it on).
- Test: `TestTheControlMadePortalSignsTheOwnerIn`.

**A control key renames instances and appoints their instance admins.**
Marks: `"Renames an instance. For the owner's session in control`
Files: `server/routes/owner_instances.go`, `server/routes/owner_instances_test.go`, `server/routes/control_portal_test.go`, `server/routes/routes_generated.go`, `config/api.json`, `config/api.md`

- `POST /api/owner/instances/{iid}/rename` and
  `POST /api/owner/instances/{iid}/admins` now take
  `RequireOwnerOrControlKey` (role `ADMIN`), like listing and creating. The
  portal renames an app instance it moved to another group, and appoints that
  group's admin. A service account is never appointed (`403`
  `service_account`), so the key cannot raise its own portal account. The
  other Instances routes still answer a control key `404`.
- Tests: `TestAControlKeyRenamesAndAppoints`,
  `TestAControlKeyListsCreatesRenamesAndAppointsOnly` (renamed from
  `TestAControlKeyListsAndCreatesInstancesOnly`).

**A 503 `instance_offline` reaches the caller as a 503, not a 500.**
Marks: `unavailableRetrySeconds`
Files: `server/routes/admin.go`, `server/routes/control_portal_test.go`

- `refusal.send` sent every status >= 500 through `serverError`, so the 503
  `acquireInstance` states while an instance is restored came out as the
  generic 500. A 5xx with a code now goes out as it is, and a 503 gets
  `Retry-After: 30` unless one is set. A 5xx without a code is still a 500
  whose cause goes to the log.
- Test: `TestAnOfflineInstanceAnswers503ToControl`.

**`TestTheSpecSaysWhoMayCallEachRoute` calls the control-key routes with a control key.**
Marks: `control_only`
Files: `server/routes/mcp_parity_test.go`

- The walk used the owner's own admin key everywhere, so it reported
  `GET` and `POST /api/owner/instances` as "a key is turned away" (INST-33:
  only a control key may call them). It now makes a control key and calls
  every key route under `/api/owner/instances` with it, and checks that the
  owner's own key gets the 404 there. An app that exempted that path in the
  walk drops the exemption.

## After 057ea0c

**Upgrade `instances`: isolated tenants, each with its own database, files and log.**
Marks: `StoreFrom`, `MoveLegacy`, `ControlAllowed`
Files: `server/instances/instances.go`, `server/instances/instances_test.go`, `server/instances/logs.go`, `server/instances/migrate.go`, `server/backup/export.go`, `server/backup/restore_instance.go`, `server/backup/restore_instance_test.go`, `server/logs/scopes.go`, `server/routes/instance_admin_test.go`, `server/routes/instance_ladder_test.go`, `server/routes/instance_limits.go`, `server/routes/instances_isolation_test.go`, `server/routes/owner_instances.go`, `server/routes/owner_instances_test.go`

Spec INST-1..41 (`webserver-spec/spec/14-instances.md`). One server now hosts
several instances of the app. Each is a closed world, and above them sits the
container's one owner. A server with one instance looks and behaves as it did.
The portal contract goes from 3 to 4. Take it whole: it cannot be left out,
because every later template change reads the database through the request.
This is the largest change to an app's data and code the skill has made.
**Back up first** (`manage backup`, and copy the whole app directory), because
the move of the data below is one-way. Run `scripts/api_docs.sh` (it rewrites `routes_generated.go`, `api.json`, `mcp.json`, `api.md` and `mcp.md`)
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
  `contract` is 4 (`server/routes/account.go` `portalContract`).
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
- **Config** (`server/config/config.go`, `defaults.yaml` and `config.example.yaml`): `instances.owner_two_factor_required` (true),
  `instances.purge_after_days` (30), `instances.max_open` (64),
  `instances.default_max_accounts`, `instances.default_storage_bytes`,
  `instances.default_requests_per_minute` (each 0, no limit). Take them whole.
  The app's own `config.yaml` is not touched.
- **Manage:** `list-instances`, `migrate-instances [--dry-run]`,
  `restore-instance --from <file> --yes [--instance <iid>] [--key-file <old
  secret.key>]`, and `--instance <iid|c>` on the commands that act on
  accounts. `bootstrap-admin` and `transfer-owner` act on the owner in control.
  `manage restore-instance` asks the running server over the control socket, so one instance is put back while the others keep serving.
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

- **Every handler gets its store from the request:** `security.StoreFrom( c )`, never
  `handlers.Store`, a package-level `*db.Store`, or any other handle held outside the request. `StoreFrom` panics on a request bound to no database, which the recover middleware answers with a 500. It never falls back to another database. A public route that takes a credential in its body (sign-in, join) binds the store with `Guard.Bind` before it reads anything. Search for each place the app opens or keeps a
  store: models, helpers, jobs, startup code and tests. A function that
  reads or writes records takes the `Store` as an argument.
- **Jobs take the store they are given.** Template housekeeping runs once for
  control.db and once for each active instance: `jobs.PerScope( manager , func( store *db.Store ) Func { ... } )` (`server/jobs/housekeeping.go`). An app job that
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
    `Guard.RequireOwner`; an `instance_admin` gets the 404 an unknown route gets.
  - Owner or `instance_admin`, inside one instance: acting on admins, per-account
    password access, letting a key mint keys, invite link settings, theme
    defaults, this instance's own log. Use `Guard.RequireInstanceAdmin`, which also lets the
    owner's session through.
  - Ordinary admin: everything else the app's admins already did.
  Control scope reaches only the routes `security.ControlAllowed( method , path )` lists: an app route is
  unreachable from control until it is added there, which is the right
  default for anything that reads app data.
- **App files go under the instance's storage:** `store.StorageDir()` (and `store.FilesDir()`), not a path built
  from the app directory. Anything the app reads directly from `cfg.DatabasePath`, `cfg.StorageDir`, `config.StorageDirName`,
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

1. The app's own tests, and `go test ./...`. Every route test now runs with a bound
   store.
2. The isolation walk: `go test ./server/routes/ -run Isolation`. It makes instances A and B, plants a canary in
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
Marks: `mintAgentKey`, `status_agent`
Files: `server/routes/agent_keys_test.go`

Spec KEY-31..35, MCP-18. An MCP client holds its key out of the agent's sight, so
the agent can only make one tool call at a time. Now it can ask for an API key
of its own, an hour by default, and call the HTTP API from a script or VM for
bulk work or a route with no tool. Take it whole. Run
`scripts/api_docs.sh` after (two new routes, a new tool, a new key field).

- **Model** (`server/models/api_key.go`): `APIKey.AgentKey` (`agent_key`);
  `AgentKeyMaxPerParent` (5), `AgentKeyDefaultTTL` (1h), `AgentKeyMaxTTL`
  (24h); `ErrAgentKeyMints`, `ErrAgentKeyLimit`; `MintAgentKey( store , parent ,
  name , role , ttl )`; `issueAPIKey` takes a last `agent bool` (the three
  callers pass `false`) and calls the new `agentKeyAllowedTx` inside its
  transaction. An agent key records the calling key as `MintedByKey`, so
  revoking that key revokes it and it never outlives it; it never gets
  `may_sign_in` or `may_mint_keys`.
- **Routes** (`server/routes/api_keys.go`): `POST /api/keys/self/mint`
  (KEY_ONLY, tool `mint_api_key`, `mintAgentKey`, reply `AgentKey`: the key and
  credential plus `base_url`, `api_doc_url`, `revoke_url`, `usage`) and
  `POST /api/keys/self/revoke` (KEY_ONLY, http only, `revokeSelf`). An agent
  key asking for another gets 403 `key_minting_off`; a role above the calling
  key's is 400 with `field: "role"`. The key row (`apiKeyRow`) gains `agent_key`.
- **Viewers** (`server/security/security.go`, `ViewerMayCall`): both routes are
  let through.
- **MCP instructions**: `mcp.Server.Instructions` (`server/mcp/mcp.go`;
  `initialize` now takes the request), set in `routes.go` to
  `handlers.mcpInstructions` (`server/routes/mcp_tools.go`, which now imports
  `strings`, and `fiber` without a feature marker). `initialize` answers
  `instructions` pointing the agent at `mint_api_key`, `/api/api.md` and
  `/api/keys/self/revoke`.
- **Key list UI** (`static/js/keys.js` `statusCell`, `config/language.yaml`
  `api_keys.status_agent`, `api_keys.agent_minted_by`): an "agent key" badge and
  "made through MCP by key ...".
- **Tests**: `server/routes/agent_keys_test.go` (new);
  `mcp_parity_test.go`'s route walk skips `/api/keys/self/revoke`, which would
  revoke the key it walks with.

## After ad1a6f8

**Fixes from the Go and Python parity review. Every item is a fix; take them
together.** Run `scripts/api_docs.sh` after (the route docs and the error code
list changed) and the app's tests. These bring the Go template in line with the Python one,
so a client sees one answer from either.

- **A body over `server.body_limit` is answered like any other error.** The
  server refuses it before middleware runs, so the answer had no `X-Request-ID`
  and none of the security headers, and said "bad request". Now:
  - `statusText` says "request body too large" for 413.
  - `NewErrorHandler( pages , settings )` takes the settings. An answer with no
    request id gets one, and the security headers `SecurityHeaders` sends
    (`setSecurityHeaders`). `RequestID` calls the new `assignRequestID`.
  - Callers change: `main.go`, and tests that build `NewErrorHandler( x )`
    (`NewErrorHandler( x , nil )` leaves the headers off).
- **HSTS follows `server.secure_cookies`, not the scheme.** fiber's helmet sent it
  only on a request it saw as HTTPS, which behind Cloudflare Tunnel is never.
  helmet is gone: `securityHeaderList` in `server/middleware/middleware.go` is the
  plain list of headers (the same values helmet sent, plus `X-Robots-Tag`, the
  same list python-webserver sends), `setSecurityHeaders` sets it, and adds
  `Strict-Transport-Security: max-age=63072000; includeSubDomains` whenever
  `secure_cookies` is on. An app that changed the helmet config moves its change
  into the list.
- **MCP checks a message exactly as the Python template does**
  (`server/mcp/message.go`, new; `mcp.go`). A request `id` must be a string or an
  integer (`-32600`, "id must be a string or a number", for null, a boolean, a
  fraction, an array or an object). `params` that is not an object is `-32602`
  "params must be an object" for every method, with the empty values (null,
  false, 0, "", [], {}) read as `{}`; so is `arguments`, "arguments must be an
  object". A body that is JSON but not an object is `-32600` "invalid request"
  (it was a parse error), and a `protocolVersion` that is not a string is just
  an unknown one. `-32603` for an internal failure stays.
- **bcrypt cost 12 everywhere** (`encryption.bcryptCost`, was the library's 10).
  A hash made at 10 still verifies. A new login link, password or PIN takes
  about four times as long to hash. Tests would slow down as much, so
  `encryption.UseCheapBcryptForTests()` drops the cost to the minimum, called
  from a `TestMain` in `server/routes/fixture_test.go` and
  `server/models/helpers_test.go`.
- **A job name registered twice panics** with `jobs: job "x" is already
  registered`, as Python raises `ValueError`, instead of replacing the first
  (`server/jobs/jobs.go`).
- **An unknown first argument to the binary prints the usage on stderr and exits
  1** (`main.go`, with `manage.UsageText` and `config.CommandUsageText`). No
  arguments still starts the server.
- **`manage set-disabled` takes `-enable`** (re-enable; without it the command
  disables), as Python's `--enable`. `-disabled=true|false` still works and is
  deprecated; `-enable` wins if both are given. The usage text says so.
- **`manage` help text:** roles are "admin, user or viewer" (the flags and the
  `-role` errors), and the stale mention of a "standalone tool in the image" is
  replaced by `docker exec <name> /app/server manage ...`.
- **`config/defaults.yaml` and `config.example.yaml`: the comment on `app.name`**
  says what it feeds (the brand icon and manifest, the startup log, backups, the
  MCP server's name). The page title is `app.title` in `language.yaml`.
- **Webhook name and URL limits count characters, not bytes**
  (`ValidWebhookName`, `ValidWebhookTarget`; the routes already did). The
  receiver's answer is read up to 64 KiB and thrown away, so nothing changes
  there.
- **Webhook docs: dedupe on the payload `id`.** A resend is a new delivery with
  a new `X-Webhook-Delivery`, and the same body. The comment in
  `server/webhooks/webhooks.go` and `references/architecture.md` said the
  delivery id.
- **The maintenance 503 carries `"code": "maintenance"`** beside `error` (and
  `maintenance`), like every other refusal. `apidoc.CodeMaintenance` is in
  `ErrorCodes`, in the `code` enum of `apidoc.ErrorReply`, and in the code table
  in SKILL.md. `maintenance_test.go` checks it.
- **Route docs:** `GET /api/account/storage` no longer says a quota of 0 is no
  limit (`files.quota_bytes_per_user` is always above 0), and `GET /api/files`
  says it lists ready files only. Regenerate with `scripts/api_docs.sh`.
- **An unparseable stored record names `server.encrypt_at_rest`** as the likely
  cause (`db.decode`), as Python does.
- **`POST /api/keys/{key_id}/sign-in` on a service account's key** is 403 with
  code `service_account` (`serviceAccountRefusal`), not a 500.
- **A viewer may end several of its own sessions at once:**
  `POST /api/bulk/account/sessions/revoke` joins the single-session route in
  `security.ViewerMayCall`, so it is no longer refused `view_only`.
- **`scripts/run.bat` stamps the skill and its commit** (`main.skill`,
  `main.skillCommit`, read from `.skill-origin.yaml`), as `scripts/lib.sh` does,
  so `/api/me` is right for an app run from Windows.
- **`references/architecture.md`:** files do have MCP tools. Only the chunk
  upload route has none.
- Touches: `main.go`, `scripts/run.bat`, `config/defaults.yaml`,
  `config/config.example.yaml`, `server/apidoc/{apidoc,codes}.go`,
  `server/config/command.go`, `server/db/db.go`, `server/encryption`,
  `server/jobs/jobs.go`, `server/manage/manage.go`, `server/mcp/{mcp,message}.go`,
  `server/middleware/{errors,middleware,request_id}.go`,
  `server/models/webhook.go`, `server/routes/{api_keys,files,maintenance}.go`,
  `server/security/security.go`, `server/webhooks/webhooks.go`, the generated
  docs and route table, and the tests `body_limit_test.go`,
  `mcp_validation_test.go`, `TestRegisteringANameTwicePanics`,
  `TestBcryptHashesAtCostTwelveAndStillVerifiesOlderOnes`,
  `TestWebhookLimitsCountCharacters`, `TestAnUnreadableRecordNamesEncryptAtRest`
  and `TestTurningOnSignInForAServiceAccountsKeyIsRefused`.

**Upgrade `key-mint-button`: the owner can switch an admin key's key-minting on or off from the API keys screen.**
Needs: `api_keys`.
Marks: `setKeyMintKeys`, `mint_confirm`
- `static/js/api.js`: `setKeyMintKeys` (`POST /api/keys/{key_id}/mint-keys`, already here). `static/js/keys.js`: `mintButton`, and the "mints keys" and "minted by key" badges. `config/language.yaml`: `api_keys.mint_off_button`, `mint_on_button`, `status_mint`, `minted_by`, `mint_confirm`, `mint_turned_on`, `mint_turned_off`.

**`static/` is now identical in both webserver skills** (fixes, taken with the frontend):
- The API keys and MCP cards stay visible to a viewer, who may list its own keys; only the create forms carry `data-write` (they were on the whole panels). A viewer's key names are plain text.
- A user may choose a viewer role for a key it makes. An expired account's status badge is `warning`.
- `files.js`, `invites.js`, `portal.js`, `settings.js`, `vendor/README.md` and the navigation comment in `index.html` are reworded or merged with python-webserver's copies.

## After bf763ee

**Upgrade `brand`: every app gets its own monogram icon and accent color, and a choice of two looks (`app.look`: style1 or style2).**
Marks: `server/brand`, `/js/brand.js`, `--app-radius`, `app-brand-mark`
- New package `server/brand` (brand.go, icon.go, handler.go, brand_test.go):
  serves `/icon.svg`, `/favicon.ico`, `/icon-192.png`, `/icon-512.png`,
  `/apple-touch-icon.png`, `/site.webmanifest` and `/js/brand.js`, made from
  `app.name`, `app.accent` and `app.initials` (or a square `static/icon.png`),
  `private, no-cache` with an ETag. Registered in `routes.Register` just
  before the static catch-all; `static.Server` gains `FS()`.
- New dependency `golang.org/x/image` (the Go Bold font, sfnt, vector, draw).
- `static/favicon.ico` is deleted: the route answers it. An app with its own
  icon (a changed `favicon.ico`, a `static/favicon.svg`, `static/icon-512.png`,
  `misc/icon/icon.svg` and the like) must get a square 512px `static/icon.png`
  made from it, or the monogram replaces it. webserver-upgrade's `prepare`
  stages one (see "Keep the app's own icon" in its SKILL.md).
- Config: `app.accent` and `app.initials` (`[live]`, empty by default) and
  `app.look` (`[live]`, `style1` or `style2`, default `style1`) in
  `AppSection`, `Config`, the live reload, validation, `defaults.yaml` and
  `config.example.yaml`; `yamledit_test.go` gets sample values and a
  `commentStart` that ignores a `#` inside quotes.
- Every page's `<head>` (index.html, docs.html, errorpage.go): the four icon
  and manifest links, and `/js/brand.js` before `theme.js`. The navbar brand,
  the docs title and the error page show `/icon.svg` (`.app-brand`,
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
- `no_store_test.go` skips `brand.Paths` in the no-store sweep and checks
  they revalidate.
- Docs: new `references/ui.md`; SKILL.md, frontend.md and architecture.md
  point at it.

## After 0c98e8d

**Upgrade `owner-sign-in`: the owner may let ProjectPortal sign them in (portal contract capability `owner_sign_in`).**
Needs: `api_keys`.
Marks: `"owner_sign_in"`, `IssuePortalOwnerLink`, `SetPortalSignsInOwner`, `signs_in_owner`
- Off unless the owner switches it on, and only the owner can. The portal still
  never holds the owner's key. The cost, which the card's text says: whoever
  takes over the portal gets the same way in. The contract stays 3, and no new
  refusal code is added.
- `User.SignsInOwner` (json `signs_in_owner`), for service accounts only.
  `models.SetPortalSignsInOwner` (owner only, `ErrOwnerRequired` otherwise,
  `ErrNotService` for a person) and `models.IssuePortalOwnerLink` (a one-time
  15-minute link for the owner, made with the service key's lineage, so
  revoking the key voids it; `ErrOwnerSignInOff` until switched on).
- `POST /api/owner/portal/owner-sign-in` with user_id and on (owner).
  `POST /api/portal/owner-login-link` (key only, admin; service accounts only; `403`
  `forbidden` until switched on) answers the login link reply plus `user_id`,
  the owner's id. Connect takes an optional `owner_sign_in` bool.
  `GET /api/owner/portal` rows gain `signs_in_owner`. `/api/me` lists
  `owner_sign_in` while API keys are on (`capabilities()` in account.go).
- The card: a switch on the Connect form (on by default) and one per account in
  the status list (`portal.js`, `index.html`), with owner_sign_in_* and a new
  `description` under `portal:` in `config/language.yaml`. An app that took the
  card before needs both the HTML and the JS.
- Run `scripts/api_docs.sh` for the route table, `config/api.md`, `api.json`
  and mcp.*.
- Touches: server/models/portal.go, server/models/user.go,
  server/routes/portal.go, server/routes/account.go,
  `server/routes/routes_generated.go`, static/js/portal.js,
  static/index.html, `config/language.yaml`, the generated docs, and the test
  `TestThePortalSignsTheOwnerInOnlyOnceAllowed` (portal_test.go).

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
- `models.SetUserThemeAs` (with `ErrThemesFull`, `ThemeBuiltInsNone`,
  `themeDefaultsTx`) runs in one transaction behind `mayActOnTx`;
  `setUserTheme` in `server/routes/themes.go` checks the theme with
  `CleanThemes` first and maps the rest through `actOnRefusal`.
- `portal_conformance_test.go` gains the route (`// feature:appearance`).
- Touches: `server/models/themes.go`, `server/routes/themes.go`,
  `server/routes/account.go`, `server/routes/routes_generated.go`,
  `config/api.json`, `config/api.md`, `config/mcp.json`, `config/mcp.md`, and
  the tests `TestAnAdminGivesAnAccountATheme` (themes_test.go) and
  `portal_conformance_test.go`.

## After 608cadf

**Security fixes from the fifth review (2026-11-22, ProjectPortal + TodoBoard):
K1 to K5. Take them as one update.** Every item is a fix. Each one closes a way
for an API key to leave behind access that outlives revoking it or letting it
expire. Run the app's tests after. Then check by eye: the Users screen's
"reissue" on your own row, and the API keys card.

- **K1: a key reissuing its own account's login link follows the
  `/api/account/login-link` rules.**
  - **Was:** `reissueLogin` with `user_id` set to the caller's own account went
    round `may_sign_in` and the once/15-minute cap. An admin key got an
    unlimited link that never expires.
  - **Now:** a key pointed at its own account goes through `createMyLoginLink`.
    A browser session reissuing its own is unchanged.
  - **File:** `server/routes/admin.go`.
- **K2: what a key-born session makes answers to the key.**
  - **Was:** a browser session that a key's login link opened
    (`Session.MintedByKey`) could make keys and links that lived on after the
    key was revoked.
  - **New on the actor:** `security.Actor.LineageKey()` is the calling key, or
    the key behind the session. `KeyBorn()` says whether the session came from
    a key's link.
  - **Recorded as `MintedByKey`, so the revoke cascade reaches them:**
    - `loginLinkOptions`;
    - the four invite-link calls;
    - `mintKeyForUser`;
    - `createMyAPIKey` and `createAPIKeyForUser`, which now go through
      `models.IssueAPIKeyFor( store , actor_id , lineage_key , user_id , ... )`.
      The signature changed: the self case no longer calls `IssueAPIKey`.
  - **Refused with 403 `session_only` from a key-born session**
    (`keyBornRefusal`, in admin.go). Each would hand out a way in that nothing
    ties to the key:
    - setting a password, a PIN, or two-factor (start, confirm, disable);
    - `rotateMyAPIKey`.
  - `rotateSelf` keeps `KeyID()`.
  - **Files:** `server/security/security.go`, `server/models/api_key.go`,
    `server/routes/api_keys.go`, `server/routes/invite_links.go`,
    `server/routes/admin.go`, `server/routes/passwords.go`,
    `server/routes/two_factor.go`, `server/routes/account.go`.
- **K3: a key's expiry ends the sessions its links opened.**
  - **Was:** only revoking it did.
  - **Now:** `LoadSession` refuses a session whose `MintedByKey` key is no
    longer live (`keyBornSessionDead`, in api_key.go).
  - This means ProjectPortal's Open sessions end when the key that opened them
    expires.
  - **File:** `server/models/session.go`.
- **K4: a minted key cannot outlive its parent.**
  - **Now:** `capAtParentTx` brings `ExpiresAt` forward to the parent's. It runs
    when a key with a `MintedByKey` is issued, and in `SetAPIKeyExpiry`.
  - If the parent is gone or no longer live, the answer is
    `ErrParentKeyDead`: 403 on the issuing routes, 400 on the expiry routes.
  - **Was:** a 30-day portal key minted 365-day keys.
- **K5: nobody sets their own account expiry.**
  - **Was:** an admin cleared the expiry the owner gave them.
  - **Now:** `models.ErrExpirySelf` gives 403 (`server/models/expiry.go`,
    `owner.go`, `server/routes/admin.go`). The route's description says so.
- **Afterwards:** run `go generate ./server/routes` and `scripts/api_docs.sh`.
  App-specific key code mirrors these changes. TodoBoard's `issueAPIKey`
  carries board access: pass the lineage through it.
- **Tests:** `server/routes/key_lineage_test.go` (new):
  - `TestAKeyCannotReissueItsOwnLoginLink`
  - `TestAKeyBornSessionLeavesNothingBehind`
  - `TestAKeyBornSessionEndsWhenTheKeyExpires`
  - `TestAMintedKeyDiesWithItsParent`
  - `TestAnAdminCannotChangeTheirOwnExpiry`

  They are security tests, so `prune.py` keeps them in apps stamped
  `tests: false` too.

## After 917bdb0

**Upgrade `admin-sessions`: ProjectPortal reads an account's signed-in devices.**
Needs: `sessions`, `portal-account`.
Marks: `"admin_sessions"`, `"see the sessions of"`, `shows_ip`, `seesSessions`
- Phase 3b of the portal plan: person -> accounts -> sessions across apps.
  `GET /api/admin/users/{user_id}/sessions` (already in the template) is now a
  contract route, and `/api/me` lists `admin_sessions` while the `sessions`
  feature is in. The contract stays 3.
- `sessionsTarget` goes through `models.MayActOn` (`actOnRefusal`, "see the
  sessions of"): the owner's answers `owner_protected`, another admin's
  `owner_required` unless the owner asks. Before, any admin read another admin's.
  The revoke route shares it, and keeps the same answers.
- Addresses (`ip`) go to the owner and to service accounts (`IsService`), so
  the portal can match people by them. Other admins still get none, and
  `ip_name` stays the owner's.
- `static/js/app.js`: the Devices button follows the ladder (`seesSessions`).
- `portal_conformance_test.go` gains the route (`// feature:sessions`), and
  `contract_check.sh` GETs the first non-admin account's devices when the
  capability is listed: a PASS line for the devices, or a WARN when they come
  back without addresses.
- Touches: `server/routes/sessions.go`, `server/routes/account.go`,
  `static/js/app.js`, `scripts/contract_check.sh`, `config/api.json`,
  `config/api.md`, `config/mcp.json`, `config/mcp.md`, and the tests
  `TestReadingSessionsFollowsTheLadder` (sessions_test.go),
  `TestThePortalReadsAnAccountsDevices` (portal_test.go).

## After ea9f39c

**Portal contract v3: ProjectPortal works through an account of its own.**
The binding wire format is now SKILL.md's "Portal contract" (the same in both
webserver skills), and ProjectPortal's `CROSS_PROJECT.md` points there.
`portalContract` is 3. The fixes below land in every app. `portal-account`,
`key-rotation` and `actor-audit` are upgrades. A v2 portal ignores the new
fields.

**Account routes keep to the ladder: an account's key list too.**
Marks: `"list the keys of"`
Files: `server/routes/api_keys.go`, `server/routes/contract_test.go`, `SKILL.md`

- `listUserAPIKeys` refuses the owner's keys (`owner_protected`) and another
  admin's (`owner_required`) unless the owner asks. Any other admin could list
  them before.
- SKILL.md, Step 3: "Don't narrow account routes to the owner", after Rook.
  An app with an owner-only guard on an account route moves it to the ladder.
- Test: `TestASecondAdminRunsAccountsByTheLadder`.

**`/api/me` says what this caller may do: `owner`, `kind`, and the key's grants.**
Marks: `meKey`, `KindOrPerson`, `"key_grants"`
Files: `server/routes/account.go`, `server/models/user.go`, `server/routes/admin.go`

- `owner` (same as `is_owner`) and `kind` always. For an API key, `key`:
  id, name, role, may_mint_keys, may_sign_in, expires_at (left out when it
  never expires). Capability `key_grants`.
- Plumbing: `User.Kind` (`KindPerson`/`KindService`, empty reads as person),
  `IsService`. Users list rows add `kind`.
- Test: `TestMeSaysWhatThisCallerMayDo`.

**Every 4xx carries a machine-readable `code`.**
Marks: `CodeOwnerProtected`, `ErrorBody`, `decodeField`, `"error_codes"`
Files: `server/apidoc/codes.go` (new), `server/apidoc/route.go`, `server/apidoc/apidoc.go`, `server/routes/admin.go`, `server/routes/api_keys.go`, `server/routes/routes.go`, `server/routes/sessions.go`, `server/security/security.go`, `server/middleware/errors.go`, `server/mcp/mcp.go`, `server/routes/error_codes_test.go` (new), `config/api.json`, `config/api.md`

- `"error": "<sentence>"`, ` "code": "<code>"`, plus `field` on a 400 about one
  field. `refusal` gains `code` and `.coded( ... )`. Without one, the code
  follows the status (`apidoc.StatusCode`). The guards, the error handler and
  the request decoder send theirs through `apidoc.ErrorBody` / `apidoc.Refuse`.
- `error` text is unchanged: `forbidden` (code `not_admin`), `view_only`,
  `key_minting_off`.
- An app's own `refuse( 403 , ... )` for the owner rule adds
  `.coded( apidoc.CodeOwnerProtected )` / `CodeOwnerRequired`. Its own
  `c.Status(...).JSON( fiber.Map "error": ...  )` moves to `apidoc.Refuse`.
  `TestEveryRouteRefusesWithACode` finds what was missed.
- `ErrorReply` documents `code` (closed enum) and `field`. Capability
  `error_codes`, always on.
- Tests: `error_codes_test.go`.

**Contract conformance in every app, and against a live one.**
Marks: `contractCalls`, `contract_check.sh`
Files: `server/routes/portal_conformance_test.go` (new, keep it verbatim), `scripts/contract_check.sh` (new)

- One table of contract routes, run with a portal admin key, a user key
  (`not_admin`), a viewer key (`view_only`), and on the owner and another admin
  (`owner_protected` / `owner_required`).
- `scripts/contract_check.sh <base_url>` takes the key on stdin, makes GET
  calls only, and prints a PASS, WARN or FAIL line for each part.
  `TestTheContractCheckPassesThePortalsKey` runs it against the test app.

**`/api/me` says which template it came from: `skill`, `skill_commit`.**
Marks: `SkillCommit`, `read_skill_origin`
Files: `main.go`, `server/routes/routes.go`, `server/routes/account.go`, `scripts/lib.sh`, `scripts/build.sh`, `docker/lib.sh`, `docker/Dockerfile`

- Stamped with `-X main.skill` / `-X main.skillCommit` from
  `.skill-origin.yaml`'s `skill` and `commit`. Both are left out when the file
  is missing.
- Test: `TestMeSaysWhichTemplateItCameFrom`.

**Upgrade `portal-account`: ProjectPortal's own service account, Connect, and `manage portal-connect`.**
Needs: `api_keys`, `portal-contract`, `key-minting`.
Marks: `ConnectPortal`, `portal-connect`, `"service_accounts"`, `ErrServiceAccount`
Files: `server/models/portal.go`, `server/routes/portal.go`, `server/routes/portal_test.go`, `static/js/portal.js` (new); `server/models/owner.go`, `server/models/login_token.go`, `server/models/sign_in.go`, `server/models/user.go`, `server/models/two_factor.go`, `server/models/api_key.go`, `server/routes/admin.go`, `server/control/control.go`, `server/control/client.go`, `server/manage/manage.go`, `static/index.html`, `static/js/app.js`, `config/language.yaml`

- A service account is an admin, never the owner, and never signed into.
  `startSignInTx`, `IssueLoginLink`, `SetAPIKeySignIn`, two-factor setup,
  `TransferOwner`, role changes and create-user (`kind: "service"`) refuse it
  with `service_account` (`serviceAccountRefusal`).
- `SetAPIKeyMinting` also takes a service account's admin key, from the owner.
- `GET /api/owner/portal`, `POST /api/owner/portal/connect` (`name?`, ` days`,
  201, the key and its credential) and `POST /api/owner/portal/disconnect`.
  The card on `/admin/api-keys` (`portal.js`, `#portal-card`) and the
  **Service** badge on the accounts list.
- `manage portal-connect [-name] [-days]`, also over the control socket
  (`POST /v1/portal-connect`).

**Upgrade `key-rotation`: a key rotates its own secret.**
Needs: `api_keys`.
Marks: `RotateAPIKey`, `/api/keys/self/rotate`, `"key_rotation"`
Files: `server/models/api_key.go`, `server/routes/api_keys.go`, `server/security/security.go`, `server/routes/key_rotation_test.go`

- `POST /api/keys/self/rotate` (any key; on the viewer allow-list) and
  `POST /api/keys/key_id/rotate` (the owner's session, the owner's own key)
  answer `"credential": "..."`.
- Only the secret changes. The id, grants, lineage and expiry stay, and the
  expiry is never extended.

**Upgrade `actor-audit`: every admin action says who did it.**
Needs: `logs`.
Marks: `actor_key_name`, `EmitAs`, `via_named_key`
Files: `server/logs/entry.go`, `server/security/security.go`, `server/routes/audit.go`, `server/webhooks/webhooks.go`, `server/models/webhook.go`, `server/routes/admin.go`, `server/routes/api_keys.go`, `server/routes/files.go`, `server/routes/invite_links.go`, `server/routes/join.go`, `server/routes/portal.go`, `server/routes/webhooks_test.go`, `static/js/logs.js`, `config/language.yaml`, `server/routes/actor_audit_test.go`

- Admin entries' detail carries `actor_user_id` and `actor_name`, and for a
  key `actor_key_id` and `actor_key_name` (`logs.Actor.Fields`).
  `logs.Actor.KeyName`.
- Webhook payloads add `"actor"` with the same four fields (`EmitAs`,
  `webhookActor( c )`). `applyUserDisabled` takes the actor.
- The Logs screen shows "*name* · key *keyname*".

## After 60335af

**Portal contract v2: what ProjectPortal's Manage project screen calls.** The
binding wire format is "Portal contract v2" in ProjectPortal's
`CROSS_PROJECT.md`. Each part is its own upgrade, and an app that is behind
keeps working with the portal on contract v1. Every item below needs
`portal-contract`. After taking any of them run `go generate ./server/routes`
and `scripts/api_docs.sh`. Fixed in the same change: an existing test now
expects "role must be admin, user or viewer" (`typed_routes_test.go`).

**Plumbing `portal-contract`: `/api/me` says which contract it speaks and what of it is on.**
Marks: `portalContract`

- `server/routes/account.go`: `meReply` gains `contract` and `capabilities`
  (and `may_mint_keys`, with `key-minting`); `const portalContract = 2` and
  `handlers.capabilities()`, one `append` line per capability. When an
  upgrade below is left out, delete its line there: `viewer_role`,
  `account_expiry`, `key_minting`, `invite_links`. `key_sign_in` stays: it is
  `POST /api/account/login-link` taking a key with `may_sign_in` (the
  "After 2ad0dbf" entry); an app without `APIKey.MaySignIn` takes that entry
  first, or deletes the line too.
- The webserver-upgrade `status` reads `portalContract` to show each app's
  contract version.

**Plumbing `role-ranks`: roles are ranked viewer < user < admin.**
Marks: `RoleRank`, `LowerRole`

- `server/models/user.go`: `RoleViewer`, `RoleRank`, `LowerRole`;
  `ValidRole` takes viewer. `models.NarrowRole` (api_key.go) is `LowerRole`.
  `issueAPIKey` refuses a role ranked above the account's.

**Upgrade `viewer-role`: a viewer role that reads everything and changes nothing.**
Needs: `portal-contract`, `role-ranks`.
Marks: `ViewerMayCall`, `view_only`, `data-view-only`, `"viewer_role"`

- `server/security/security.go`: `ViewerMayCall`, `signingIn`,
  `Guard.ViewOnly` (403 `{"error":"view_only"}` for a viewer's session or key
  on anything but GET/HEAD/OPTIONS, logout, its own session revokes and
  cancelling its own login link; sign-in routes and `/mcp` pass).
  `server/routes/routes.go` mounts it right after the maintenance middleware.
  An app with its own write routes needs nothing more: the guard covers them.
- `server/mcp/registry.go`: `visibleTo` hides from a viewer key every tool
  `ViewerMayCall` refuses.
- Role enums take `viewer`: `createUserRequest`, `setUserRoleRequest`,
  `userRow`, `createAPIKeyRequest`, `apiKeyRow`, `meReply.role`; the error is
  "role must be admin, user or viewer".
- Frontend: `#view-only-banner` in `static/index.html` and
  `App.showViewOnly` (app.js) set `<html data-view-only>`; style.css hides
  `[data-view-only] [data-write]`. `data-write` goes on every control that
  writes (rename form, whose place `#display-name-text` takes for a viewer;
  the Sign in on another device card; password, PIN, two-factor, API keys,
  MCP and upload cards, the Appearance and Shortcuts menu entries, file
  delete), and an app adds it to its own. `files.js` `nameCell` is not
  editable for a viewer. The Users table's Role column is a picker
  (user/viewer/admin) in place of the Make admin/Make user button;
  `admin.make_admin_button`/`make_user_button` are gone, and
  `admin.role_viewer`, `role_picker_label`, `make_viewer_confirm`,
  `api_keys.role_viewer`, `app.view_only_badge`, `app.view_only_body` are new.
  Viewer options in `#new-role`, `#key-role`, `#mcp-key-role`,
  `#user-key-role`; `keys.js` `onTargetChange` offers roles up to the
  account's.
- Test: `TestAViewerReadsButChangesNothing` (`server/routes/contract_test.go`).

**Upgrade `account-expiry`: accounts that stop working at a set time.**
Needs: `portal-contract`.
Marks: `ExpireAccounts`, `account_expires_at`, `"account_expiry"`
Files: `server/models/expiry.go`

- `User.ExpiresAt`, `User.Expired`; `User.Disabled` is also true once it has
  passed, so every sign-in, session and key check refuses it at once
  (`server/models/user.go`). `TransferOwner` clears the new owner's expiry
  (owner.go).
- `server/models/expiry.go`: `CreateUserExpiring`, `SetUserExpiry`
  (`ErrExpiryPast`; never the owner; `mayActOnTx`), `ExpireAccounts`.
- `POST /api/admin/users` takes `account_expires_at`;
  `POST /api/admin/users/{user_id}/expiry` (`setUserExpiry`, MCP
  `admin_set_user_expiry`); `userRow` gains `expires_at` and `expired`
  (`server/routes/admin.go`).
- `server/jobs/housekeeping.go`: the `purge` job's first step is
  `models.ExpireAccounts` (disable, then revoke access).
- Frontend: Users status shows `admin.status_expired` or
  `admin.expires_note`; `Api.setUserExpiry`.
- Test: `TestAnAccountExpires`.

**Upgrade `invite-link-roles`: an invite link can make viewers.**
Needs: `invite_links`, `viewer-role`.
Marks: `JoinRole`, `IssueInviteLinkRole`, `invite_links.viewer_note`

- `InviteLink.Role`, `JoinRole`, `ValidInviteRole`, `IssueInviteLinkRole`;
  `JoinInviteLink` creates the account with `link.JoinRole()`
  (`server/models/invite_link.go`).
- `inviteLinkRequest.role` (user or viewer) and `inviteLinkRow.role`
  (`server/routes/invite_links.go`).
- `#invite-role` in `static/index.html`, `Api.createInvite( ..., role )`,
  the row's `invite_links.viewer_note`; `invite_links.role_label`.
- Test: `TestAnInviteLinkCanMakeViewers`.

**Upgrade `key-minting`: a key the owner allows may make keys, with lineage.**
Needs: `api_keys`, `portal-contract`, `role-ranks`.
Marks: `MayMintKeys`, `key_minting_off`, `revokeKeysMintedByTx`, `"key_minting"`

- `APIKey.MayMintKeys`, `APIKey.MintedByKey`, `MintAPIKey` (role capped at
  the account's, never the owner), `SetAPIKeyMinting` (owner only, own
  admin-role key a person made), `revokeKeysMintedByTx`;
  `SetAPIKeySignIn` refuses a minted key (`ErrAPIKeyMinted`)
  (`server/models/api_key.go`). `VoidLinksMintedByKeyTx` (login_token.go)
  calls `revokeKeysMintedByTx`, so revoking, deleting, revoke-access,
  disabling, demoting and deleting the account all revoke the chain.
- Routes (`server/routes/api_keys.go`): `POST /api/keys/{key_id}/mint-keys`
  (session only), `POST`/`GET /api/admin/users/{user_id}/keys`
  (`mintKeyForUser`, `listUserAPIKeys`), and `POST /api/admin/keys/{key_id}/revoke`
  is no longer `SESSION_ONLY`: a key needs `may_mint_keys` (`keyMintingOff`)
  and may not revoke the owner's keys. All three are `mcp_http`, no tool.
  `apiKeyRow` gains `may_mint_keys` and `minted_by_key`.
- The rewritten `RequireSession` comment in `server/security/security.go`.
- Tests: `TestAKeyMintsKeysWithLineage`, `TestOnlyTheOwnerLetsAKeyMint`.

## After c1e33cb

**URLs are paths: screens move from `#hash` to `/area/name`.**
Marks: `data-path`, `signedOutReason`, `IsScreen`
Files: `static/index.html`, `static/docs.html`, `static/js/{nav,app,api,dom,jobs,sessions,logs,two_factor,settings,live,track}.js`, `server/static/static.go`, `server/static/static_test.go`, `server/static/frontend_rules_test.go`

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
- `server/static/static.go`: `screenPath`, `signedOutPaths`,
  `Server.IsScreen` (reads index.html from the fs each time a path has no
  file); `Handler` serves index.html for those paths and still 404s the rest.
- Tests: `TestURLsArePaths` in `frontend_rules_test.go`,
  `TestScreenPathsGetThePage` in `static_test.go`.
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
Files: `server/config/live_test.go`

Since 145e4d4 the defaults ship `trusted_proxies` filled in, so turning
`server.trust_proxy` on alone is valid and the save-refuses-invalid-values
test failed in every app with the `settings` part. The case `{ "server.trust_proxy": true }` is now
`{ "server.trust_proxy": true , "server.trusted_proxies": []any{} }`, which is still refused.

**Fix (S22): revoke-access and delete-user end the login links and sessions the account's API keys made.**
Marks: `TestRevokingOrDeletingEndsWhatTheKeysMade`
Files: `server/models/credentials.go`, `server/routes/ways_in_test.go`

Revoking a user's access, or deleting the user, stopped their API keys but
left what those keys had made in other accounts: unused login links still
signed in, and browsers those links had signed in stayed signed in. Disabling
and demoting already ended them (S20). Now these two do the same.

- `revokeAllCredentials` and `DeleteUser` call `voidWhatKeysMadeTx( tx , user_id )` inside the same transaction (feature `api_keys` only).
- `DeleteUser` calls it before the `DeleteWhere` on `BucketAPIKeys`, because it finds the keys by account.
- The new test covers both routes: the links stop redeeming, the browsers they
  signed in are signed out, and a session no key made stays.

## After 70b6415

**Upgrade `fresh-assets`: text assets revalidate by ETag, open pages pick up frontend changes (`server.live_reload`), and move onto a new build by themselves.**
Marks: `ETagMatches`, `livereload`, `live_reload`, `Fresh.notice`, `X-App-Version`, `Fresh.swap`, `Live.init`
Files: `server/static/static.go`, `server/static/static_test.go`, `server/livereload/livereload.go` (new), `server/assets/assets.go`, `server/config/config.go`, `server/config/yamledit_test.go`, `config/defaults.yaml`, `config/config.example.yaml`, `server/routes/routes.go`, `server/routes/no_store_test.go`, `server/middleware/no_store.go`, `main.go`, `static/js/live.js` (new), `static/js/fresh.js`, `static/js/api.js`, `static/js/nav.js`, `static/js/app.js`, `static/js/files.js`, `static/js/settings.js`, `static/index.html`

`no-store` made the browser download every script and stylesheet again on every
load (about 125 KB gzipped, plus Bootstrap), and nothing told an open page that
anything had changed.

- `server/static/static.go`: `sendText` sends `Cache-Control: private,
  no-cache` and `ETag( body )` (weak, FNV-64 of the bytes), and answers `304`
  before gzipping when `ETagMatches( If-None-Match , tag )`. `sendText` takes
  a `keep` flag: `ServeIndex` (the login and join pages, whose URLs hold a
  credential) and `ServeFile` (the docs page) pass false and stay `no-store,
  private`. Package comment updated. Images keep their week.
- `server/livereload` (new, core): `New( dir )` polls mtimes and sizes every
  300 ms (`dir` "" watches nothing, only restarts show); `Handler` is a
  long-poll (`?boot=&since=`, held up to 25 s) answering `{ boot , stamp ,
  changed }`; `Close` releases waiters.
- `config/defaults.yaml` (and `config.example.yaml`): `server.live_reload:
  auto` after `announcement`, `[restart]`, with its comment. `config.go`:
  `FileServer.LiveReload`, `Config.LiveReload`, the `LiveReloadAuto/Always/Never`
  constants, `Validate` refuses anything else, `Config.LiveReloads( version ,
  static_dir )` (auto: `version == "dev"` and served from disk).
  `yamledit_test.go`'s `sampleValue` gets `"server.live_reload": "always"`.
  Values are not on/off: YAML 1.1 reads those as booleans.
- `server/assets`: `Bundle.StaticDir`, the absolute disk path or "".
- `main.go`: `handlers.LiveReload = livereload.New( bundle.StaticDir )` when
  `cfg.LiveReloads( version , bundle.StaticDir )`, closed on shutdown before
  `drain()`.
- `server/routes/routes.go`: `Handlers.LiveReload`; `app.Use( "/api" , ... )`
  sets `X-App-Version`; `GET /api/live` after `mountDeclared` only when
  `LiveReload` is set (never in tests, never in the API docs).
- `routes/no_store_test.go`: index.html must say `private` and `no-cache`;
  `middleware/no_store_test.go` wants `private, no-cache` for `/index.html`;
  `static/static_test.go` gains `TestTextAssetsRevalidate`.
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
a `.js`: the page reloads onto the same screen. A stamped build answers 404 on
`/api/live` unless `server.live_reload: always`, and then a saved `.js` waits
for the next screen change; deploying a new version under an open page makes
the next screen change a full load.

**Upgrade `theme-top-bar`: the navbar has its own colors, and OSU and WSU put their brand on it.**
Marks: `barText`, `--app-bar`, `--app-bar-muted`, `top_bar`, `muted(`
Files: `static/js/theme.js`, `static/css/style.css`, `static/js/themes_editor.js`, `config/language.yaml`, `server/models/themes.go`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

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
- Server: `"bar"` and `"barText"` in `ThemeOverrideFields` and both override descriptions (`server/models/themes.go`). Then refresh the API docs.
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
Files: `config/defaults.yaml`, `config/config.example.yaml`, `docker/run.sh`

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
- An existing app keeps its own `config/config.yaml`: set the same three keys
  there by hand. Use that host's actual bridge gateway, and keep
  `docker.bind_address` on loopback.

Check: behind the tunnel, the Logs screen shows each visitor's own address,
not 172.17.0.1.

**Fix: the readable API and MCP links show without `app.repo` (`/docs/api`, `/docs/mcp`).**
Marks: `api_doc_url`, `mcp_doc_url`, `/docs/`, `docs.js`
Files: `static/docs.html`, `static/js/docs.js`, `static/css/docs.css`, `static/vendor/marked/marked.min.js`, `static/vendor/dompurify/purify.min.js`, `static/vendor/README.md`, `static/js/keys.js`, `static/js/mcp.js`, `config/language.yaml`, `server/routes/api_docs_md.go`, `server/routes/api_docs_md_test.go`, `server/routes/routes.go`, `server/routes/routes_generated.go`, `server/routes/account.go`, `server/routes/api_docs_test.go`, `server/static/static.go`, `main.go`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

The "readable version (api.md)" and "(mcp.md)" links on the API keys and MCP
cards only showed when `app.repo` was set, because they pointed at the
repository's rendering and the server kept no copy. An app with no repo
showed only the JSON links. Now `/api/me` says where each readable reference
is (`api_doc_url`, `mcp_doc_url`): the repository's file when `app.repo` is
set, else this server's `/docs/api` or `/docs/mcp` page, which fetches the
Markdown (signed in) and renders it with marked and DOMPurify, Bootstrap
tables included. TodoBoard has had this since its commit 49.

- Server: `server/routes/api_docs_md.go` (new: `GET /api/api.md`, `GET /api/mcp.md`, `ShowDocsPage`, `apiDocURL`, `mcpDocURL`), `server/routes/routes.go` (`APIDoc`, `MCPDoc`, `app.Get( "/docs/*" , ... )` after `/join/*`), `main.go` (embeds `config/api.md` and `config/mcp.md`), `server/static/static.go` (`ServeFile`), `server/routes/account.go` (`api_doc_url`, `mcp_doc_url` in `/api/me`), `server/routes/api_docs_test.go` (`"GET /docs/*"` in `notDocumented`), `server/routes/api_docs_md_test.go` (new). Then refresh the API docs.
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
Marks: `jsonschema_extras:"x-feature=`, `key == "x-feature"`
Files: `server/routes/account.go`, `server/routes/admin.go`, `server/routes/sessions.go`, `server/routes/passwords.go`, `server/models/credentials.go`, `server/apidoc/reflect.go`, `config/api.json`, `config/api.md`, `config/mcp.json`, `config/mcp.md`

The scaffold cut a left-out feature's routes from `config/api.json` but kept
its fields (`has_password`, `username`, ...) and left `api.md` and `mcp.md`
whole, so `TestAPIDocsAreCurrent` failed in a new app with `--tests`.

- Every API struct field with a `// feature:X` marker also has
  `jsonschema_extras:"x-feature=X"` in its tag (`meReply`, `userRow`,
  `models.Revoked`, the session's `ip_name`, `/api/login/options`' `two_factor`).
  A new feature-only field in an app's own reply wants the same tag.
- `server/apidoc/reflect.go`: `nullable` keeps `x-feature` outside the `oneOf`,
  beside the description.
- `config/api.json` (and the other three, regenerated): the fields gain
  `"x-feature"`. An app runs `scripts/api_docs.sh` after taking the tags.
- Skill only: `scripts/prune.py` drops those fields from `api.json` and renders
  `api.md` and `mcp.md` again from what is left.

## After 3073105

**Fix: outline primary buttons stay readable in every theme (`accentText`).**
Marks: `accentText`, `--app-accent-text`, `outline_primary`
Files: `static/js/theme.js`, `static/css/style.css`, `static/js/themes_editor.js`, `config/language.yaml`, `server/models/themes.go`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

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
- Server: `accentText` is an override name `server/models/themes.go` (`ThemeOverrideFields`, and the two override descriptions).
  Then refresh the API docs.

Check: on Appearance, OSU switched to Dark: the Use buttons read in gray.

**Upgrade `theme-builtins-seen`: new built-in themes reach saved theme lists.**
Marks: `builtins`, `themes_builtins`, `withNewBuiltIns`, `builtInsSeen`
Files: `server/models/themes.go`, `server/models/user.go`, `server/routes/themes.go`, `server/routes/account.go`, `server/routes/themes_test.go`, `static/js/theme.js`, `static/js/api.js`, `static/js/themes_editor.js`, `config/api.json`, `config/mcp.json`, `config/api.md`, `config/mcp.md`

Before this, a built-in theme added to `Theme.builtIn` (OSU, say) never showed
for anyone whose account, or whose admin defaults, had saved a list: the saved
list was a copy of the built-ins at the time. Now each saved list keeps which
built-in themes it has seen, and the browser adds newer ones.

- Server: `builtins` (0 to 1000) on `POST /api/account/themes` and `POST
  /api/admin/theme-defaults`; `themes_builtins` in `/api/me` and the account
  themes reply, `builtins` in both defaults replies. Stored as
  `themes_builtins` on the user and, for the defaults, meta key `theme_defaults_builtins`; going
  back to the defaults or the built-ins drops it. Test:
  `TestThemeListsKeepTheBuiltInsTheyHaveSeen`.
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
Marks: `MountBulk`, `ForBulk`, `BulkReply`, `bulk_of`
Files: `server/apidoc/bulk.go`, `server/routes/bulk_test.go`, `server/routes/bulk_mcp_test.go`

One request changes many things: `{"items": [...], "shared": {...}}`, up to
100 items, each run through the route's own handler and checks, in order,
with a result per item; one failing does not stop the rest (see "Bulk routes"
in `references/architecture.md`).

- `server/apidoc/bulk.go` (new): `MountBulk`, `DeclareBulk`, `CallBulk`,
  `BulkReply`/`BulkResult`, `LogFailure`, the bulk schemas.
  `server/apidoc/route.go` (`declared.bulkOf`, `InputSchema`) and `apidoc.go`
  (`Op.BulkOf`, `x-bulk-of`, the bulk body in `operation`).
- `server/apidoc/routegen/routegen.go`: the `bulk` and `bulk_path` keys, their
  checks (`checkBulk`), `bulkOp`/`bulkTool`, and the bulk entries in the
  route table; tests in `routegen_test.go`.
- `server/mcp/route.go`: `ForBulk`.
- `server/routes/routes.go`: `apidoc.LogFailure = bulkFailure` (imports `log`
  and `middleware`).
- `bulk=True` on the template's own single-thing actions: files delete and
  restore; admin disable, delete, revoke access, role, reset two-factor and
  cancel login link; session revokes (yours and an account's); invite link
  switch on, revoke, delete and restore. An app takes whichever of those it
  wants, and adds `bulk=True` to its own routes where people change many at
  once (TodoBoard: card update, move, archive, delete, label).
- Then `go generate ./server/routes` and `scripts/api_docs.sh`.

## After 4eb03a2

**Security fixes from the fourth review (2026-11-15): S19 to S21. Take them as
one update.** Every item is a fix. Login links, `may_sign_in`,
`reissue-login` and `reset-two-factor` behave as before. Run the app's tests
after, then check sign-in and Users by eye.

- **S19: signing in through a link an admin reissued is logged on the
  account.** `LoginToken.IssuedBy` (set in `models.IssueLoginLink` when
  `ActorID` is someone else's account), carried by `SignInRules`, the
  two-factor challenge and `SignIn` onto `Session.IssuedBy`; the sign-in entry
  reads "signed in with a link issued by <admin>" (`handlers.issuer`,
  auth.go), or "..., through a link issued by <admin>" after a code
  (two_factor.go), with `issued_by` in its detail. Take
  `server/models/login_token.go`, `sign_in.go`, `session.go`,
  `server/routes/auth.go`, `two_factor.go`. An app whose sessions reach
  secrets (E2EEDB's keyring) also logs each read and says in its README that
  an admin can sign in as anyone below them. Test:
  `TestSigningInThroughAnAdminsLinkIsLogged` (`server/routes/ways_in_test.go`).
- **S20: disabling or demoting an account ends what its API keys made.**
  `models.voidWhatKeysMadeTx` (api_key.go) runs `VoidLinksMintedByKeyTx` for
  every key the account holds, inside `SetUserDisabledAs` (on disable) and
  `SetUserRole` (on losing admin): unused login links those keys made or
  reissued, the browsers they signed in in any account, waiting two-factor
  sign-ins and invite links all end. They used to outlive the right that made
  them. Take `server/models/user.go`, `api_key.go`. An app with its own record
  of what a key made (E2EEDB's key lineage) checks the making account there
  too. Test: `TestLosingTheRightEndsWhatTheKeysMade`.
- **S21: the request log's skip list reads the path as the router does.**
  `skipRequestLog( method , path , settings )` matches `normalisedPath` (lower
  case, no trailing slash), which `budgetFor` now shares
  (`server/middleware/request_log.go`, `middleware.go`); the `RequireSession`
  comment in `security.go` now says a key makes its own login link only with
  `may_sign_in`. Test: `TestSkippedPathsIgnoreCase`.

## After 2ad0dbf

**S9 gets an opt-in: a key may make sign-in links once you switch it on.**
A feature. Take it with the S9 fix, or after it. Off by default, so an app
that takes it behaves as after 236539f until someone flips the switch.

- `APIKey.MaySignIn` (`server/models/api_key.go`), `models.SetAPIKeySignIn`
  (only the key's own account; switching off voids the key's unused login
  links) and `models.KeyLoginLinkTTL` (15 minutes).
- `POST /api/keys/{key_id}/sign-in` (`setMyAPIKeySignIn`, session-only, no
  admin version) in `server/routes/api_keys.go`; `apiKeyRow` gains
  `may_sign_in`.
- `POST /api/account/login-link` is no longer `SESSION_ONLY`: a key without
  the switch gets 403, a key with it gets a link that works once, for at most
  15 minutes. The `create_my_login_link` MCP tool is back
  (`server/routes/account.go`). Run `go generate ./server/routes` and
  `scripts/api_docs.sh`.
- The API keys card: a "Sign-in links: off/on" button on your own keys
  (`static/js/keys.js` `signInButton`, `statusCell`; `Api.setKeySignIn` in
  `static/js/api.js`) and the `api_keys.sign_in_*` and `status_sign_in`
  strings in `config/language.yaml`.
- An app that kept its own MCP tool for this (TodoBoard) points it at the same
  check instead of removing it.
- Tests: `TestAKeyMakesItsOwnLoginLinkOnlyWhenAllowed` (admin_test.go, replaces
  `TestNoKeyMakesItsOwnLoginLink`), `TestMCPAccountTools`.

## After 236539f

**Security fixes from the third review (2026-11-15): S9 to S17. Take them as
one update.** Every item is a fix. Run the app's tests after, then check
sign-in, Settings and the API keys card by eye. Two of them sign everyone out
once (S12's cookie subkey, S16's cookie name); say so before deploying.

- **S9: no API key can make a login link for its own account.**
  `POST /api/account/login-link` is now `access=SESSION_ONLY`, and the
  `create_my_login_link` MCP tool is gone (a key got an unlimited link, redeemed
  it, and had a browser session: keyring, owner screens, minting keys). Take
  the declaration and handler in `server/routes/account.go`, run
  `go generate ./server/routes` and `scripts/api_docs.sh`. An app with its own
  MCP tool that mints a link for the caller (TodoBoard's `create_my_login_link`)
  removes it or makes its route session-only too. Tests:
  `TestNoKeyMakesItsOwnLoginLink` (admin_test.go), `TestMCPAccountTools`.
  Afterwards, look in the activity log for `own login link created` entries
  with `by_key`; revoke any key behind one nobody can explain.
- **S11: `Cache-Control: no-store, private` and `Vary: Cookie, Authorization`
  on every response the static server did not serve.** New
  `server/middleware/no_store.go`, used in `main.go` right after `Metrics`,
  before `Recover`. Tests: `server/middleware/no_store_test.go`,
  `server/routes/no_store_test.go`.
- **S10: the rate limiter.** `RateLimit( settings , logger )` takes the logger
  (main.go passes it; tests pass nil). An IPv6 client is counted by its /64
  (`rateKey`); a request carrying `CF-Connecting-IP`, `X-Forwarded-For` or
  `X-Real-IP` while `server.trust_proxy` is off logs one warning per process;
  the first 429 a budget gives per window is logged, to the server log and as a
  `system` entry. Take `server/middleware/middleware.go`. Tests:
  `TestIPv6IsCountedByItsSlash64`, `TestProxyHeadersAndRefusalsAreLogged`.
- **S12: database records are bound to where they sit, and each purpose has
  its own subkey.** `encryption.SubKey( secret , purpose )` (keyed BLAKE2b) for
  `db`, `logs`, `cookie`, `totp`, `files`, `webhooks`; every bolt value is
  sealed with the `db` subkey and associated data `bucket || 0x00 || key`, so a
  record copied to another key no longer opens. Take `server/encryption`,
  `server/db/db.go` and `migrate.go` (`encode`/`decode`/`open` take bucket and
  key; `EncodeValue`/`DecodeValue` too, so an app calling them passes both),
  `server/models/rekey.go` (fields now name their purpose, and an `init` sets
  `db.FieldRekey`), the subkey call sites in `two_factor.go`, `webhook.go`,
  `file.go`, `server/security/security.go`, `server/logs/writer.go` and
  `store.go`, and `server/backup/backup.go`. An app field of its own sealed with
  the secret key goes into `rekeyFields` with a purpose, and its seal/open calls
  use `encryption.SubKey`. **The database re-seals itself once**: the first
  start on this version copies `app.db` to `app.db.before-reseal-<time>`, then
  rewrites every record in one transaction (`[reseal]` in the log). Take a
  backup first. Old log lines still read. Restoring an older backup re-seals it
  too. Tests: `server/db/sealing_test.go`, `server/encryption/subkey_test.go`,
  `server/models/reseal_test.go`.
- **S13: `server.trusted_proxies` refuses any range wider than /8 (IPv4) or /16
  (IPv6)**, not only the strings `0.0.0.0/0` and `::/0` (`narrowEnoughProxy` in
  `server/config/config.go`). The `trust_proxy` comment in `defaults.yaml` and
  `config.example.yaml` now suggests the exact Docker gateway (`172.17.0.1`)
  instead of `172.16.0.0/12`, and Cloudflare Tunnel's settings. An app whose
  config.yaml lists `172.16.0.0/12` or wider now refuses to start, naming the
  entry: change it to the gateway address. Test: `TestATrustedProxyRangeIsNarrow`.
- **S14: renaming and restoring follow the ownership rules.** `RenameAPIKey`
  takes the actor and calls `mayActOnIDTx` (the admin rename route answers 403
  for the owner's or another admin's key). `unmarkDeleted` takes the owner's id:
  what the owner deleted only the owner restores (`ErrRestoreOutranked`, 403),
  for keys, invite links, files and webhooks. Tests:
  `TestOnlyTheOwnerRenamesAnAdminsKey`, `TestWhatTheOwnerDeletedOnlyTheOwnerRestores`.
- **S15: turning two-factor on ends the account's other sessions, and an admin
  resetting it ends all of them.** `ConfirmTwoFactorSetup` takes the session to
  keep. Tests: `TestTurningTwoFactorOnEndsOtherSessions`,
  `TestResettingTwoFactorEndsEverySession`.
- **S16: small hardening.** Any `Authorization` header is a key attempt, split
  on any whitespace, and a bad one is nobody (`hasBearer`, `resolveAPIKey`).
  The session cookie is `__Host-<cookie_name>` while `secure_cookies` is on
  (`Config.SessionCookieName`, used everywhere the cookie is read or written;
  **this signs everyone out once**). The `auth.two_factor` comment, and so the
  Settings screen, says that switching it off lets enrolled accounts in without
  a code. Tests: `TestABearerHeaderWinsOverTheCookie`,
  `TestTheSessionCookieIsHostPrefixedWhenSecure`.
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
  optional port and an optional `/`. Take `validPublicURL` and its pattern
  (`originPattern`) in `server/config/config.go`, and the .bat lines that print a URL, which now
  use `setlocal EnableDelayedExpansion` / `echo(!url!` / `endlocal`. Test:
  `TestPublicURLIsAPlainOrigin in server/config/public_url_test.go`. An app whose config.yaml has an odd `public_url` will now refuse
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
  `docker/run.sh`. Test: `TestDockerChangesWaitForAYes in server/config/scripts_test.go`. Tell the user: anything that runs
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
`openapi.json` -> `api.json` change: the `//go:embed` in main.go, the `@route` in `server/routes/openapi.go`, `openAPIURL` in account.go, `server/apidoc`, the About link and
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

**Routes: one annotated method per route (2026-11-13). Required, and an app's
own routes need converting too.** Each route is a flat, unexported method on
`*Handlers`, and the last thing in its doc comment is its declaration,
`// @route(...)`, spelled exactly like the Python template's decorator.
`go generate` (`server/apidoc/gen`) reads them and writes
`server/routes/routes_generated.go`, which mounts every route behind the
guards its declaration implies and registers every MCP tool. The request and
reply types parse and check every request, encode the reply, and are the only
source of `config/openapi.json`, `api.md`, and each MCP tool's input schema.
The template has no `*_api.go` files, no hand-written `InputSchema`, and no
route groups left.

```go
// cancelLoginLink stops an account's live login link working, without
// making a new one. (For developers: this part never reaches the docs.)
//
// @route("POST /api/admin/users/{user_id}/cancel-login-link", summary="Stop an account's login link working",
//     tag="Admin", role=ADMIN, errors=(404,),
//     description="Void an account's live login link without making a new one: a link that went somewhere it "
//         "should not have.",
//     mcp_note="Devices it already signed in stay signed in; admin_revoke_access ends those too. Answers with "  // feature:mcp
//         "removed: 0 or 1.",  // feature:mcp
//     mcp="admin_cancel_login_link", destructive=True,  // feature:mcp
// )
func ( handlers *Handlers ) cancelLoginLink( c fiber.Ctx , in *userIDPath ) ( reply *cancelLoginLinkReply , err error ) {
```

- **The declaration** (the full list is in `server/apidoc/routegen/routegen.go`):
  - It reads like Python: `"strings"` (adjacent ones join, so long text
    wraps over lines), `ADMIN`/`OWNER`, `PUBLIC`/`SESSION_ONLY`/`KEY_ONLY`,
    `True`/`False`, tuples `errors=(404, 409)`, lists `use=[...]`. A route
    copies between the templates with only its Go expressions changed.
  - The first argument is `"METHOD /path/{param}"`. Every `{param}` must be a
    `path:"..."` field of the request type.
  - Then the `apidoc.Op` fields (`summary`, `description`, `tag`, `access`,
    `role`, `feature`, `status`, `errors`, `mcp_http`, ...), `no_switch`, and
    `use=[...]`: extra middleware, as Go expressions.
  - `mcp="tool_name"` gives the route its MCP tool, with `read_only`,
    `destructive`, `admin_only` (on by default for `role=ADMIN`), and the Go
    expressions `enabled=` and `call=`. The tool's title is the summary, with
    ` (admin)` for an admin-only tool, and its description is the
    description, then `mcp_note="..."`: words only the tool shows (tool
    names, `login_url`). `mcp_title=`/`mcp_description=` replace them for a
    tool whose words must differ from its route's. Each tool line ends with
    `// feature:mcp`, so pruning mcp cuts exactly those.
  - It ends with `// )` on its own line, after the developer doc comment.
    An unknown key, a bad value or a key set twice stops the generator, by
    file and line.
  - The method is `( c fiber.Ctx , in *In ) ( *Out , error )`, or
    `( c fiber.Ctx , in *In ) error` for a route that writes its own reply.
- **Guards are derived, in this order:**
  1. the feature's switch, from `featureGuards` in `routes.go` (404 while it
     is off; `no_switch=True` opts a route out);
  2. `RequireLogin`, or `RequireAdmin` (`role=ADMIN`), `RequireOwner`
     (`role=OWNER`, which is session-only too) or `RequireAPIKey`
     (`access=KEY_ONLY`);
  3. `RequireSession` for `access=SESSION_ONLY`;
  4. then the `use=[...]` expressions.
- **Error statuses are derived** from the same facts: 400 for a request with
  fields or a csrf token, 401/403/404 from the guards. `errors=` lists only
  what the handler itself answers.
- **Framework.**
  - New: `server/apidoc/route.go` (`Mount`, `MountStream`, the request
    checks, MCP argument decoding), `server/apidoc/reflect.go` (schemas from
    `github.com/invopop/jsonschema v0.14.0`, new in `go.mod`),
    `server/apidoc/routegen` and `server/apidoc/gen` (the generator), and
    `server/mcp/route.go` (`mcp.ForRoute`, `mcp.ForStream`, `mcp.Answer`).
  - A tool's `call=` is `func( call *mcp.Call , in *In , serve ... ) ( any , error )`,
    given the route's handler: `withLoginLinkURL`, `withJoinURL`.
  - Removed: `server/apidoc/schema.go`, `apidoc.Doc`,
    `Op.Method`/`Params`/`Body`/`Reply`, `mcp.Tool.InputSchema`/`Route`,
    `Call.Bind`, `registerAccountTools`/`registerFileTools`, and every
    `app.Group` in `routes.go`.
  - Added to `Op`: `NoCSRF` and `RawBody`.
  - `routes.go`: `//go:generate go run ../apidoc/gen`, `featureGuards`, and a
    `Register` that mounts only the login and join pages, `mountDeclared` and
    the catch-alls.
  - New `RequireLogs`: the log's routes are always mounted, and answer 404
    while logs are off.
  - `scripts/api_docs.sh` runs `go generate ./server/routes` first, and
    `TestTheRouteTableIsCurrent` fails while the table is stale.
  - `refusal` gains `Error`/`Send`/`Refused`, so a handler returns it as its
    error.
  - Pagination is typed: `Page`, `Direction`, `Paged`, `cutPage`,
    `sortedPage`, with `matchRows`/`sortRows` over typed rows. `sendPage`,
    `sendSorted` and `toolPage` are gone.
  - CSRF is checked by the framework (body `csrf_token`, or `X-CSRF-Token` for
    a raw body), so handlers no longer call `CheckCSRF`.
- **Every template route and tool converted.** Named schemas moved out of
  `schemas_api.go` next to their routes or models: `models.LoginLinkInfo`,
  `models.Revoked` and `models.Theme` carry `APIName`. The helpers
  `setUserDisabled`/`revokeAccess` are now `applyUserDisabled`/
  `revokeCredentials`, since their names went to the handlers.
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
  - A feature's switch now runs first, so a signed-out call to a switched-off
    feature is 404, not 401.
  - With the route groups gone, a signed-out call to an unknown `/api/` path,
    or to an owner route, is 404 (it was 401), as in the Python template.
  - `POST /api/admin/users/{user_id}/reset-two-factor` is 404 while
    two-factor is off.
  - The log's routes exist while logs are off, and answer 404.

**Converting an app's own routes** (they stop compiling: `apidoc.Doc` and
the route groups are gone). For each route in an app `*_api.go`:

1. **Request type.** Turn the handler's request struct into the route's
   request type:
   - add `path:"id"` / `query:"q"` fields for what it read from `c.Params` /
     `c.Query`;
   - move the doc struct's tags onto it:
     `doc` → `jsonschema_description`;
     `enum:"a|b"` → `jsonschema:"enum=a,enum=b"`;
     `minimum`/`maximum`/`minLength`/`maxLength` → `jsonschema:"..."`;
   - put each hand check's 400 text in `error:"..."`;
   - drop `CSRFToken`.
2. **Reply type.** Replace the `fiber.Map` reply with a reply struct, taking
   the reply doc struct's fields and tags. A field the handler always sends
   has no `omitempty`.
3. **Handler.** Make it a flat method,
   `func ( handlers *Handlers ) x( c fiber.Ctx , in *xRequest ) ( reply *xReply , err error )`,
   ending its doc comment with `// @route(...)`:
   - first the method and the full path, `"POST /api/x/{x_id}"`;
   - then the old `Op`'s fields, less `Params`/`Body`/`Reply`, with
     `errors=(...)` only for what the handler itself answers;
   - `use=[...]` for any middleware its mount had beyond what the
     declaration implies (`sameOrigin( ... )`, say).
   Delete the bind, the CSRF check, the id parsing and the checks the type
   now makes, and return `refuse(...)` as the error. Bytes and streams return
   only `error`, with `reply_type=`.
4. **Mount.** Delete its line in `routes.go`, and any group that is left
   empty. A feature of the app's own that can be switched off while the server
   runs gets a switch in `featureGuards`, and its routes `feature="..."`.
5. **MCP tool.** Replace its `&mcp.Tool{ ... }` registration with
   `mcp="its_name"` and its flags in the route's `@route(...)`, each tool line
   ending `// feature:mcp`. Its title becomes the summary (` (admin)` is
   added for an admin-only tool) and its description the route's
   description: move the words only the tool needs (tool names, `login_url`)
   to the end, in `mcp_note`, and use `mcp_title`/`mcp_description` only
   where a browser and an agent really get different things. Give `call=`
   only to add to the reply.
6. **Finish.** Delete the `*_api.go` file, then run `scripts/api_docs.sh` (it
   writes `routes_generated.go`) and `go test ./...`. Check the route's guards
   in `routes_generated.go` against what its mount had. Tests that post
   unknown fields, or that rely on the behavior changes above, need updating.

`server/routes/admin.go` is the worked example.

## After 5c06754

**Security fixes S1-S8 (2026-11-13 review).** All fixes, so every app gets all
of them; none adds a route, screen or setting. S1 and S2 chained let a leaked
non-owner admin key download `secret.key`, so take this before anything else.
Then, per app: check the activity log for `login link reissued` entries that
target the owner or another admin, and if `server.static_dir` was ever changed
from Settings, rotate `secret.key` (`docker/rotate-key.sh` or `manage`).

- **S1 (high): reissuing or cancelling a login link follows the owner rule.**
  `server/models/owner.go` gains `mayActOnTx`, `mayActOnIDTx` and `MayActOn`:
  nobody acts on the owner, and only the owner acts on another admin (the
  operator, actor 0, and acting on yourself pass). `DeleteUser`,
  `ResetTwoFactor`, `SetUserRole`, `issueAPIKey` and `SetAPIKeyExpiry` call it
  instead of their own copies. `ErrOwnerRequired`'s text is now general.
  `LoginLinkOptions` gains `ActorID`, checked inside `IssueLoginLink`'s
  transaction; `reissueLogin` sets it (`createUser` does not: anyone may make
  an account). `CancelLoginLink( store , user_id , actor_id )` gains an
  argument -- **app code calling it no longer compiles**; pass the account
  asking, or 0 from a shell. `routes/admin.go` gains `actOnRefusal`, the
  shared 403 wording. The MCP tools `admin_reissue_login` and
  `admin_cancel_login_link` go through the same helpers.
- **S2 (medium): paths are file-only, and static_dir may not serve secrets.**
  `server/config/live.go` gains `fileOnlyKeys` (`server.app_dir`,
  `server.static_dir`, `server.language_file`, `docker.data_dir`,
  `build.output_dir`), `FileOnly`, `ErrFileOnly`; `Locked` is true for them
  everywhere, and `KeyState` gains `file_only`. `routes/settings.go` answers
  `settings_file_only`; `language.yaml` gains `settings.file_only` and
  `errors.settings_file_only`; `static/js/settings.js` shows the note.
  `server/assets/assets.go` gains `CheckStaticDir`, which `main.go` calls
  before `assets.Resolve` (and imports `path/filepath`): the server refuses to
  start when `static_dir` is, holds, or sits inside the config dir, the state
  dir, `secret.key` or the database. `server/static/static.go` never serves a
  path with a segment starting with `.` (`hasDotFile`), except `.well-known/`.
  **An app with its own path-typed key** (`*_dir`, `*_file`, `*_path`) must add
  it to `fileOnlyKeys`; `TestEveryPathKeyIsFileOnly` fails until it does. An
  app that serves its own dotfiles from `static/` must move them.
- **S3 (low): the owner rule for every other admin action.** Through the web,
  disabling or re-enabling, revoking access, ending one session, and revoking,
  deleting or restoring someone else's API key now refuse another admin's
  account unless the owner asks, and refuse the owner's. New:
  `SetUserDisabledAs`, `RevokeAllCredentialsAs`, `RevokeSessionAs`,
  `RevokeAPIKeyAs`; `DeleteAPIKey` and `RestoreAPIKey` check the key's account.
  The old names are the operator's (no rule), so the CLI and control socket are
  unchanged. `deleteKeyError` and `restoreRefusal` map the two errors to 403.
  **App routes that change another account** should do the same: call the
  model inside its transaction with `mayActOnTx`, or `models.MayActOn` first.
- **S4 (low): guess limits can no longer be raced.** `models.AttemptGuard`
  gains `Reserve` and `Settle` (`AttemptVoid`, `AttemptFailed`,
  `AttemptPassed`): an attempt is counted in flight before the guess is
  checked, so parallel guesses get at most the limit evaluated. Every caller in
  `two_factor.go`, `join.go` (PIN) and `passwords.go` (password and code) uses
  them; `Locked` and `Record` stay for app code but have the race.
- **S5 (low): `.run/` is private.** `scripts/lib.sh` gains `private_run_dir`
  (umask 077, then `chmod 700 .run`, `chmod 600 .run/server.log`), called by
  `start_in_background`. `scripts/run.bat` writes no log file and says so.
- **S6 (info): log redaction ignores case.** `server/logs/redact.go` matches
  `/login/` and `/join/` whatever their case, keeping the request's spelling,
  so `/LOGIN/<credential>` (which Fiber routes) is logged as `/LOGIN/…`. The
  Referer goes through the same function.
- **S7 (info): a Bearer header wins over the cookie.** `security.LoadUser`
  reads only the key when `Authorization: Bearer` is present (`hasBearer`); a
  bad key is no one. A signed-in browser calling with a narrow key now acts as
  that key.
- **S8: revoking a key signs out what its login links signed in.** `Session`,
  `SignInRules` and the two-factor challenge gain `MintedByKey`;
  `RedeemLoginToken` copies the link's key into the rules, and
  `VoidLinksMintedByKeyTx` also deletes those sessions and waiting challenges.
  Sessions from before this have no key and stay. Invite-link joins are not
  covered: those are new accounts, not a way into one. The MCP login-link
  description says so; `config/openapi.json`, `config/mcp.json` and
  `config/api.md` are regenerated (also for `file_only`).
- New tests, copied whole: `server/models/attempts_test.go`,
  `server/assets/assets_test.go`, `server/static/static_test.go`,
  `server/config/scripts_test.go`, `server/middleware/request_log_test.go`;
  new cases in `admin_test.go`, `api_keys_test.go`, `sessions_test.go`,
  `settings_test.go`, `mcp_test.go`, `two_factor_test.go`, `live_test.go`,
  `schema_test.go`, `logs_test.go`. `TestContainerLocksScriptKeys` now uses
  `docker.memory`, since `docker.data_dir` is file-only.

**Test:** `go test ./...` passes. As a second, non-owner admin: reissuing the
owner's link answers 403; Settings shows `static_dir` as "A path, so it can
only be changed in config/config.yaml"; disabling another admin answers 403.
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
- `server/static/frontend_rules_test.go`: new, copied whole.
- `references/frontend.md` (skill only): new "Hard rules" section; Desktop
  layout and CSS structure rewritten in Bootstrap's terms.

**Test:** the new test passes. At 375px every screen is one column with no
sideways scroll; tables stack as cards. At 1440px Files shows Upload above a
full-width table; Appearance shows the theme list beside the editor, and from
1400px the preview to the right of the colors, staying in view while they
scroll. About lines its facts up in two columns from 576px.

**The API reference is written from the code: `config/openapi.json`, `config/mcp.json` and a new `config/api.md`.**

Nothing in `config/` is edited by hand any more. Each handler declares its docs
once with `apidoc.Doc` in a `server/routes/<area>_api.go` beside it, with Go
types for its body and reply; `scripts/api_docs.sh` writes the three files. The
template's `openapi.json` is the old one regenerated: same content, keys sorted,
`required` lists sorted, nullable numbers as `"type": [T, "null"]`, and
`x-feature` kept on paths. A few things the old file had wrong are fixed: `Me`
gains `files_enabled`, `invite_links_enabled` and `webhooks_enabled`; `Session`
gains `label` and `ip_name`; `SettingsResult`'s lists may be null.

- `server/apidoc/` (apidoc.go, schema.go, encode.go, markdown.go, check.go): new, copied whole.
- `server/routes/*_api.go` (23 files, one per area, `schemas_api.go` for the
  shared shapes): new, copied whole. An app's own routes need a Doc too.
- `server/routes/api_docs_test.go`: new. Holds `newParityFixture` (moved from
  `mcp_parity_test.go`), `TestEveryRouteIsDocumented`, `TestAPIDocsAreCurrent`
  with the `-update` flag, and `checkReplies`.
- `server/routes/mcp_parity_test.go`: `specOperations` builds the spec from the
  code; the `-update` flag, `TestMCPManifestIsCurrent` and `newParityFixture`
  move out; `mcpManifest` encodes with `apidoc.Encode`.
- `server/routes/openapi_test.go`: the route-table test goes (replaced above).
- `fixture_test.go`, `monitoring_test.go`, `mcp_test.go`, `settings_test.go`:
  `app.Use( checkReplies( t ) )` before the routes, so every 2xx JSON reply is
  checked against its docs.
- `scripts/api_docs.sh`: new. `scripts/mcp_json.sh`: removed.
- `config/api.md`: new, generated. `config/openapi.json`, `config/mcp.json`: regenerated.
- Comments naming `mcp_json.sh` or a hand-written spec: `main.go`,
  `server/routes/openapi.go`, `mcp_manifest.go`, `mcp_tools.go`, `server/mcp/registry.go`.

An app with routes of its own: `TestEveryRouteIsDocumented` names each one
without docs. Write their Docs from the app's old `openapi.json` entries (same
summary, fields and limits), run `scripts/api_docs.sh`, and compare the new
spec with the old.

**Test:** `scripts/api_docs.sh`, then `go test ./...` passes, and a second
`scripts/api_docs.sh` changes nothing.

**Upgrade `keys-manage-accounts`: API keys and MCP agents can make accounts, login links and invite links, and sign devices out; revoking a key voids the links it made.**
Marks: `VoidLinksMintedByKeyTx`, `minted_by_key`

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

- `server/models/login_token.go`: `LoginToken.MintedByKey` and
  `LoginLinkOptions.MintedByKey` (`json:"minted_by_key,omitempty"`), stored by
  `IssueLoginLink`; new `VoidLinksMintedByKeyTx( tx , key_id )` before
  `deleteLoginTokensForUser`, its invite-link half in a `feature:invite_links`
  block.
- `server/models/invite_link.go`: `InviteLink.MintedByKey`; `IssueInviteLink`
  gains a last `minted_by_key string` argument (`IssueInviteLinkAs` passes
  `""`); `SetInviteLinkLimits`, `SwitchOnInviteLink` and `RestoreInviteLink`
  gain a last `minted_by_key` and set it when non-empty; new
  `revokeInviteLinksMintedByKeyTx`. Update the app's own callers and tests.
- `server/models/api_key.go`: `RevokeAPIKey` and `DeleteAPIKey` run in
  `store.Write` and call `VoidLinksMintedByKeyTx` in the same transaction.
- `server/security/security.go`: new `Actor.KeyID()`; `RequireSession`'s
  comment rewritten.
- `server/routes/routes.go`: `handlers.Guard.RequireSession` removed from
  `/account/login-link`, the four `/account/sessions` routes, `/users`,
  `reissue-login`, `rename`, `role`, `delete`, `reset-two-factor`, the two
  admin `sessions` routes and the six invite-link routes; their comments
  rewritten.
- `server/routes/admin.go`, `account.go`, `sessions.go`, `invite_links.go`:
  each of those handlers keeps only reading the request and calls a new
  lower-case helper returning `( fiber.Map , *refusal )` (`createUser`,
  `reissueLogin`, `cancelLoginLink`, `renameUser`, `setUserRole`,
  `resetTwoFactor`, `deleteUser`, `createMyLoginLink`, `cancelMyLoginLink`,
  `mySessionRows`, `userSessionRows`, `labelMySession`, `revokeMySession`,
  `revokeMyOtherSessions`, `revokeUserSession`, `createInviteLink`,
  `renameInviteLink`, `setInviteLinkLimits`, `switchOnInviteLink`,
  `deleteInviteLink`, `restoreInviteLink`). `loginLinkOptions` returns a
  `*refusal` and sets `MintedByKey` from `actor.KeyID()`. `createMyLoginLink`
  refuses a key whose `actor.Role != actor.User.Role`. `sessionsTarget` takes
  the user id and returns `( by_owner , refused )`; a new `currentSessionID( c )`
  is `""` through a key, so no row is current and revoke-others ends them all.
- `server/routes/mcp_tools_accounts.go`: new, copied whole; `mcp_tools.go`
  calls `handlers.registerAccountTools( server )` before
  `registerFileTools`, and its header and `admin_revoke_access`'s description
  change.
- `server/routes/*_api.go`: those routes lose `Access: apidoc.SessionOnly`;
  `CancelMyLoginLink` and `CancelLoginLink` lose their `MCPHTTP`.
- `server/mcp/registry.go`, `api_keys.go`: comments.
- Tests: `fixture_test.go` gains `withKey` and `loginWith`;
  `TestAnAdminKeyCannotChangeAnAccount`, `TestAKeyCannotReopenOrGrowAnInviteLink`,
  `TestAnAPIKeyCannotManageDevices` and `TestAKeyCannotNameADevice` are
  replaced by tests that the key can, plus `TestOnlyAFullRoleKeyMakesItsOwnLoginLink`,
  `TestRevokingAKeyVoidsTheLinksItMade`,
  `TestDeletingAKeySwitchesOffTheInviteLinksItMade` and `TestMCPAccountTools`.
  An app with its own tests that expect 403 from these routes for a key flips
  them.
- `config/`: run `scripts/api_docs.sh`.
- `SKILL.md`, `references/architecture.md` (skill only): "Why a key cannot
  create credentials" becomes "Keys and the ways in they hand out".

**Test:** `go test ./...` passes. With an admin key, `POST /api/admin/users`
answers 201 and its `login_path` signs in; revoking the key, a second such link
no longer does. The admin's user-scoped key gets 403 from
`POST /api/account/login-link`. Over `/mcp`, `admin_create_user` answers with a
`login_url`.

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
Marks: `setMode(`, `modeFields`, `id: "default"`, `ThemeColors`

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
- `server/models/themes.go`: `Theme` gains `Light`, `Dark *ThemeColors` (`json:"light,omitempty"`, `"dark"`); new `ThemeColors` (accent, second, background, surface, overrides) and `cleanThemeColors`, which `CleanThemes` uses for the theme's own colors and for the kept set. The set for the mode in use is dropped. `server/routes/themes_test.go`: two refused shapes and a kept-`dark` case in `TestThemesRefuseBadShapes`.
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

**Test:** `node scripts/check_themes.js` says `ok: 10 themes`; `go test ./server/routes -run Theme`
passes. On Appearance the list starts with Default and has no Light, Dark or
WSU dark. Edit WSU and press Dark: gold on black with dark green cards; Light:
green on off-white again. Do the same on Ocean (dark teal page) and Midnight
(press Light: purple on pale lavender). Undo after each puts the other back.
Without `appearance`: a fresh browser opens light; the navbar button goes dark
and back, and the choice survives a reload.

## After ceb3221

**Upgrade `mcp-parity`: every route a key may call has an MCP tool, `config/mcp.json` lists them, and the MCP card links it.**
Marks: `x-mcp-http`, `mcp_url`, `mcp-spec-link`, `files_start_upload`, `TestEveryKeyRouteIsAnMCPTool`

The rule is now "whatever a key can do over HTTP, an agent can do through
`/mcp`": 17 new tools (`rename_account`, `set_shortcuts`, `set_themes`,
`set_theme`, `admin_get_theme_defaults`, `admin_set_theme_defaults`, and for
files `files_list`, `files_get`, `files_start_upload`, `files_finish_upload`,
`files_download_url`, `files_rename`, `files_delete`, `files_restore`,
`my_storage`, `admin_list_files`, `admin_storage`). File bytes still go over
`/api/files` with the same key; the tools answer the addresses. Route guards
are unchanged: nothing a key could not do before.

- `server/mcp/registry.go`: `Tool.Route`, `Server.Tools()`, `Tool.Listing()`
  (tools/list uses it); the doc comment states the rule.
- `server/routes/admin.go`: `refusal.extra`, `refuse()`, `internalFailure()`;
  `send` adds `extra` to the body. `routes.go`: `restoreRefusal`, which
  `restoreRefused` now calls; `Handlers.MCPManifest`, `Handlers.MCP`;
  `GET /api/mcp.json` (`RequireMCP`). New `server/routes/mcp_manifest.go`.
- Handlers split into a helper both doors call, same answers as before:
  `renameAccount` (account.go), `setMyShortcuts` (shortcuts.go),
  `setMyThemes`, `setMyTheme`, `themeDefaults`, `setThemeDefaults`
  (themes.go), and in files.go `myStorage`, `allStorage`, `myFileRows`,
  `allFileRows`, `createFile`, `getMyFile`, `finishFile`, `renameFileAs`,
  `deleteFileAs` (replaces `removeFile`), `restoreFileAs`. An app that changed
  one of these handlers keeps its change inside the helper.
- `server/routes/mcp_tools.go`: `Route` on every tool, the new tools,
  `answer()`, `registerFileTools`. An app's own tools need a `Route` too, or
  the parity test fails: add it, or an `x-mcp-http` reason on the operation.
- `account.go`: `mcp_url` in `/api/me` and `mcpURL()`.
- `main.go`: embeds `config/mcp.json` (new, generated) into
  `handlers.MCPManifest`. New `scripts/mcp_json.sh`. Run it in the app after
  merging (its own tools then appear in the file) and commit the result.
- `config/openapi.json`: `/api/mcp.json`; `x-mcp-http` on logout,
  `logs/events`, `openapi.json`, `mcp.json`, `/mcp`, `/metrics`, the file
  chunk route and both login-link cancels; `Me.mcp_url`. Fixed: invite link
  `rename`, `limits` and `switch-on` listed `apiKey` but need a session.
- `static/index.html`: `mcp-spec-line` on the MCP card, `about-mcp-*` on
  About. `static/js/mcp.js` and `about.js` fill them. `language.yaml`:
  `mcp.spec_text`, `mcp.spec_link`, `about.mcp_reference`, `about.mcp_link`.
- Tests: new `server/routes/mcp_parity_test.go` (every key route has a tool or
  a reason; the spec's `security` matches the guards; `config/mcp.json` is
  current; `/api/mcp.json` signed in only; `mcp_url`), and
  `TestMCPFilesTravelOverHTTP` in `mcp_test.go`.

**Test:** `go test ./server/routes` passes (an app route with no tool fails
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
- `server/models/themes.go`: button choices checked (`button`), and `btn<V>`, `btn<V>Fg`,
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
- Tests: `server/routes/themes_test.go` (bad button choices refused; a button style and `btnDanger`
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
`app.repo` is set and this server's own `/api/openapi.json` otherwise. `scripts/scaffold.py` takes `--repo`, and without it uses a `github.com/...` module path.
webserver-upgrade keeps an app's own `app.repo` through its renders, like the port.

- `config/defaults.yaml`: the `repo` and `description` keys after `app.name`,
  then the `show_about` block in `# >>> feature:about`. Regenerate
  `config/config.example.yaml`.
- `server/config/config.go`: `AppSection` gains `Repo`, `Description` and `ShowAbout` (`// feature:about`); validation (`validRepo`), `cleanRepo`, `Config.Repo`/`Description`/`ShowAbout` and `( *Config ) RepoFile`. `server/config/live.go`: `liveConfig` copies the three.
- `server/routes/account.go`: `/api/me` gains `repo`, `description`, `show_about` (`// feature:about`) and `openapi_url` (`// feature:openapi`, from the new `openAPIURL`), after `announcement`.
- `config/openapi.json`: the `Me` schema gains `repo`, `description`,
  `show_about` and `openapi_url` (strings, `show_about` boolean).
- `static/index.html`: the `feature:openapi` `#key-spec-line` paragraph after
  `api_keys.description`.
- `static/js/keys.js`: the `feature:openapi` block in `init` that fills
  `#key-spec-link` from `me.openapi_url`.
- `config/language.yaml`: `api_keys.spec_text` and `api_keys.spec_link`, in
  `# >>> feature:openapi`.
- Tests: `server/config/live_test.go` (`TestRepoIsLiveAndCleaned`), `server/config/yamledit_test.go` (a valid `app.repo` sample), `server/routes/about_test.go` (new).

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

- `server/routes/account.go`: `/api/me` gains `"mcp_enabled": handlers.cfg().MCPEnabled, // feature:mcp`, after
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

Server: add `server/models/themes.go`, `server/routes/themes.go` (+ `themes_test.go`) whole; add `User.Themes` / `User.ThemeID` in `server/models/user.go`; in `server/routes/account.go` (`meRow`) answer
`themes`, `themes_custom` and `theme_id`; in `server/routes/routes.go` add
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

**`go build` in `scripts/build.sh`, `lib.sh`, `run.bat` and `login.bat`:** these
now pass `-buildvcs=false`, so Go no longer records the checkout's state in the
binary. `./app version` still reports the commit, which comes from `-ldflags`.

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
Marks: `LiveLoginLinks`, `multi_use_login_token_ttl_seconds`, `cancel-login-link`, `login_links.cancel_button`
Files: `static/js/login_links.js`, `server/models/login_token_test.go`, `server/routes/login_links_test.go`

A login link can now work once (still the default), up to N times (1-1000) or any
number of times, until a chosen expiry or never, always for the same account. The
create-user form gains Works and Expires selects, **New link** and **Sign in on
another device** open a dialog with the same two, and a user's row and the Account
screen show the live link with **Cancel link**. Take `server/models/login_token.go`
whole; its rows gain `max_uses`, `unlimited` and `uses`, and old rows still read as
once, so there is no migration. The callers move from `IssueLoginToken` to
`IssueLoginLink`: `server/routes/admin.go` and `account.go` (`login_link` on user
rows and `/api/me`, `max_uses` and `expires_in_minutes` in, `max_uses`, `unlimited`
and `expires_at` out), `server/control/control.go` and `client.go`,
`server/manage/manage.go` (`-uses`, `-expires`) and `server/bootstrap/bootstrap.go`.
Two new routes, `POST /api/admin/users/:user_id/cancel-login-link` and
`POST /api/account/login-link/cancel`, in `server/routes/routes.go` and
`config/openapi.json` (plus the `LoginLink` schema and the new request and response
fields). New config key `auth.multi_use_login_token_ttl_seconds` (default 604800)
in `config/defaults.yaml`, `config.example.yaml`, `server/config/config.go` and
`live.go`. The printed banner now says `LOGIN LINK` rather than `ONE-TIME LOGIN
LINK`, so take the grep changes in `scripts/login.sh` and `docker/run.sh` with it;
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
link is refused. `manage reissue-login -user-id 2 -uses unlimited -expires 7d`
prints a banner saying so, and `scripts/login.sh 2 --uses 5` passes the flag on.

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
Marks: `shortcuts-modal`, `Shortcuts.register`
Files: `static/js/shortcuts.js`, `server/models/shortcuts.go`, `server/routes/shortcuts.go`, `server/routes/shortcuts_test.go`

Take `static/js/shortcuts.js`, its `<script>` tag after `undo.js`, the `#shortcuts`
sidebar link, the `shortcuts` screen section and the modal in `static/index.html`, the
`Shortcuts.init()` call in `App.init` and `Shortcuts.signedIn( me )` in
`renderSignedIn`, `Api.setShortcuts`, the `pressed` helper in `Dom.editable`, the
`typeof Shortcuts` line in `Undo.onKey`, the `.shortcut-*` rules, `nav.shortcuts`,
`undo.shortcuts` and the `shortcuts` section of `language.yaml`, the `Shortcuts`
field on `User` in `server/models/user.go`, `shortcuts` in `meRow`, the
`/account/shortcuts` route in `routes.go`, and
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
Marks: `BucketIPNames`, `ip-names-table`
Files: `server/models/ip_name.go`, `server/routes/ip_names_test.go`, `server/models/ip_name_test.go`

Names an address or a range on the Logs screen, so the log says who is who. Clicking
an address names it, and a list under the search manages them. The most specific name
wins, and `ip:` and free text search them. Names are applied as the log is read, so
the files do not change and old entries get names too. Downloads gain `ip_name` beside
`ip`. Only the owner sees names, on Logs and on Sessions. No migration: the bucket is
created at start. Take the model, the three routes under `/api/owner/logs/ip-names`
and their `config/openapi.json` entries, the `.log-ip` rules, the panel in
`static/index.html`, the changes to `static/js/logs.js`, `sessions.js` and `api.js`,
and the `logs.ip_*`, `logs.table_ip_*`, `undo.ip_name`, `errors.bad_ip_*` keys in
`language.yaml`. `Logger.Download` now takes a `logs.Query`, and `scanRaw` is gone, so an app's own caller needs the extra argument.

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
Marks: `undo.rename_key`, `rename_key:`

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
Marks: `SwitchOnInviteLink`, `undo.rename_invite`, `rename_invite:`
Files: `server/routes/invite_links_test.go`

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
Marks: `RotateWebhookSecret`, `undo.rename_webhook`, `rename_webhook:`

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

**Activity log (`server/logs/entry.go`, `server/logs/writer.go`):** `Logger.Log` now
copies an entry's strings before queueing it. Lines are written after the request
ends, and Fiber reuses the buffer those strings view, so a line could hold the
next request's bytes: a wrong id, or part of its headers. Take both files. An app
with its own `Entry` fields that hold request strings should copy them in `owned`.

**Test:** `go test ./server/logs`. An app's old log lines cannot be repaired, so an
odd id or user agent in them may be this.

**Upgrade `rename-files`: Renaming files.**
Needs: `files`, `edit-helpers`.
Marks: `undo.rename_file`, `rename_file:`

Two new routes (`/api/files/:id/rename`, and the same under
`/api/admin/files`), so take the file model and route changes and the
`config/openapi.json` entries. On screen, `static/js/files.js` and `static/js/api.js`
change. Add `undo.rename_file` to `language.yaml`.

**Test:** rename a file by clicking its name, then Ctrl+Z puts it back. Rename it to
`a/b.txt`: the row shows `b.txt`. Download it: it has the new name and the same
contents. As an admin, Show everyone's files and rename someone else's.

**Upgrade `edit-users`: Admins editing a user's name and role.**
Needs: `edit-helpers`.
Marks: `role_changed_toast`
Files: `server/routes/admin_test.go`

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
Marks: `undo.rename_session`, `rename_session:`

One new route (`/api/account/sessions/:id/label`), so take
the session model and route changes and the `config/openapi.json` entry. The record
gains an optional `label`, and sessions from before it simply have none. On screen,
`static/js/sessions.js` and `static/js/api.js` change. Add `undo.rename_session` to
`language.yaml`.

**Test:** on the Account screen, click a device's name, type "Work laptop", and the
browser and system stay underneath. Ctrl+Z puts it back. Clear the name and the
worked-out one returns. An admin's Sessions view shows the name but cannot edit it.

**Upgrade `sort-columns`: Sorting table columns.**
Marks: `Pager.sortable`, `th-sort`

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
Marks: `Pager.search`, `matchRows`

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

## Since 88bf66f (the oldest commit a managed app is on)

**Switches added:** `auth.passwords`, `auth.two_factor`, `auth.invite_links`,
`backups.enabled`, `metrics.enabled`, `webhooks.enabled`, `files.enabled`.
An app that already had invite links from before the switch must list
`invite_links` in its stamp, or the update turns them off.

**New capabilities (each with its own server, route and static files):**
background jobs (`server/jobs`), the activity log and Logs screen
(`server/logs`, `server/routes/logs.go`), a live Settings screen
(`server/config/live.go`, `schema.go`, `yamledit.go`), maintenance mode, passwords,
two-factor sign-in, webhooks, file uploads, metrics, backups and key rotation
(`server/backup`, `server/rotate`, `docker/restore.sh`, `docker/rotate-key.sh`),
OpenAPI (`config/openapi.json`), sessions, soft delete, pagination, undo.

**Whole features.** Each is its own choice. Everything else in this entry is
foundation that later fixes are built on, so it always lands.

**Upgrade `passwords`: Password login.**
Marks: `passwords:`
Files: `server/models/password.go`, `server/routes/passwords.go`, `server/routes/passwords_test.go`, `static/js/password.js`

**Upgrade `two_factor`: Two-factor sign-in.**
Marks: `two_factor:`
Files: `server/models/two_factor.go`, `server/routes/two_factor.go`, `static/js/two_factor.js`

**Upgrade `webhooks`: Webhooks.**
Marks: `webhooks:`
Files: `server/models/webhook.go`, `server/models/webhook_test.go`, `server/routes/webhooks.go`, `server/routes/webhooks_test.go`, `server/webhooks/webhook_cases.json`, `server/webhooks/webhooks.go`, `server/webhooks/webhooks_test.go`, `static/js/webhooks.js`

**Upgrade `files`: File uploads.**
Marks: `files_enabled`
Files: `server/jobs/files.go`, `server/models/file.go`, `server/models/file_test.go`, `server/routes/files.go`, `server/routes/files_test.go`, `static/js/files.js`

**Upgrade `metrics`: Metrics.**
Needs: `api_keys`.
Marks: `metrics:`
Files: `server/metrics/metrics.go`, `server/middleware/metrics.go`, `server/routes/metrics.go`

**Upgrade `backups`: Backups and key rotation.**
Marks: `backups:`
Files: `docker/restore.sh`, `docker/rotate-key.sh`, `server/backup/backup.go`, `server/backup/backup_test.go`, `server/rotate/rotate.go`, `server/rotate/rotate_test.go`

**Secrets:** `server/config/secret.go` moves the key out of `config.yaml` into
`config/secret.key`. `scripts/run.sh` does this through `config migrate` on the
next start. An app with `secret_key` still in `config.yaml` will change on disk
at that point: back up `config.yaml` first.

**Migrations:** `server/db/migrate.go` is new, and its list is empty. A database
with no version number is treated as version 0, so this adds no steps, but every
later template step is appended after the app's own.

**`.gitignore`:** tracked in the template from 6ce90b0. Apps have their own, so
it arrives as `both-added`. Compare by hand: it protects `config/secret.key`.

**Test:** sign in, an invite link, an API key, the MCP endpoint, the Logs screen,
the Settings screen, and the app's own features.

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
