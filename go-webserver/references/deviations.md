# Deviations and adaptations

Where this Go template departs from `../../webserver-spec/spec/`, or reaches the
spec's result in a way only Go needs. Everything else the template does is
exactly what the spec says, so this file is short and grows over time.

**When to add an entry:** when the spec asks for something Go, Fiber v3 or
bbolt cannot do cleanly, add an entry here in the same change. If the result
differs, also mark the spec's Implementation-notes row "by design" and name
this file there.

Each entry:

- **Rule:** the spec rule IDs, or the chapter and section, it touches
- **Kind:** *Deviation* (the result differs from the spec or from Python) or
  *Adaptation* (same result, reached another way because of the stack)
- **What we do:** the difference or workaround, and why
- **Since:** the commit it arrived in, when known

## One process per bolt file: the control socket

- **Rule:** CLI-15 to CLI-21, DATA-32 (`11-ops.md`, "The Go control socket")
- **Kind:** Adaptation
- **What we do:** bolt takes an exclusive file lock, so a second process cannot
  open `control.db` or an instance database while the server holds it. `manage`
  reaches a running server through a unix socket (`server/control/`) and opens
  the database directly only when no server answers. `Open` uses a 5 s timeout
  instead of hanging. The socket does not cross machines: two servers on two
  hosts sharing one database is where bbolt has been outgrown. It does not
  cross containers either: in the container the socket is on the container's own
  tmpfs, so a separate `docker run` cannot see a running server, falls back to the
  database, and bolt's lock refuses it after 5 seconds. `manage` then says to use
  `docker exec` (which shares the tmpfs) or to stop the server. Python needs
  none of this, because SQLite in WAL allows many processes (CLI-22).

## Portable single-file binary

- **Rule:** OPS-21 to OPS-23 (`11-ops.md`, "scripts/build.sh (Go only)")
- **Kind:** Adaptation
- **What we do:** `go:embed` compiles the frontend in, and `scripts/build.sh`
  cross-compiles one binary per platform that is also the admin CLI. A
  `./static` directory or an app-dir `language.yaml` overrides the embedded
  copy. The binary has none of Docker's sandboxing, so say that before anyone
  points one at the internet.

## Client address on a malformed X-Forwarded-For

- **Rule:** HTTP-15 (`05-http.md`, Implementation notes "Client address")
- **Kind:** Deviation, by design for now
- **What we do:** Fiber's `c.IP()` skips invalid entries and walks the list right
  to left; Python parses it its own way. The two differ only on a malformed
  header, and the default header, `CF-Connecting-IP`, holds one address.

## Webhook payload key order

- **Rule:** HOOK-5 (`08-background.md`, Implementation notes "Payload key order")
- **Kind:** Deviation, by design
- **What we do:** Go's JSON encoder sorts map keys and renders `created_at`
  itself; Python keeps insertion order. The signature covers the bytes as sent,
  so a receiver never needs the two to match.

## Initials in any script

- **Rule:** UI-57 (`10-frontend.md`, Implementation notes "Initials")
- **Kind:** Deviation, by design (on Python's side)
- **What we do:** Go ships a font, so `app.initials` accepts one to three letters
  or digits of any script. Python draws only `A-Z0-9`, with no imaging library.

## Password sign-in scans users

- **Rule:** AUTH-42 (`03-auth.md`)
- **Kind:** Adaptation
- **What we do:** every record is encrypted, so finding a username reads every
  user, once per attempt. Fine at this template's scale.

## Webhook rows are scanned

- **Rule:** HOOK-14 (`08-background.md`)
- **Kind:** Adaptation
- **What we do:** each run of the `webhooks` job reads the whole outbox, because
  the records are encrypted and cannot be queried. The 7-day retention keeps it
  small unless an app emits a great deal.

## Rate limiter, guess limiters, PIN lockout, live hubs and metrics are per process

- **Rule:** HTTP-16 (`05-http.md`); the guess and PIN limits of `03-auth.md`;
  LIVE-2 and MON-4 (`08-background.md`)
- **Kind:** Adaptation
- **What we do:** the rate limiter is Fiber's, in memory, which is right for the
  single container `docker/run.sh` builds. With several replicas each holds its own
  counters, so the effective limit multiplies: move to a shared
  `limiter.Config.Storage` at that point rather than assuming the limit still
  holds. The per-name and per-address guess limits and the PIN lockout are in
  memory too, so a restart clears them and with several processes each keeps its
  own count. The live hubs reach only the clients of their own process, and
  `/metrics` counts only its own requests, so with replicas each needs its own
  scrape and a nudge needs a shared bus (Postgres `LISTEN`/`NOTIFY`, Redis)
  before it reaches everyone.

## Write deadline of a live stream

- **Rule:** LIVE-3 to LIVE-5 (`08-background.md`)
- **Kind:** Adaptation
- **What we do:** Fiber's `WriteTimeout` is one deadline for a whole response, and
  a stream never finishes. `stream.Serve` therefore sets each write's own deadline
  (30 seconds), which keeps the protection against a client that has stopped
  reading. The 15-second heartbeat has to stay under `WriteTimeout`, which still
  applies until the first heartbeat replaces it. Writes pass through a small
  buffer, so a stalled client can hold its slot for about a hundred seconds
  rather than thirty; the hub's client limit is what bounds that. Python sets a
  30-second timeout on each send because uvicorn has no write timeout.

## Timeouts that bound an upload piece and a download

- **Rule:** FILE-5, FILE-29 (`06-files.md`)
- **Kind:** Adaptation
- **What we do:** the server's 15-second `ReadTimeout` covers one request, so one
  piece (768 KiB) has to arrive in that time: an uplink under about 50 KB/s fails.
  Python has no read timeout on a body (uvicorn), so a slow client can hold a
  connection for as long as one piece takes, which the small piece bounds. On the
  way out, Fiber's 30-second `WriteTimeout` is one deadline for a whole response,
  so a download moves the connection's write deadline 60 seconds ahead before each
  piece (`fileWriteWait`), and memory stays flat whatever the file's size.
