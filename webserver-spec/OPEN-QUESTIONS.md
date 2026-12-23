# Open questions

What a from-scratch port could not settle from the spec alone (a Rust port
planned from this folder and the contract files only, 2026-12-04), and the
places where the two templates disagree with each other or with their docs.
Close an item by writing the answer into the owning section and deleting it here.

## Gaps a port hit

Exact text and edge cases. The behavior is specified; these details live only
in code today.

1. **Refusal messages.** The `error` text for `not_authenticated`, `not_admin`,
   `view_only`, `session_only`, `not_found`, 405, 429, and every typed-request
   400 (malformed JSON, wrong type, missing field, out of range). The two
   templates already share these words (typed_routes tests); list them once in
   `05-http.md`.
2. **Check order inside a request.** Same-origin check vs rate limit vs body
   decode; CSRF vs body parse (the token is in the body); MCP: auth, session
   refusal, Origin, protocol version, parse. `05-http.md` gives the middleware
   order but not these.
3. **Cookie details.** Attribute order and casing, whether `Expires` is sent,
   `Max-Age` on a sliding refresh, whether an undecryptable cookie is cleared.
4. **Login link storage.** Bcrypt input (secret half only?), what `max_uses`
   holds for an unlimited link, whether `uses` counts for unlimited links, which
   "never" encoding to write, credential trimming (ends only?), shape checks
   before bcrypt, and whether an unknown id runs a dummy bcrypt.
5. **Two-factor details.** Does a new challenge delete older ones; TOTP vs
   recovery code detection and normalization; whether `confirm` sets
   `totp_last_step`; lock check before or after challenge validation; replies
   of `start` / `confirm`.
6. **Sign-in replacing an old session.** On the 2FA path, is the old session
   ended when the challenge is issued or when the code succeeds?
7. **Bootstrap.** First admin's display name, the link's options, whether a
   service-account admin suppresses bootstrap or can become owner, the exact
   printed block and whether it goes to stdout or stderr.
8. **`/api/me` values** for absent things (no password, theme, shortcuts), the
   `version` format, `login_link` contents, what a key sees.
9. **MCP transport.** Required `Content-Type`/`Accept`, Origin comparison rules,
   the 400 body for a bad `MCP-Protocol-Version`, JSON-RPC error messages,
   whether tools of a switched-off feature drop out of `tools/list`.
10. **Rate limiter algorithm.** "Sliding window" is named, not defined.
11. **`language.yaml` loading.** The file repeats keys under `# feature:x` /
    `# feature:!x` line comments, so a strict YAML parser fails. Specify how
    the loader picks a side for a switched-off (not cut) feature.
12. **Test vectors.** No shared seal/open vector; the subkey vector lives only
    in Go's tests. A `crypto_cases.json` beside the other shared vectors would
    close this.
13. **Control and live updates.** INST-8 leaves `/api/changes` and `/metrics`
    out of what control reaches, so the owner's Jobs screen in control never
    hears of a change by itself, and a control key cannot read metrics. Rust
    follows the rule as written. Decide whether to list them.

## Settled on 2026-12-04

Both templates were changed to agree on: key role fail-closed, middleware
order, the 413 answer, security headers and HSTS, MCP message checks, bcrypt
cost 12, duplicate job names, future job times, job notes, metrics text, client
log batches, the key revoke cascade, the CLI's unknown argument and
`set-disabled --enable`, capability order, the maintenance `code`, webhook
length counting, bulk session revoke for viewers, service-account key sign-in,
the Python Dockerfile's doc files, and the whole frontend (`static/`,
`language.yaml`). `config/api.json`, `api.md` and `mcp.json` are now
byte-identical between the two. The docs and comments that contradicted the
code were corrected.

## Rules the templates do not follow yet

Delete an entry once every template follows the rule and tests it. Found while
the Rust template was written from this spec (2026-12-22). `rust-webserver`
follows all of them; Go and Python do not yet:

- **MCP-11**: `readOnlyHint` is false for the GET tools `admin_list_mirrors` and
  `admin_list_view_links`, in the canonical `config/mcp.json` too. Rust's
  generated `mcp.json` has true, its only difference.
- **JOB-2**: no second of slack in the due check.
- **JOB-4**: `job.failed` is queued in control, which has no webhooks, so no
  endpoint ever gets it.
- **CRYPTO-30**: a pending rotation is finished whatever key file is given; a
  different key is not refused.
- **BAK-10**: a second restore within the same second renames over the copy of
  `control.db` the first one kept.
- **INST-38**: an instance left `offline` by a crash during a restore stays
  offline after a restart.
- **INST-34**: the purge does not read the status again, so an instance brought
  back at that moment loses its files.
- **OPS-2**: `config shell`'s `database` is `app.db`, not `control.db`, so
  `scripts/login.sh` with the server stopped says there is no database yet.
- **OPS-33**: `docker/run.sh` tests with `test -r` that the container can read
  `config.yaml` and `secret.key`, which can say yes on a shared folder where
  reading fails; Rust reads them. It also does not wait for the host port after
  removing its own container, so on Colima it can stop with the app down.
- **OPS-39**: `docker/rotate-key.sh` stops the container before it writes the
  new key, so a failure there leaves the app down.

## Differences that remain

- Timestamps in replies: Go writes nanoseconds with `Z`, Python microseconds
  with `+00:00`. Both are RFC 3339; a client must parse either. Settling it
  touches every reply.
- `server.trust_proxy` applies at restart in Go (fiber reads it once) and live
  in Python.
- Client address: Go skips an invalid entry in the proxy header, Python stops at
  it. Only malformed headers see the difference.
- 429: Python sends `Retry-After`; whether Go's limiter does is unverified.
- A streamed reply (a file download, a live stream, an export) renews the session
  in Python and not in Go, whose database can make a write wait for a read the
  stream holds (AUTH-9).
- Restore: Python requires `schema_version` in a backup manifest, Go tolerates
  it missing.
- Webhook delivery: Go reads up to 64 KiB of the receiver's answer and discards
  it; Python never reads it. Not observable.
- Live reload (development only): when polling starts and which hidden paths
  are skipped.
- Go's `manage` accepts `-flag` and `--flag`; Python only `--flag`.
- Python has no two-factor test file of its own.
