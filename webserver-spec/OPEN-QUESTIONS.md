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

Delete an entry once both templates follow the rule and test it.

- **HTTP-32 and the last part of AUTH-9** (no cookie on a cacheable reply, and
  no renewal by one), written 2026-12-20. Both templates renew before the route
  runs and send the cookie on whatever reply comes next: Go in `resolveSession`
  (`server/security/security.go`), Python in `_resolve_session` and
  `LoadActor._sending_cookie` (`app/core/security.py`).

## Differences that remain

- Timestamps in replies: Go writes nanoseconds with `Z`, Python microseconds
  with `+00:00`. Both are RFC 3339; a client must parse either. Settling it
  touches every reply.
- `server.trust_proxy` applies at restart in Go (fiber reads it once) and live
  in Python.
- Client address: Go skips an invalid entry in the proxy header, Python stops at
  it. Only malformed headers see the difference.
- 429: Python sends `Retry-After`; whether Go's limiter does is unverified.
- Restore: Python requires `schema_version` in a backup manifest, Go tolerates
  it missing.
- Webhook delivery: Go reads up to 64 KiB of the receiver's answer and discards
  it; Python never reads it. Not observable.
- Live reload (development only): when polling starts and which hidden paths
  are skipped.
- Go's `manage` accepts `-flag` and `--flag`; Python only `--flag`.
- Python has no two-factor test file of its own.
