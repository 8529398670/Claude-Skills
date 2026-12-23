# 13. Conformance

## Purpose

How to tell that an implementation, a template or a port, meets this spec.
Three layers, from cheapest to most thorough: shared test vectors, black-box
checks against a running server, and the templates' own test suites, which a
port re-creates.

## Rules

- **CONF-1** A port MUST pass every shared test vector below, reading the file
  as it is (no hand-copied cases).
- **CONF-2** Every reply a port gives on a route in `config/api.json` MUST
  validate against that route's reply schema, and every refusal against `Error`.
  The Go and Python templates check this in their route tests; a port SHOULD do the same.
- **CONF-3** A running port MUST pass `scripts/contract_check.sh <base_url>`
  (from any template) with an admin key of a service account on stdin. It is
  read-only and reports PASS / WARN / FAIL per part of the portal contract.
- **CONF-4** The shared vector files MUST stay byte-identical between the
  templates. Each template's tests read its own copy.
- **CONF-5** `tests/test_spec_coverage.py` in this folder MUST pass: every
  route, MCP tool, config key and language.yaml group in any template is
  named in the spec section that owns it.
- **CONF-6** A behavior change to any template updates the spec section that
  owns it in the same change. A rule no template follows any more is marked
  *withdrawn*, not deleted.

## Shared test vectors

| File | Go copy | Python copy | Rust copy | Proves |
|---|---|---|---|---|
| `webhook_cases.json` | `server/webhooks/webhook_cases.json` | `app/tests/webhook_cases.json` | `src/models/testdata/webhook_cases.json` | `signatures`: exact `t=<ts>,v1=<hex>` header for a secret, timestamp and body; `blocked` / `allowed` / `urls`: which webhook target addresses are refused (see `08-background.md`) |
| `yaml_edit_cases.json` | `server/config/testdata/yaml_edit_cases.json` | `app/tests/yaml_edit_cases.json` | `src/config/testdata/yaml_edit_cases.json` | Comment-preserving in-place edits of config.yaml: each case is `{name, input, edits:[{path, value}], deletes?, output}`, or `error` instead of `output` for an edit that must be refused (see `09-config.md`) |
| `transfer_cases.json` | `server/models/testdata/transfer_cases.json` | `app/tests/transfer_cases.json` | `src/models/testdata/transfer_cases.json` | Bundles each template must read the same way, written as entry lists the test packs into a tar.gz (`{{app}}` is replaced by the app's slug): a well-formed bundle with a `files` part, one file with its bytes and one without (both import it to the same counts and names); and the malformed ones (a `../` path, a link entry, `manifest.json` not first, a file no record names, a size that does not match, an unknown part, a newer `format`, another `app`), each with the code it must be refused with. A Go export read by the Python import, and back, is how the two prove one format |
| `crypto_cases.json` | `server/encryption/testdata/crypto_cases.json` | `app/tests/crypto_cases.json` | `src/testdata/crypto_cases.json` | The primitives of `07-crypto.md`: subkeys, key fingerprints, sealed values (with and without a bound) that must open to a known text, ones that must be refused, two-factor codes for a time, and recovery code hashes |

`crypto_cases.json` is read by the tests named below, and by
`encryption/shared_cases.rs` in Rust.

Contract files that are themselves conformance data: `config/api.json`
(shapes), `config/mcp.json` (tool list per role), `config/defaults.yaml`
(keys, defaults, apply modes), `config/language.yaml` (string keys).

## What each test suite proves

The Go suite (`*_test.go`, `go test ./...`) and the Python suite
(`app/tests/test_*.py`) mirror each other file for file. A port re-creates them
from this table; the last column is where the behavior is specified.

The Rust suite (`cargo test`) is grouped by module instead: a module's tests are
in its own file or in `tests.rs` beside it, named after the rule they hold, so
the tests for a row are found under the module `12-structure.md` gives for it.
It covers the models, crypto, storage, config, jobs, logs, backups, rotation and
instances, and that the reference files match the routes. It has no per-route
suite like Go's `server/routes/*_test.go`: that is a gap.

| Area | Go | Python | Spec |
|---|---|---|---|
| Login links, reuse, expiry, races | `routes/login_links_test.go`, `models/login_token_test.go` | `test_login_tokens.py` | 03 |
| Who handed out a way in, what survives losing the right | `routes/ways_in_test.go` | `test_ways_in.py` | 03, 04 |
| Sessions and devices; a renewal waits for a reply that is not cacheable (AUTH-9, HTTP-32) | `routes/sessions_test.go` | `test_sessions.py` | 03 |
| Passwords | `routes/passwords_test.go` | `test_passwords.py` | 03 |
| The shared crypto vectors (CRYPTO-19, AUTH-47) | `encryption/cases_test.go`, `models/recovery_code_test.go` | `test_crypto_cases.py` | 07, 03 |
| Two-factor | `routes/two_factor_test.go` | `test_two_factor.py` (its fixture lives in `test_passwords.py`) | 03 |
| Invite links, PINs, name matching | `routes/invite_links_test.go`, `models/invite_link_test.go` | `test_invite_links.py` | 03 |
| Guess limiter | `models/attempts_test.go` | `test_attempts.py` | 03 |
| Copying an account's data, view links, mirrors (AUTH-55..76) | `routes/user_data_test.go`, `user_data_files_test.go`, `view_links_test.go`, `mirrors_test.go`, `mirror_files_test.go` | `test_user_data.py`, `test_user_data_files.py`, `test_view_links.py`, `test_mirrors.py`, `test_mirror_files.py` | 03 |
| Moving an account between instances (AUTH-79..88, FILE-33) | `routes/transfer_test.go`, `transfer_files_test.go`; the bundle vectors in `transfer_cases.json` | `test_transfer.py`, `test_transfer_files.py`, same vectors | 03, 06 |
| Admin user routes, owner ladder | `routes/admin_test.go`, `routes/actor_audit_test.go` | `test_admin_users.py`, `test_actor_audit.py` | 03 |
| API keys, lineage, minting, rotation | `routes/api_keys_test.go`, `key_lineage_test.go`, `key_rotation_test.go`, `agent_keys_test.go` | `test_api_keys.py`, `test_key_lineage.py`, `test_key_minting.py`, `test_key_rotation.py`, `test_agent_keys.py` | 04 |
| MCP, and every key route has a tool | `routes/mcp_test.go`, `mcp_parity_test.go`, `bulk_mcp_test.go`, `mcp_validation_test.go` | `test_mcp_parity.py` | 04 |
| Portal contract | `routes/contract_test.go`, `portal_conformance_test.go`, `portal_test.go`, `control_portal_test.go` | `test_portal_contract.py`, `test_portal_conformance.py`, `test_portal_account.py`, `test_control_portal.py` | 04, 11 |
| Typed request checks, same 400 words in both | `routes/typed_routes_test.go`, `apidoc/routegen/routegen_test.go` | `test_typed_routes.py`, `test_route_list.py` | 05 |
| Error codes, error pages | `routes/error_codes_test.go`, `middleware/error_pages_test.go` | `test_error_codes.py`, `test_error_pages.py` | 05 |
| Paging, bulk routes, no-store | `routes/pagination_test.go`, `bulk_test.go`, `no_store_test.go`, `middleware/no_store_test.go` | `test_pagination.py`, `test_bulk.py`, `test_no_store.py` | 05 |
| Rate limits | `middleware/ratelimit_test.go` | `test_rate_limit.py` | 05 |
| Body limit, HSTS | `middleware/body_limit_test.go` | the body-limit case in `test_monitoring.py`; no HSTS test (a gap) | 05 |
| API docs match the code | `routes/openapi_test.go`, `api_docs_test.go`, `api_docs_md_test.go` | `test_openapi.py`, `test_api_docs.py`, `test_api_docs_md.py` | 05 |
| Feature switches off and back on | `routes/switches_test.go` | `test_switches.py` | 01 |
| Files | `routes/files_test.go`, `models/file_test.go` | `test_files.py`, `test_files_routes.py` | 06 |
| Sealing, migrations, soft delete, re-seal | `db/sealing_test.go`, `db/migrate_test.go`, `models/soft_delete_test.go`, `models/reseal_test.go` | `test_sealing.py`, `test_migrations.py`, `test_soft_delete.py` | 02 |
| Subkeys, key rotation | `encryption/subkey_test.go`, `rotate/rotate_test.go` | `test_rotate.py`, `test_config_secret.py` | 07 |
| Jobs | `jobs/jobs_test.go` | `test_jobs.py`, `test_jobs_routes.py` | 08 |
| Webhooks | `webhooks/webhooks_test.go`, `routes/webhooks_test.go`, `models/webhook_test.go` | `test_webhooks.py` | 08 |
| Activity log, IP names | `logs/logs_test.go`, `middleware/request_log_test.go`, `routes/ip_names_test.go`, `models/ip_name_test.go` | `test_logs.py`, `test_ip_names.py`, `test_ip_names_routes.py` | 08 |
| SSE, change stream | `stream/stream_test.go`, `changes/changes_test.go` | `test_sse.py`, `test_changes.py` | 08 |
| Maintenance, monitoring | `middleware/maintenance_test.go`, `routes/maintenance_test.go`, `routes/monitoring_test.go` | `test_maintenance.py`, `test_monitoring.py` | 08 |
| Backups, stopping cleanly | `backup/backup_test.go` | `test_backup.py`, `test_graceful.py` | 08 |
| Config: schema, live reload, edits, public URL, scripts | `config/*_test.go` | `test_config_schema.py`, `test_config_live.py`, `test_yaml_edit.py`, `test_public_url.py`, `test_scripts.py` | 09, 11 |
| Settings screen | `routes/settings_test.go` | `test_settings_routes.py` | 09 |
| Frontend hard rules, static serving, themes | `static/frontend_rules_test.go`, `static/static_test.go`, `static/theme_test.go`, `assets/assets_test.go`, `routes/themes_test.go` | `test_frontend_rules.py`, `test_static_files.py`, `test_themes.py`, `test_theme_routes.py` | 10 |
| Shortcuts, About, brand | `routes/shortcuts_test.go`, `about_test.go`, `brand/brand_test.go` | `test_shortcuts.py`, `test_about.py`, `test_brand.py` | 10 |
| Control socket | `control/control_test.go` | (none: no socket) | 11 |
| Instances: isolation walk over every route and tool, crypto binding, unknown-scope answers | `routes/instances_isolation_test.go`, `instances/instances_test.go` | `test_instances_isolation.py`, `test_instances.py` | 14 |
| Instances: ladder, owner console, seat, limits, overrides | `routes/owner_instances_test.go`, `routes/instance_ladder_test.go`, `routes/instance_admin_test.go` | `test_owner_instances.py`, `test_instance_ladder.py`, `test_instance_admin.py` | 14 |
| Instances: moving one account to another instance (INST-42..46) | `routes/account_move_test.go` | `test_account_move.py` | 14, 03 |
| Instances: export and restoring one instance | `backup/restore_instance_test.go`, `routes/instances_isolation_test.go` (503 while offline) | `test_restore_instance.py` | 14 |
| Instances: moving a pre-instance database, legacy credentials | `instances/instances_test.go` (the `Moving...`, `Old...`, `Legacy...` tests), `routes/legacy_use_test.go` | `test_instances.py` (the same cases) | 14 |

## Porting checklist

1. Read `SPEC.md`, then `01` and `03`.
2. Load the four contract files; generate route stubs from `api.json`.
3. Implement `07` (crypto) and `02` (storage) first, and pass the vectors.
4. Implement `03` and `04`, re-creating the tests in the table above.
5. Serve the shared `static/` and `config/language.yaml` unchanged; implement `05`, `10`.
6. Implement `06`, `08`, `09`, `11` features in any order.
7. Run `contract_check.sh` against the running port.

## Why

The vectors exist because two implementations otherwise drift on exactly the
details nobody re-reads: an HMAC input, a YAML comment. See
`go-webserver/references/architecture.md` "Webhooks" and "Live configuration".
