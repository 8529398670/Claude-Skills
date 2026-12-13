# Deviations and adaptations

Where this Python template departs from `../../webserver-spec/spec/`, or reaches
the spec's result in a way only Python needs. Everything else the template does
is exactly what the spec says, so this file is short and grows over time.

**When to add an entry:** when the spec asks for something Python, Starlette,
uvicorn or SQLite cannot do cleanly, add an entry here in the same change. If
the result differs, also mark the spec's Implementation-notes row "by design"
and name this file there.

Each entry:

- **Rule:** the spec rule IDs, or the chapter and section, it touches
- **Kind:** *Deviation* (the result differs from the spec or from Go) or
  *Adaptation* (same result, reached another way because of the stack)
- **What we do:** the difference or workaround, and why
- **Since:** the commit it arrived in, when known

## No control socket: SQLite allows many processes

- **Rule:** CLI-22 (`11-ops.md`, "The Go control socket")
- **Kind:** Adaptation
- **What we do:** SQLite in WAL mode lets `manage` open the database while the
  server runs, so there is no control socket. Commands that need the server
  stopped (restore, rotate-key) check `<app_dir>/server.lock`, which the running
  server holds (`app/core/server_lock.py`).

## No portable binary

- **Rule:** OPS-21 to OPS-23 (`11-ops.md`, "scripts/build.sh (Go only)")
- **Kind:** Deviation
- **What we do:** Python has no `scripts/build.sh` and no `build:` config
  section. The app runs from a checkout (`scripts/run.sh` makes the venv) or from
  the container. Python cannot produce one self-contained executable that runs
  with no interpreter installed; if that is the requirement, `go-webserver` is
  the template for it.

## Client address on a malformed X-Forwarded-For

- **Rule:** HTTP-15 (`05-http.md`, Implementation notes "Client address")
- **Kind:** Deviation, by design for now
- **What we do:** `client_ip` stops at the first invalid entry and returns the
  last trusted hop; Go's Fiber skips invalid entries. The two differ only on a
  malformed header, and the default header, `CF-Connecting-IP`, holds one address.

## Webhook payload key order

- **Rule:** HOOK-5 (`08-background.md`, Implementation notes "Payload key order")
- **Kind:** Deviation, by design
- **What we do:** the body keeps insertion order, with `created_at` from
  `to_iso`; Go sorts keys. The signature covers the bytes as sent, so a receiver
  never needs the two to match.

## Initials in A-Z0-9 only

- **Rule:** UI-57 (`10-frontend.md`, Implementation notes "Initials")
- **Kind:** Deviation, by design
- **What we do:** the icon is drawn from built-in outlines of `A-Z0-9`, so no
  imaging library is needed. `app.initials` accepts `[A-Za-z0-9]{1,3}`; a derived
  initial outside `A-Z` loses its accent, and a word starting with a letter with
  no such form is skipped. Go ships a font and takes any script.

## Container layout pinned without build tags

- **Rule:** CFG-50, OPS-27
- **Kind:** Adaptation
- **What we do:** Python has no build tags, so the Dockerfile copies
  `app/core/layout_container.py` to `app/core/layout_pinned.py` inside the image.
  That file exists nowhere else (it is gitignored). Go compiles
  `layout_container.go` in with `-tags container`. Either way the layout is pinned
  by the program, not by `ENV`.

## One host per database

- **Rule:** DATA-1
- **Kind:** Deviation
- **What we do:** SQLite is a local file. Many processes on one host are fine
  (WAL); several servers on several hosts sharing one database is the point at
  which this template's storage has been outgrown -- move to Postgres.

## One server process

- **Rule:** HTTP-16, AUTH-54, LOG-4, LIVE-2
- **Kind:** Deviation
- **What we do:** the rate limiter's counters, the guess limiters, the live hubs
  and the log writer live in memory in the single uvicorn process `python -m app`
  starts. Add workers or replicas and each holds its own counters, so the
  effective limit multiplies (move the limiter to a shared store at that point),
  and a second process writing one app directory interleaves its log lines with
  nothing coordinating them.

## Encrypted records cannot be queried

- **Rule:** DATA-4, DATA-5, HTTP-20
- **Kind:** Deviation
- **What we do:** lookups are by key and everything else is a scan. Paging bounds
  the response, not the read: each page of a list decodes all of it and then cuts
  out the rows. Password sign-in reads every user record per attempt, and each
  `webhooks` run reads the whole outbox (the 7-day retention keeps it small). Fine
  at internal-tool scale; the wrong shape for reporting, search or joins.

## Instances without a control socket

- **Rule:** CLI-22, INST-38, DATA-25
- **Kind:** Adaptation
- **What we do:** `manage` calls the model functions directly. A migration or
  re-seal under a running server is refused while `server.lock` is held. The pool
  re-reads an instance's registry row from `control.db` on every acquire, and
  `instances/<iid>/instance.lock` is held shared by every borrow and exclusive by a
  restore; a restore that cannot get it fails with exit status 1 where Go answers
  409.

## Stopping cleanly under uvicorn

- **Rule:** JOB-8, JOB-9, LIVE-5
- **Kind:** Adaptation
- **What we do:** uvicorn offers nothing between "a stop was asked for" and "wait
  for every connection", and the lifespan runs after that wait, so an open live
  stream would cost the full 10 seconds on every stop. `app/core/graceful.py`
  (`graceful.run`, `graceful.Server`) runs the hooks that close the streams and the
  reload watcher first. A thread cannot be cancelled, so jobs run through
  `graceful.run_abandonable` on daemon threads, or one long backup would hold the
  process open past the bounds.

## Readiness probe bound

- **Rule:** MON-2
- **Kind:** Adaptation
- **What we do:** the 2-second bound uses `asyncio.wait`, not `wait_for`, because a
  timeout must not cancel a thread that cannot be cancelled. A probe in progress is
  shared by concurrent callers, so a stuck disk costs one thread however often it
  is polled.

## X-Request-ID on a 500

- **Rule:** HTTP-7
- **Kind:** Adaptation
- **What we do:** `server_error`'s response is sent by Starlette's
  `ServerErrorMiddleware`, outside every middleware in the stack, so
  `middleware.internal_error` sets `X-Request-ID` on the response itself.

## Stream write timeout

- **Rule:** LIVE-4
- **Kind:** Adaptation
- **What we do:** uvicorn has no write timeout, so every stream write in
  `EventStream` has a 30-second one; without it a client that stops reading holds
  its slot, and holds up a stop, for as long as the socket lasts.

## Checking the dialled webhook address

- **Rule:** HOOK-13
- **Kind:** Adaptation
- **What we do:** the check replaces `http.client`'s `_create_connection`, which
  runs `getaddrinfo` itself and checks each address before connecting. TLS is
  wrapped around that socket afterwards, so certificate and hostname checks still
  use the name in the URL. `http.client` follows no redirects and reads no proxy
  settings. The attribute is private, so `test_webhooks.py` fails if a Python
  release moves it.

## No body read timeout

- **Rule:** FILE-1, HTTP-6
- **Kind:** Deviation
- **What we do:** uvicorn has no timeout on reading a body, so a slow client can
  hold a connection for as long as one piece takes. The 768 KiB piece bounds that
  for any honest client; Starlette's multipart parser is not used, so nothing
  spills to the temp directory.

## No Kyber

- **Rule:** CRYPTO-35
- **Kind:** Deviation
- **What we do:** there is no well-maintained Python implementation of the
  post-quantum KEM with Alpine wheels to pair with X25519, so it is left out
  rather than vendored. Add it when a feature needs it.
