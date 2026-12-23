# Open questions

Questions the spec does not answer yet, and the places where the templates
disagree with each other or with their docs. Close an item by writing the
answer into the owning section and deleting it here. None is open now.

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

## Settled on 2026-12-22

Found while the Rust template was written from this spec, and fixed in Go and
Python: MCP-11, JOB-2, JOB-4, CRYPTO-30, BAK-10, INST-38, INST-34, OPS-2,
OPS-33, OPS-39. The gaps that port hit (refusal words, check order, cookies,
login link storage, two-factor, bootstrap, `/api/me`, MCP, the rate limiter,
`language.yaml`, crypto vectors, what control reaches) are answered in their
sections. HTTP-16 (Go's window was not sliding), MCP-9 (Go and Python left out
the refusal's `code`) AUTH-20 (Rust made no first instance) and INST-44 (Rust's order of refusals) came out of
writing those answers down.

## Differences that remain

- Timestamps in replies: Go writes nanoseconds with `Z`, Python microseconds
  with `+00:00`. Both are RFC 3339; a client must parse either. Settling it
  touches every reply.
- `server.trust_proxy` applies at restart in Go (fiber reads it once) and live
  in Python.
- Client address: Go skips an invalid entry in the proxy header, Python stops at
  it. Only malformed headers see the difference.
- A streamed reply (a file download, a live stream, an export) renews the session
  in Python and not in Go, whose database can make a write wait for a read the
  stream holds (AUTH-9).
- Webhook delivery: Go reads up to 64 KiB of the receiver's answer and discards
  it; Python never reads it. Not observable.
- Live reload (development only): when polling starts and which hidden paths
  are skipped.
- Go's `manage` accepts `-flag` and `--flag`; Python only `--flag`.
