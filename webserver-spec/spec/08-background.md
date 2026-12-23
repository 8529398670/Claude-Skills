# 08. Background work, logs, live updates and operations

## Purpose

Everything the server does when nobody is asking: the job registry and the
built-in jobs, signed outbound webhooks, the activity log, live updates to open
pages, maintenance mode, health and metrics, backups, and the order in which
all of it stops. Rule prefixes: JOB (jobs and shutdown), HOOK (webhooks), LOG
(activity log), LIVE (streams and reload), MAINT (maintenance mode), MON
(monitoring), BAK (backups).

## Rules

### Jobs

With instances, every job that touches instance data runs once per active
instance with that instance's `Store` (INST-7).

- **JOB-1** Background work MUST run as named jobs in one registry. Each job has
  a unique name, an interval, and a function that returns a one-line note or an
  error. Registering a name twice is a programming error and MUST fail at
  startup. A job MUST NOT start while the same job is still running; the
  overlapping attempt is refused, not queued.
- **JOB-2** A scheduler tick every 30 seconds starts each job that is due. A job
  is due when it has never started, or `now - last_started >= interval`.
  `last_started` is written to the database **before** the run (and `runs` is
  incremented), so due times survive a restart and a job that crashes the
  process is not retried in a tight loop. A tick may come a little early, so
  the comparison allows a second of slack: without it a job whose interval is
  one tick runs on every other tick.
- **JOB-3** A job's record keeps `name`, `runs`, `last_started`, `last_finished`,
  `last_ok`, `last_note`, `last_error`, `last_success` and `last_failure`.
  A panic or exception inside a job MUST be caught and recorded as a failure
  with the error text; it never stops the scheduler.
- **JOB-4** A failed run MUST write a `system` log entry (`background job
  failed`, detail `job` and `error`) and call the failure hook, which queues the
  webhook `job.failed` (`{job}`). The job named `webhooks` is the exception: its
  own failure never queues an event, so a broken delivery cannot feed itself.
  The entry goes to control's log, and to the log of each instance it failed in.
  Webhooks live inside instances (INST-9), so a job that fails in one instance
  queues `job.failed` in that instance; a failure in control has the log entry
  only.
- **JOB-5** `POST /api/owner/jobs/{name}/run` ("Run now", owner only, session or
  key as `api.json` says) starts the job at once in the background and answers
  202; entry `job_run` (detail `name`). A name that is not registered is 404
  `not found`. A job that is already running is 409 `job already running`. Run
  now does not make a job exempt from its own checks (the scheduled backup job
  still answers `not due`, BAK-12).
- **JOB-6** `GET /api/owner/jobs` lists every job with `name`,
  `interval_seconds`, `running`, `interrupted`, `runs`, `next_due`,
  `last_started`, `last_finished`, `last_ok`, `last_note`, `last_error`.
  `interrupted` is true when a start has no later finish and the job is not
  running now (the process died mid-run). `next_due` is `last_started +
  interval`, or now for a job that has never run.
- **JOB-7** Built-in jobs. Each runs every hour unless noted:

  | Name | Does | Present when |
  |---|---|---|
  | `purge` | in this order: expires accounts past their expiry; removes expired sessions and login links, and view links revoked or expired more than 30 days ago; then dead API keys, dead invite links, expired two-factor challenges, and webhook rows (deleted endpoints past their undo window, deliveries finished more than 7 days ago) | always; each cleaner only with its feature |
  | `prune-logs` | LOG-23 | logs enabled when the process started |
  | `instances` | deletes the files of instances archived past `instances.purge_after_days` and marks their rows `purged` (INST-34); note `purged <n>` | always |
  | `backup` | BAK-11 | feature `backups` |
  | `files` | FILE-24 | feature `files` (runs with the switch off) |
  | `webhooks` | HOOK-14, **every 60 seconds** | feature `webhooks` |
  | `mirrors` | AUTH-75: syncs every mirror, **every 30 seconds** | always |

  A job whose feature switch is off MUST do nothing and report a note saying so
  (`switched off`, `off`), not fail.
- **JOB-8** Stopping: the registry's stop waits at most 5 seconds for running
  jobs and cancels nothing; a job still running after that is abandoned, and the
  process exits without waiting for it. Jobs MUST therefore be safe to cut off
  at any point (database writes before file deletes, FILE-24).

### Webhooks

- **HOOK-1** Feature `webhooks` (switch `webhooks.enabled`, live). Off, every
  route answers 404, no event is queued, nothing is sent, and the job's note is
  `switched off`. Stored endpoints and deliveries are kept.
- **HOOK-2** An **endpoint** has an id, a name (1-80 characters after trim), a
  target URL (1-2000 characters), a list of events (never empty), a sealed
  signing secret (the `webhooks` subkey, `07-crypto.md`), `enabled`, and the
  soft-delete pair. It is managed only by the owner, in a browser session; there
  are no MCP tools for it.
- **HOOK-3** The event names are exactly: `user.created`, `user.disabled`,
  `user.deleted`, `user.data_copied`, `user.exported`, `user.imported`, `mirror.created`, `mirror.deleted`, `api_key.created`, `api_key.revoked`, `invite_link.created`,
  `invite_link.revoked`, `job.failed`, `file.uploaded`, `file.deleted`.
  `webhook.test` exists only for HOOK-15 and is never subscribable. An endpoint
  subscribes to a list of names, or to `*`, which means every event except
  `webhook.test`. A stored list that lacks a name an event has since gained does
  not receive it, but `*` always does. `GET /api/owner/webhooks/events` lists the
  names.
- **HOOK-4** The `data` of each event holds ids and labels only, never secrets
  or the target URL:

  | Event | `data` keys |
  |---|---|
  | `user.created` | `user_id`, `display_name`, `role`, and `invite_link_id` when it came from an invite |
  | `user.disabled` | `user_id`, `disabled` |
  | `user.deleted` | `user_id`, and `moved: true` when it moved away (AUTH-89) |
  | `user.data_copied` | `from_user_id`, `to_user_id`, `parts` (`[{name, copied, merged, skipped}]`, AUTH-60); never on a dry run |
  | `user.exported` | `user_id`, `parts` (`[{name, records}]`, the manifest's) |
  | `user.imported` | `user_id`, `from_display_name`, `parts` (`[{name, imported, merged, skipped}]`, AUTH-86); never on a dry run |
  | `mirror.created` | `mirror_id`, `from_user_id`, `to_user_id`, `two_way` (AUTH-76) |
  | `mirror.deleted` | `mirror_id`, `from_user_id`, `to_user_id`, `removed` |
  | `api_key.created` | `key_id`, `user_id`, `name`, `role`, and `created_by` when a key made it |
  | `api_key.revoked` | `key_id`, `user_id` |
  | `invite_link.created` | `link_id`, `label` |
  | `invite_link.revoked` | `link_id` |
  | `job.failed` | `job` |
  | `file.uploaded` | `file_id`, `user_id`, `name`, `size` |
  | `file.deleted` | `file_id`, `user_id`, `name` |
  | `webhook.test` | `webhook_id` |

- **HOOK-5** The body of a delivery is one JSON object with `id` (a random
  event id), `event`, `created_at`, `data`, and, when someone caused the event,
  `actor` (`actor_user_id`, `actor_name`, `actor_key_id`, `actor_key_name`, those
  that apply). The body is rendered **once**, when the event is queued, and
  stored byte for byte; every attempt and every resend sends those exact bytes.
- **HOOK-6** Events use an **outbox**: emitting an event writes one delivery
  record per matching, enabled endpoint, in the same step as the change that
  caused it, then wakes the `webhooks` job so it goes out within moments rather
  than a minute. A failure to queue MUST NOT fail the caller. Delivery is
  at-least-once: a receiver MUST be able to see the same event twice.
- **HOOK-7** A delivery is a `POST` of the stored body with these headers:

  | Header | Value |
  |---|---|
  | `Content-Type` | `application/json` |
  | `User-Agent` | `webhooks` |
  | `X-Webhook-Event` | the event name |
  | `X-Webhook-Delivery` | the delivery record's id |
  | `X-Webhook-Signature` | `t=<unix seconds>,v1=<hex>` |

- **HOOK-8** The signature is HMAC-SHA256, lowercase hex. The key is the
  endpoint's signing secret as text, including its `whsec_` prefix, as UTF-8
  bytes. The message is the ASCII timestamp, a dot, then the body bytes:
  `"<t>.<body>"`. `t` is taken fresh on every attempt, so a retry carries a new
  timestamp over the same body. A receiver SHOULD reject a timestamp more than a
  few minutes old. Both templates read the shared vector (secret, timestamp,
  body, expected header) from `webhook_cases.json`, and a new implementation
  MUST pass it (`13-conformance.md`).
- **HOOK-9** The secret is `whsec_` followed by 24 random bytes in base64url.
  It is shown once, in the reply to create and to rotate (`/rotate-secret`),
  and never again.
- **HOOK-10** An attempt succeeds on any 2xx answer. Redirects are NOT followed
  (a 3xx is a failure), the response body is not used, and each attempt has a
  total timeout of `webhooks.timeout_seconds` (10, 1-60).
- **HOOK-11** Retries: a failed attempt that may succeed later schedules the
  next one after 1 minute, 5 minutes, 30 minutes, 2 hours, 12 hours, for
  attempts 1 to 5. The sixth failure sets status `failed` for good. A failure
  that cannot get better is final at once: the endpoint is off, deleted or
  missing (`the endpoint is off`), the target fails the check of HOOK-12, or the
  signing secret cannot be unsealed (`the signing secret could not be read`).
- **HOOK-12** The target MUST be public. The check runs when an endpoint is
  created, when its target changes, and again before **every** send:
  - a full `https` URL with a host, no user-info, at most 2000 characters
    (`http` only while `webhooks.allow_private_targets` is on, default off);
  - the host is not `localhost`, not `*.localhost`, and not an IP literal in a
    blocked range (an IPv4-mapped IPv6 address is judged as its IPv4 form);
  - a host name passes this static check and is judged at connect time.
- **HOOK-13** The **dialled address** MUST be checked too: after the name is
  resolved, every address, and the one actually connected to, is tested against
  the blocked ranges, and a blocked one is never connected to (this defeats DNS
  rebinding and names that resolve to private space). No proxy environment
  variable may redirect the request. Blocked ranges: `0.0.0.0/8`, `10.0.0.0/8`,
  `100.64.0.0/10`, `127.0.0.0/8`, `169.254.0.0/16`, `172.16.0.0/12`,
  `192.0.0.0/24`, `192.0.2.0/24`, `192.168.0.0/16`, `198.18.0.0/15`,
  `198.51.100.0/24`, `203.0.113.0/24`, `224.0.0.0/4`, `240.0.0.0/4`, `::/128`,
  `::1/128`, `64:ff9b::/96`, `100::/64`, `2001:db8::/32`, `2002::/16`,
  `fc00::/7`, `fe80::/10`, `ff00::/8`.
- **HOOK-14** Each run of the `webhooks` job sends at most 50 deliveries that are
  `pending` with `next_attempt_at` due, oldest first, and reports `sent <n>,
  failed <m>`, `nothing to send` or `switched off`. A finished delivery
  (`delivered` or `failed`) is kept 7 days, then removed by `purge`.
- **HOOK-15** Owner routes (names in `api.json`, tag Webhooks): list and create
  endpoints; `/enabled`, `/rename`, `/target`, `/rotate-secret`, `/delete`,
  `/restore` on `{webhook_id}`; `POST .../test`; `GET .../deliveries`; and
  `POST .../deliveries/{delivery_id}/resend`.
  - Rename and target changes take an optional `expect` (the current name, or
    the current target); a mismatch is 409 (for the target, `the webhook was
    changed somewhere else in the meantime`).
  - Test queues a `webhook.test` delivery to that endpoint only and answers 202.
    A switched-off endpoint still gets the delivery, which fails with `the
    endpoint is off`.
  - Deliveries list newest first, paged, without bodies.
  - Resend works only on a `failed` delivery (else 409 `delivery_not_failed`; no
    such delivery is 404 `no such delivery`), creates a **new** delivery record
    with a new id and the **same body**, and answers 202.
  - Because the body is stored, a resend carries the original payload `id`
    while `X-Webhook-Delivery` is the new record's id. A receiver MUST therefore
    deduplicate on the payload `id`, not on the header.
  - Delete and restore follow the soft-delete rule (`02-data-model.md`).
- **HOOK-16** Validation: name 1-80 after trim, URL 1-2000, at least one known
  event. The messages are `name must be 1-80 characters, the url at most 2000,
  and at least one known event picked` (create), `name must be 1-80 characters`
  (rename) and `the url must be at most 2000 characters, with at least one known
  event picked` (target).
- **HOOK-17** Activity entries: `webhook created` (detail
  `webhook_id`, `name`), `webhook enabled set`, `webhook renamed`, `webhook
  target changed` (detail `webhook_id`, `events`), `webhook secret rotated`,
  `webhook deleted`, `webhook restored`, `webhook delivery resent`. The target
  URL MUST NOT be logged.

### Activity log

- **LOG-1** Piece `logs`. The server MUST keep an activity log of what happened,
  never of what was said. Whether the log runs is `logs.enabled` (restart).
  Off, nothing is written, nothing is read, the Logs screen is gone, and
  `/api/logs/events` answers 404.
- **LOG-2** The log is one file per UTC day: `<app dir>/logs/YYYY-MM-DD.jsonl`.
  When a file reaches `logs.max_file_mb` (50), the next lines go to a new part
  `YYYY-MM-DD.N.jsonl`. After compression (LOG-23) a file ends `.jsonl.gz`. A
  restart continues in the newest uncompressed part of today.
- **LOG-3** A line is one JSON object. With `server.encrypt_at_rest` on, a line
  is instead `base64(nonce(24) || ciphertext || tag(16))` (standard base64) under
  the `logs` subkey (`07-crypto.md`). A reader tells them apart by a first
  character of `{`. It MUST also open lines sealed with `secret.key` itself,
  from before subkeys. A line longer than 1 MiB or that cannot be read is
  skipped, never fatal.
- **LOG-4** Writes MUST never block a request. Entries go to an in-memory queue
  of 10 000; when it is full the entry is dropped and counted. The count is
  shown on the Logs screen and as the metric `app_logs_dropped_total`; when
  drops have happened a `warn` entry `<n> log entries dropped: the writer fell
  behind` is written. The writer flushes every second or every 200 lines.
- **LOG-5** An entry has `ts`, `kind`, `level`, `request_id`, `actor`
  (`user_id`, `name`, `role`, `method` of `session`, `api_key` or `anon`,
  `key_id`, `key_name`), `ip`, `ua` (at most 300 characters), `request`
  (`method`, `path`, `status`, `ms`, `bytes_out`, `referer`), `ui` (`action`,
  `screen`, `target`, `fields`, `detail`, `at`), `client`, `msg` (at most 500)
  and `detail`. Fields that do not apply are left out.
- **LOG-6** Kinds: `request`, `ui`, `auth`, `admin`, `error`, `system`. Levels:
  `info`, `warn`, `error`. A response with status 500 or above is kind `error`
  and level `error`; 400-499 is level `warn`. `auth` and `admin` entries carry a
  free-text `msg` and a `detail` of ids and names only; the helper that writes
  them adds the actor to `detail`.
- **LOG-7** Every request is logged once, after it finishes, as kind `request`,
  except: `/api/logs/events`, `/api/health`, `/api/ready`, `/metrics`,
  `/api/owner/logs*` (so reading the log does not fill it), and static assets
  unless `logs.static_assets` (false).
- **LOG-8** Never logged, anywhere: request or response bodies, cookies, the
  `Authorization` header, an API key's secret. In a logged path, the segment
  after `/login/` or `/join/` becomes `…`. In a query string, the value of any
  of `token`, `key`, `secret`, `code`, `credential`, `csrf_token`, `pin`,
  `password`, `password_digest`, `challenge`, `recovery_code` (keys matched
  without regard to case) becomes `…`. A path is capped at 300 characters and
  the referer, redacted the same way, at 300.
- **LOG-9** Each request has an id: 16 hex characters made by the server (a
  caller-supplied value is ignored). It is the `X-Request-ID` response header on
  **every** response, the `request_id` of its log entries, the `request_id` of a
  5xx JSON body, and printed on the error page. The id is made by the outermost
  middleware, so even a refused request has one.
- **LOG-10** `logs.echo` (true) prints one console line per logged request,
  `[req] METHOD PATH STATUS ms IP name`. `logs.ui_clicks` (true) tells the page
  whether to send click events (`logs_ui_clicks` in `/api/me`).
- **LOG-11** Client events: `POST /api/logs/events` takes `{tab, events[]}`,
  answers `{accepted}`. It is feature `logs`: 404 when the log is off. Allowed `action` values:
  `session_start`, `nav`, `click`, `submit`, `undo`, `redo`, `error`,
  `fetch_fail`; others are dropped. At most 50 events per call and 600 per
  account per minute (sliding window; the rest are dropped, not refused).
- **LOG-12** The server MUST bound every client-supplied field: `tab` 32
  characters, `screen` and `target` 120, `at` 40, `fields` at most 30 entries of
  at most 60 characters; `detail` and `client` are kept only when their JSON is
  at most 2048 bytes and strings inside are cut to 200. `error` and `fetch_fail`
  events are level `error`. `client` is read only from `session_start`. The
  server, never the client, sets `ts`, actor, `ip`, `ua`.
- **LOG-13** The owner's Logs routes (names in `api.json`, tag Logs) answer 404
  `not_found` to anyone but the owner's browser session, so their existence is
  not shown. They are: the days list (`q`), one day (`days/{date}`), its
  download, its delete, prune, the live stream (LIVE-6), and the ip-names
  list, set and remove.
- **LOG-14** The days list returns, per day, `date`, `bytes`, `parts`,
  `compressed`, `entries`, `errors` and, for a search, `matches`; plus
  `total_bytes`, `dropped` and `settings` (the `logs.*` keys and `encrypted`).
  A search leaves out days with no matches.
- **LOG-15** One day pages with `before` (a line number, 0 or more) and `limit`
  (1-1000, default 200) and returns entries newest first, each with its line
  `pos` and `ip_name`, and `next` for the following page. A malformed date is 400
  `bad_day`.
- **LOG-16** Download of a day answers `application/x-ndjson` with
  `Content-Disposition: attachment; filename="logs-<date>.jsonl"`, plain
  (decrypted, decompressed) lines oldest first, each with `ip_name` added.
- **LOG-17** Deleting a day removes all its parts; today's log cannot be deleted
  (409 `logs_today`). 
- **LOG-18** Search: the query is split into terms that are **all** required. A
  bare word matches anywhere in the lowercased entry JSON or in the `ip_name`; a
  `"quoted phrase"` is one term; `key:value` filters; a comma in the value means
  OR; a leading `-` negates the term. Keys: `kind`, `level`, `user` (a name
  substring or an exact id; an entry without a user id never matches), `status`
  (a code, or `4xx` or `5xx`), `method`, `path` (prefix), `ip` (prefix, or a
  substring of its name), `action`, `screen`. An unknown key, or one with an
  empty value, is treated as free text. A query never fails.
- **LOG-19** ip-names label addresses on screen. A target is an address or a
  CIDR range, stored normalised: IPv4-mapped IPv6 unwrapped, any zone dropped, a
  range masked to its network, a range covering one address stored as that
  address. A name is 1-80 characters after trim. Bad input is 400
  `bad_ip_target` or `bad_ip_name`. Names are added when the log is **read**, never
  written into the file, and the most specific match wins (exact address, then
  the narrower range, then the wider). Entries `ip name set` and `ip name
  removed` (detail `target`).
- **LOG-20** Retention keys (all `[live]`): `logs.retention_days` (30, 1-3650),
  `logs.max_total_mb` (500), `logs.max_file_mb` (50, from 1 to `max_total_mb`),
  `logs.compress_after_days` (1, 0 or more; 0 never compresses).
- **LOG-21** Prune (the `prune-logs` job, and `POST` prune for the owner, which
  answers `{compressed, deleted, bytes_before, bytes_after}`) works on whole UTC
  days and MUST never touch today. In order:
  1. a day older than `retention_days` is deleted;
  2. a day at least `compress_after_days` old (when above 0) is gzipped part by
     part, each written to a temporary name and renamed into place;
  3. while the total exceeds `max_total_mb`, the oldest day is deleted.
- **LOG-22** Shutdown MUST flush: the logger is the last thing to close, so the
  `server stopped` entry and everything queued before it reach the disk
  (JOB-9).
- **LOG-23** The job `prune-logs` runs LOG-21 hourly and reports what it did.
  It is registered only when the log was enabled at start.

### Live updates

- **LIVE-1** Three kinds of live update exist: the page's change stream
  (LIVE-8), the owner's log stream, and, while developing, the frontend reload.
  All MUST be cheap and closable.
- **LIVE-2** A hub carries event streams. The log stream's hub MUST serve at
  most 8 clients at once, and the change stream's at most 256 per scope; one
  more gets 503 with JSON `{"error":"too many live streams"}`. Each client has
  a queue of 16 messages, and a nudge for a client whose queue is full is
  dropped rather than waited for: a stream carries "something changed", not
  data. A client that lost one MUST get one `event: changed` / `data: 1`
  frame once its queue has emptied.
- **LIVE-3** A stream response has `Content-Type: text/event-stream`,
  `Cache-Control: no-store` and `X-Accel-Buffering: no`. It starts with
  `retry: 5000` (a blank line ends it) and one `event: changed` / `data: 1`
  frame, so a client reads once at connect. A heartbeat comment `: ping` follows
  every 15 seconds. `HEAD` answers the headers only.
- **LIVE-4** Every write to a stream has a 30-second deadline; a stalled reader
  must not hold a slot. Access is re-checked on **every** heartbeat, and the
  stream ends when the check says no or a write fails (a session that was
  signed out or demoted stops receiving at the next ping).
- **LIVE-5** Closing the hub (shutdown) ends every open stream and refuses new
  ones, so a stream never delays stopping.
- **LIVE-6** `GET /api/owner/logs/stream` sends `event: changed` after new log
  entries are flushed, at most once per second. The page then re-reads through
  the normal Logs routes. Its access check is that the session still belongs to
  the owner.
- **LIVE-8** `GET /api/changes?topics=<a,b,...>` (browser session only, anyone
  signed in) is the one stream a page keeps open for its live screens. A topic
  matches `^[a-z][a-z0-9_]{0,39}$`; the list is comma-separated, duplicates
  ignored, 1 to 32 topics, else `400` with error `bad_topics`. After LIVE-3's
  opening frame, each change is `event: change` with the topic as its data,
  sent only to pages that asked for that topic, and only within the scope it
  happened in, except a change to the whole server (the jobs), which goes to
  every scope. The page re-reads through the normal routes. Its access check
  is that the session is still valid and its account not disabled.
- **LIVE-9** The background job registry says `jobs` (LIVE-8) to every scope
  after a run's start is saved and again after its finish is saved.
- **LIVE-7** Frontend live reload is `GET /api/live?boot=<id>&since=<stamp>`: a
  long poll of up to 25 seconds, answered `Cache-Control: no-store` with `{boot,
  stamp, changed}`. `boot` is new on each process start; a page whose `boot`
  differs reloads, as does a `changed` of null. The server looks at the
  modification time and size of the static files every 300 ms and ignores names
  starting with a dot. Closing the watcher answers waiting requests.
- **LIVE-10** `server.live_reload` (restart): `auto` turns it on only for a
  development build (`version` is `dev`; Go also needs static files served from
  disk rather than embedded), `always`, or `never`. When off, the route does not
  exist and answers 404.

### Maintenance mode

- **MAINT-1** Piece `maintenance`. `server.maintenance` is `none`, `read_only` or
  `full` (live). Any other value is refused when the config loads. The mode is
  reported to pages as `maintenance` in `/api/me`; the banner text
  `server.announcement` is a separate setting.
- **MAINT-2** Always open in every mode: `/api/health`, `/api/ready`, `/metrics`,
  `/api/language`, `/api/me`, `/api/logout`, `/api/login`, `/api/login/options`,
  `/api/login/two-factor`, `/api/login/password`, `/login`, `/login/*`, and
  static assets that are not HTML. Signing in must work so the owner can get in.
- **MAINT-3** `read_only` lets `GET` and `HEAD` through and refuses every other
  method, and also refuses `/join`, `/join/*`, `/api/join/*` (feature
  `invite_links`) and `POST /mcp`. `full` refuses everything not in MAINT-2.
- **MAINT-4** The owner's **browser session** is exempt from refusal. An owner's
  API key is not. The check fails closed: if the actor cannot be determined, the
  request is refused. The command line `manage` and the control socket are not
  requests and are unaffected; jobs keep running.
- **MAINT-5** A refusal is 503 with `Retry-After: 300`. A browser page request
  (`GET` or `HEAD`, not under `/api`, `/mcp` or `/metrics`, with `Accept`
  containing `text/html`) gets the error page; everything else gets JSON
  `{"error":"this app is in maintenance mode","code":"maintenance","maintenance":"<mode>"}`. This body
  has no `code` field.
- **MAINT-6** The path is normalised before it is compared, so case or a
  trailing slash cannot slip past. The check runs after the actor is loaded and
  inside the request log, so refusals are logged.

### Monitoring

- **MON-1** `GET /api/health` is public, touches nothing, and answers 200
  `{"ok":true}`. The `health` subcommand does `GET
  http://127.0.0.1:<port>/api/health` with a 2-second timeout and needs 200.
- **MON-2** `GET /api/ready` is public and answers 200 `{"ok":true}` or 503
  `{"ok":false}`. It is ready only when the database answers, the schema version
  is the latest, and the owner record is readable. It waits at most 2 seconds,
  and concurrent callers share one check. It is not logged and counts against the
  general rate budget.
- **MON-3** Feature `metrics`: `GET /metrics` exists only with `metrics.enabled`
  (false) **and** `auth.api_keys`; otherwise 404. It accepts an **admin API key
  only**; a browser session is refused. It is not logged. The answer is
  Prometheus text, `Content-Type: text/plain; version=0.0.4; charset=utf-8`.
- **MON-4** Metrics live in memory and reset on restart. Every family has `HELP`
  and `TYPE` lines, an `app_` prefix and no path labels (path labels would let
  attackers grow memory):

  | Family | Type | Labels |
  |---|---|---|
  | `app_http_requests_total` | counter | `method`, `status_class` |
  | `app_http_request_duration_seconds` | histogram | `le` only |
  | `app_http_requests_in_flight` | gauge | |
  | `app_uptime_seconds` | gauge | |
  | `app_logs_dropped_total` | counter | |
  | `app_job_last_success_timestamp_seconds` | gauge | `job` |
  | `app_job_last_failure_timestamp_seconds` | gauge | `job` |

  `method` is one of a fixed list or `OTHER`; `status_class` is `1xx` to `5xx`.
  Histogram buckets: 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10 and
  `+Inf`. Event streams are left out of the duration histogram. A job gauge is
  written only for a job that has such a time.
- **MON-5** The request id of LOG-9 is part of monitoring: it MUST be on every
  response and in every 5xx body, so a report can be matched to a log line.

### Backups

- **BAK-1** `manage backup` and `manage restore` are core and always present.
  Scheduled backups are the feature `backups` (`backups.enabled`, default
  false).
- **BAK-2** A backup is one `.tar.gz` (gzip level 1) containing `manifest.json`,
  `control.db`, `instances/<iid>/app.db` and `instances/<iid>/storage/` for each
  instance (INST-36), `config.yaml`, and `secret.key` only when asked
  (`include-key`). It MUST NOT contain `logs/`, `uploads/` or symbolic links.
- **BAK-3** Names are `backup-YYYYMMDD-HHMMSS.tar.gz` (manual) and
  `auto-YYYYMMDD-HHMMSS.tar.gz` (scheduled), UTC. A backup is written to a
  temporary `.backup-*` file in the target directory, synced, then renamed; an
  existing target is refused, never overwritten. `-out` may be a file or a
  directory. The default directory is `<app dir>/backups`.
- **BAK-4** The manifest is JSON with `format` (2: a whole-container backup, INST-36; a
  format 1 backup, from before instances, is still read), `app`, `created_at`,
  `schema_version`, `encrypt_at_rest`, `key_fingerprint` and `contains_key`. The
  fingerprint is the first 16 hex characters of SHA-256 of
  `key-fingerprint-v1:` followed by the key's hex.
- **BAK-5** The database copy MUST be a consistent snapshot taken while the
  server runs. `storage/` is copied as is (finished files never change,
  FILE-14). A file that shrinks while being read fails the backup.
- **BAK-6** Without `include-key`, the archive does not hold the key; the
  manifest's fingerprint tells which key a backup needs (BAK-9).
- **BAK-7** Restore needs the server stopped, and checks twice (the database
  lock, or the server lock file) that it is. It MUST ask for explicit
  confirmation (`-yes` / `--yes`).
- **BAK-8** Restore unpacks into a `.restore-*` directory inside the app dir and
  validates every entry first: only the allowed names, no absolute paths, no
  `..`, no backslashes, only regular files and directories, no duplicates. The
  manifest must have `format` 1 or 2 (a newer one is refused, naming the
  version that made it), a `schema_version` not newer than this build, and the
  archive must hold `app.db` (format 1) or `control.db` (format 2) with the
  database of every `iid` the manifest lists. Its `encrypt_at_rest` MUST equal the
  current `config.yaml`'s.
- **BAK-9** The key is found by the manifest's fingerprint, trying in order:
  the key file named with `-key-file` / `--key-file`, the current
  `secret.key`, the one inside the archive. If none matches, restore is refused
  and the message names the fingerprint. When the key differs from the current
  one, or the records are sealed the older way, the records are re-keyed onto the
  current key. `secret.key` is never rewritten.
- **BAK-10** After the restored database reads back, the swap is done by
  renames, never deletes. For a format 2 backup `control.db` becomes
  `control.db.before-restore-<stamp>` and `instances/` becomes
  `instances.before-restore-<stamp>`; each instance's activity log is moved
  into the instance put back, because a backup holds no logs. For a format 1
  backup `app.db` becomes `app.db.before-restore-<stamp>` and `storage/`
  becomes `storage.before-restore-<stamp>`. In both, the archive's
  `config.yaml` is kept as `config.yaml.from-backup-<stamp>`. A failed rename of
  the database rolls the rest back. A `<stamp>` that is taken gets a number
  after it (`-2`, `-3`, ...), the same for every name of one restore, because
  renaming over an earlier copy would delete it. The live
  `config.yaml` is never replaced.
- **BAK-11** The job `backup` runs hourly, but only writes when due: when
  there is no `auto-` backup, or the newest is older than `backups.interval_hours`
  (24, at least 1) less 5 minutes. After writing it keeps the newest
  `backups.keep` (7, at least 1) `auto-` backups, never touching manual ones,
  removes `.backup-*` and `.snapshot-*` leftovers older than 24 hours, and
  writes the `system` entry `scheduled backup written` (detail `path`, `bytes`,
  `removed`).
- **BAK-12** The job's notes are `off` (feature switched off), `not due`
  (also what Run now answers when nothing is due), and `wrote <name>`.

### Stopping cleanly

- **JOB-9** On a stop signal the process MUST stop in this order, so no
  accepted work is lost and the log is complete: first stop taking new work and
  close the live streams and the reload watcher (LIVE-5); then let in-flight
  requests finish for up to 10 seconds; then stop the job registry (JOB-8); then
  write the `server stopped` entry and close the logger, flushing it (LOG-22);
  then close the database. The container's stop timeout MUST be longer than the
  sum (20 seconds in both templates' `docker/run.sh`). Job threads left
  running at exit MUST NOT keep the process alive.

## Wire formats

- Schemas in `api.json` (names): the job row, the webhook endpoint and
  delivery rows, the log day list, day page, ip-name rows, and the client event
  batch. Tags: Jobs, Webhooks, Logs, Monitoring.
- Webhook delivery: headers of HOOK-7; the signature header
  `X-Webhook-Signature: t=<unix seconds>,v1=<hex>`; the body of HOOK-5. The
  shared test vector is `webhook_cases.json`.
- Log line (plain): one JSON object per line, fields of LOG-5. Sealed: one base64
  string per line.
- Stream frames: `retry: 5000`, `event: changed` + `data: 1`, `: ping`.
- Refusals: maintenance 503 body (MAINT-5); too many streams 503 `{"error":"too
  many live streams"}`.
- Error codes named here: 404 `not found`, 409 `job already running`, 409
  `delivery_not_failed`, 404 `no such delivery`, 400 `bad_day`, 409 `logs_today`,
  400 `bad_ip_target`, 400 `bad_ip_name`.
- Config keys: `webhooks.enabled`, `webhooks.timeout_seconds`,
  `webhooks.allow_private_targets`, `logs.enabled` (restart), `logs.retention_days`,
  `logs.max_total_mb`, `logs.max_file_mb`, `logs.compress_after_days`,
  `logs.static_assets`, `logs.ui_clicks`, `logs.echo`, `server.maintenance`,
  `server.announcement`, `server.live_reload` (restart), `metrics.enabled`,
  `backups.enabled`, `backups.interval_hours`, `backups.keep`.

## State and flows

Records: `jobs` (JOB-3), `webhooks` and `webhook_deliveries` (HOOK-2, HOOK-14),
the log files on disk (LOG-2), `ip_names` (LOG-19).

```
event happens -> delivery row(s) pending -> webhooks job wakes
   attempt n: check target (HOOK-12) -> dial + check address (HOOK-13)
              -> POST signed body -> 2xx: delivered
                                  -> else n<6: next_attempt_at = now + wait[n]
                                  -> n=6 or unfixable: failed (owner may resend)
```

Wait after failed attempt 1..5: 1 min, 5 min, 30 min, 2 h, 12 h.

Order of the stack for one request (outermost first): request id, request log,
actor loading, maintenance check, the remaining guards of `05-http.md`.

Stop order: signal; close streams and watcher; drain 10 s; stop jobs 5 s; `server
stopped`; flush logger; close control socket and database.

## Implementation notes

| | Go | Python |
|---|---|---|
| Jobs | `server/jobs/jobs.go`, `housekeeping.go`, `files.go`; `server/models/job.go`; `server/routes/jobs.go` | `app/core/jobs.py`, `housekeeping.py`; `app/models/jobs.py`; `app/routes/jobs.py` |
| Webhooks | `server/webhooks/webhooks.go`; `server/models/webhook.go`; `server/routes/webhooks.go`; vector `server/webhooks/webhook_cases.json` | `app/core/webhooks.py`; `app/models/webhooks.py`; `app/routes/webhooks.py`; vector `app/tests/webhook_cases.json` |
| Sending | `http.Client` with a `Control` hook on the dialer (address check), `DisableKeepAlives`, reads up to 64 KiB of the answer | `http.client` with a guarded `_create_connection`, a `threading.Timer` deadline, never reads the answer |
| Payload key order and `created_at` (by design: the signature covers the bytes as sent, so a receiver never needs them to match; see each skill's `references/deviations.md`) | keys sorted; time rendered by the JSON encoder | insertion order; `to_iso` |
| Log writer | `server/logs/writer.go`, `store.go`, `entry.go`, `redact.go`, `query.go`, `off.go`; `server/middleware/request_log.go`, `request_id.go`; `server/models/ip_name.go`; `server/routes/logs.go`, `audit.go` | `app/core/logs.py`, `request_log.py`, `request_id.py`; `app/models/ip_names.py`; `app/routes/logs.py` |
| SSE hub | `server/stream/stream.go`; log stream in `server/routes/logs.go` (`streamLogs`) | `app/core/sse.py`; log stream in `app/routes/logs.py` |
| Change stream | `server/changes/changes.go`; `server/routes/changes.go` (`streamChanges`); `Guard.StillSignedIn`; page side `static/js/changes.js` | `app/core/changes.py`; `app/routes/changes.py` (`stream_changes`); `security.still_signed_in`; page side `static/js/changes.js` |
| Live reload | `server/livereload/livereload.go`; polls from construction; walks hidden directories but ignores dotfiles | `app/core/live_reload.py`; polling starts at the first request; skips hidden directories |
| Maintenance | `server/middleware/maintenance.go` | `app/core/maintenance.py` |
| Metrics | `server/metrics/` | `app/core/metrics.py` (`go_float` reproduces Go's `%g`, so the text is the same) |
| Health | `server/healthcheck/`; `server/routes/` health and ready | `app/core/healthcheck.py`; `app/routes/` health and ready |
| Backups | `server/backup/backup.go`, `manage.go`, `control.go`; snapshot is a bbolt read transaction; `manage backup` can run against a live server through the control socket; flags `-out -include-key`, `-from -yes -key-file`; restore lock is the bbolt lock | `app/core/backup.py`, `manage.py`; snapshot is `VACUUM INTO`; opens the database directly; flags `--out --include-key`, `--from --yes --key-file`; restore lock is the server lock file; WAL and SHM files move with the database |
| Shutdown | signal, then close control socket, log stream hub and reload watcher; drain (`drainWait` 10 s); deferred in order: stop jobs, `server stopped`, `logger.Close`, control close, store close | `graceful.Server` (`app/core/graceful.py`) runs `on_stop` first (hub and watcher); uvicorn waits up to 10 s (`timeout_graceful_shutdown`); lifespan shutdown then cancels the config watcher, stops jobs, closes the hub, writes `server stopped`, closes the logger (join up to 10 s); job threads are daemons |

## Why

- **Due times come from the last start, not from when the process began
  (JOB-2).** A job never run, or overdue, runs right after boot, so a server
  restarted more often than a job's interval still runs it, and one that ran a
  minute before a restart does not run twice. A loop that sleeps an interval
  before its first run never runs on a server restarted that often.
- **The start is written before the job runs (JOB-2, JOB-6).** A job that kills
  the process has used its turn, so it cannot crash the server on every boot; it
  shows as Interrupted. `running` is memory, never a stored flag, because a
  stored one would stay true after a crash.
- **`note` says what a run did (JOB-3).** "not due" and "wrote a backup" both end
  with no error, and the owner needs to tell them apart. A run that did part of
  its work returns a note and an error together. A purge step that fails does not
  stop the next one.
- **Runs never overlap (JOB-1, JOB-5),** whichever of the schedule and the owner
  asked first. Run now answers 202 as the run starts, because a backup can
  outlast a request.
- **A job has to be safe to lose at any moment (JOB-8).** Nothing is cancelled:
  shutdown waits up to five seconds for a run, then leaves it, because the
  process can be killed at any time anyway.
- **Jobs live in this process (JOB-2).** They stop with it, and there is no
  queue: a run missed while the server was down happens once, on the next boot.
  The job records are ordinary records, so they go into backups and a restored
  database brings back when each job last ran.
- **Why delivery is an outbox (HOOK-6).** A slow receiver never holds up a
  request and a restart loses nothing. An emit asks for a run straight away;
  when one is already going, a later run picks the row up, within about a minute.
- **Delivery is at least once (HOOK-6, HOOK-15).** A crash between the send and
  recording it sends it again, so a receiver dedupes on the payload's `id`. A
  retry sends the same bytes with the same `X-Webhook-Delivery`, and a resend the
  same bytes under a new one, so only the payload `id` is stable across both.
- **Why no MCP tools and owner only (HOOK-2).** An endpoint sends what happens
  here to somewhere else, so a leaked key must not be able to add one. An
  `instance_admin` gets the same 404 an unknown route gets, because an endpoint
  is outbound HTTP.
- **Why the events are a fixed list (HOOK-3, HOOK-4).** Their names are a promise
  to whoever receives them, which the activity log's free-text messages are not.
  A change made through MCP fires too, and switching the log off changes
  nothing. Sign-ins are left out on purpose: they are frequent, and nobody needs
  them yet. To add an event, append it to the list and emit it where the thing
  happens. An event not on a stored list still reaches `*` subscribers. Payloads
  carry ids and names only, the same rule as a log entry's detail.
- **What a receiver does (HOOK-8).** Check the signature against the raw bytes
  before parsing, compare in constant time, and refuse an old `t`, so a captured
  request cannot be replayed. The shared vector in `webhook_cases.json` has
  worked examples.
- **Why the signing secret is recoverable (HOOK-2, HOOK-9).** Unlike a key's, it
  has to come back, because the server signs with it. So it is sealed with the
  secret key on its own, the way a TOTP secret is (`07-crypto.md`), and carried
  across a rotation and a restore. It is shown once, on creation.
- **Why the address check is on the dialled address (HOOK-12, HOOK-13).** This is
  the only code that calls an address someone typed, so it is where a
  server-side request forgery would start. The check that counts is on the
  address actually dialled, after DNS, so a name that resolves to something
  public today and `169.254.169.254` tomorrow gets nowhere. The transport has no
  proxy, so a proxy environment variable cannot route around it, and redirects
  are not followed. TLS is wrapped around the checked connection, so certificate
  and hostname checks still use the name in the URL. The blocked ranges cover
  this machine, private networks, link-local (where cloud metadata lives) and
  everything else that is not the public internet, and the same list is in both
  templates. `webhooks.allow_private_targets` lifts all of this and allows plain
  `http`, for a receiver on the same network.
- **Editing an endpoint (HOOK-15).** The name, address and events can change, and
  a new address gets the same check as a new endpoint's. Deliveries still waiting
  go to the new address, because the sender reads the endpoint at each attempt:
  that is what fixing a mistyped one needs. A new secret replaces the signing
  secret at once, with no overlap and no way back. Each attempt is signed as it
  is sent, so a receiver that refuses deliveries until it has the new secret gets
  them on a retry.
- **No URL in text that is kept (HOOK-17).** A delivery's error text never holds
  the URL, which may carry a token. The audit log records an endpoint's name and
  id only, for the same reason.
- **What each kind of log entry records (LOG-6).**

  | Kind | What it says |
  |---|---|
  | `request` | method, path, status, ms, bytes, referer |
  | `error` | the handler's error text or exception (the client only ever sees "internal error" and the request id) |
  | `auth` | signed in, link refused, joined through an invite, wrong PIN, password refused, wrong code, 2FA on or off, signed out, another session ended, PIN or password changed |
  | `admin` | account, key and invite-link changes, log days deleted, prunes, jobs started by hand |
  | `ui` | screens, clicks, form submits, undo and redo, JS errors, failed calls, device details |
  | `system` | started, stopped, pruned, entries dropped, a job failing |

  Every entry also carries the actor (account id, name, role, and whether it came
  in by session, API key by its public id, or anonymously), the client address
  (through the same proxy-trust rules as the rate limiter) and the user agent.
  `request`, `error`, `auth` and `admin` entries carry the `request_id` too.
- **`ui.at` (LOG-5, LOG-12).** A `ui` entry's time is the server's; the browser's
  own clock is kept beside it as `ui.at`, so a page cannot backdate what it
  reports.
- **Why the log is files, not database records (LOG-2).** A log is append-only,
  grows all day and is read a day at a time; as database records it would make
  retention a scan and a decrypt of every record, and double the database file,
  for something that is never joined against app data. With `encrypt_at_rest`
  each line is sealed with the server's key, so the logs directory is as
  unreadable as the database without `secret.key`. The reader takes either form
  line by line, so flipping the setting never strands old days.
- **Why a slow disk cannot slow a request (LOG-4).** A slow disk can lose log
  lines; it can never slow a request. The writer, the readers and the pruner
  share one lock, so a file is never compressed or deleted mid-write. A caller of
  the logger never waits.
- **Why only the owner reads the log (LOG-13).** The log holds everyone's
  addresses and activity, including the other admins', which is the reason they
  cannot read it, and a key is a credential that lives in files. Another admin or
  any API key gets the 404 an unknown route gets, and so does the signed out.
  `manage logs` reads the same files from a shell; they are append-only, so that
  is safe with the server running.
- **Names for addresses (LOG-19).** They are notes about people, which is why who
  may see them follows who may read the log (LOG-13, INST-29). They are stored in
  the database and added as the log is read, so the files never hold them and
  renaming one renames its past. The most specific wins.
- **Why the log stream carries a nudge (LIVE-6).** Sending entries would need a
  second filter, decryption and paging path over the same files, so the page runs
  its ordinary refresh. The nudge is limited to one a second because a quiet
  server flushes after every entry, and an idle server sends nothing but pings.
  The route is under `/api/owner/logs`, which the request log skips, so a stream
  cannot feed itself.
- **A stream is not a normal request (LIVE-3 to LIVE-5).** Middleware runs once,
  at connect. The check runs on every heartbeat and ends the stream when it says
  no, so a revoked session stops within 15 seconds; it runs after the request has
  ended, so it works from what was copied at connect and never from the request.
  A stream never finishes by itself, so closing the hub has to end it on
  shutdown: forget that and every open page costs the whole drain timeout. The
  writer of a stream is its own task, where a failure must be caught rather than
  end the process.
- **Why a nudge, not data (LIVE-2, LIVE-8).** On the wire a change is
  `event: change` with `data: orders`, and nothing else. The page reads the list
  again through the route it always uses, so access checks, paging, search and
  decryption stay in one place, and a lost nudge costs nothing. That is also why
  a nudge can go to every page in the scope: it says no more than "look again".
  The route behind the topic still decides what each person may read. Each
  client's queue holds 16 events and drops the rest, so an event that must arrive
  needs another way to be caught up; a client that lost one gets a `changed` once
  its queue empties, so it looks again at everything.
- **Topics (LIVE-8).** A topic is a fixed word chosen in code, never an id or a
  name, because it goes to everyone in the scope who watches it. To make one row
  live rather than the whole list, the list is still the unit: re-reading a page
  of rows is cheap, and the screen keeps what it shows consistent. A change is
  told after it is saved, never blocks, and a topic that does not match the
  pattern is logged and dropped.
- **What live updates are not for (LIVE-8).** Something that must arrive (a
  message, a payment): the page reads its state, it is never handed it. Or two
  people editing the same record at once: live screens show the last save, they
  do not merge, so check a version or an `updated_at` on save if that matters.
- **Browser constraints on streams (LIVE-8).** `EventSource` cannot send an
  `Authorization` header, so a stream is for browser sessions, and a script
  holding a key asks the route it cares about instead. On HTTP/1.1 a browser
  allows about six connections per server, so a page keeps one stream for all its
  topics and closes it when its screen is not showing (`10-frontend.md`).
- **Why maintenance has no `off` (MAINT-1).** The normal value is `none` rather
  than `off` because YAML 1.1 readers take a bare `off` as false.
- **Why the open list is what it is (MAINT-2, MAINT-4).** That list is what lets
  the owner get back to the switch, so an owner who has signed out comes in
  through a login link (`scripts/login.sh`). `/api/me` reports the mode and the
  app shows a banner, so the owner cannot leave it on by accident. The owner's
  API keys are refused like anyone's, as on every owner route. `/mcp` is shut in
  both modes because one POST there can be a read or a write.
- **What to tell the user about maintenance (MAINT-3).** `read_only` trusts GET
  routes not to write: a route that changes something on a GET will keep doing
  so, and bookkeeping such as a session's last-seen time carries on. A one-time
  login link opened during `full` is spent: a person who is not the owner lands
  on the maintenance page and needs a new link afterwards. Background jobs and
  webhooks keep running, and `manage` is not affected.
- **`/api/health` and `/api/ready` answer different questions (MON-1, MON-2).**
  Health is what the container's healthcheck reads, and a failure gets the
  container restarted, so it touches nothing: a slow query must not turn into an
  outage. Ready is for a load balancer or a person deciding whether to send
  traffic. It checks that the database answers, is at this build's schema
  version, and can be read with this key, which reading the owner record proves.
  It says nothing more because it is public, and gives up after two seconds.
  Callers share one probe, so a slow database does not get a pile of reads on top
  and a stuck disk costs one probe however often it is polled.
- **Request ids (LOG-9, MON-5).** One sent by the caller is ignored: it would let
  anyone choose what appears in the log. A 5xx puts the id in the body and the
  page shows it, so what someone reads out goes straight into the Logs search.
  With logs off, the same id is on the `[error]` line on stdout. That only helps
  if the line says what went wrong, so every 5xx carries its real cause to the
  log and never to the client.
- **Metrics (MON-3, MON-4).** Without the feature, or without `auth.api_keys`,
  `/metrics` is 404; signed out it is 401, and a browser session or a
  user-scoped key gets 403. The prefix is the same for every app, so one
  dashboard fits them all; tell them apart by the scrape's job label. Nothing is
  labelled by path, because a path has as many values as anyone cares to
  request, and a scraper keeps a series for each forever: keep that rule for any
  metric you add. The counters live in memory and restart from zero with the
  process, which Prometheus expects. They sit outside the rate limiter, so a
  refused flood shows in them though it never reaches the log. A live stream
  leaves the in-flight gauge as soon as it turns out to be one and is left out of
  the histogram, since how long someone watches says nothing about the server.
- **Why the stop order ends with the logger (JOB-9).** The streams close first
  because an open one would otherwise cost the whole drain on every stop, and the
  logger closes last so the `server stopped` entry and everything queued before
  it reach the disk. The steps add up to more than a container runtime's default
  stop timeout, hence `--stop-timeout 20` in `docker/run.sh` and 20 seconds
  before `scripts/lib.sh` sends SIGKILL. A job cut off by the exit leaves only
  its temporary file, which a later run clears.
- **Why a backup restore renames and never deletes (BAK-10).** What was there is
  still on disk if the restore was a mistake.
- **Backups and the key (BAK-6).** `secret.key` stays out unless asked for,
  because a backup that carries its key can be read by anyone who gets the file. A
  backup without it is unreadable without the key, so keep a copy of `secret.key`
  somewhere safe, apart from the backups; the manifest records the key's
  fingerprint and the command prints it. Where `secret.key` sits beside the
  database (`~/.config/<slug>/`), a plain copy of that folder carries the key.
  Say this explicitly when setting backups up; it is the kind of thing discovered
  at the worst possible time.
- **What a backup holds (BAK-2).** The activity log is left out: it can be far
  larger than everything else, and losing it loses history, not data. The
  database is in, and it holds each live session's sign-in address and browser,
  so a backup says who was signed in from where: treat backups as personal data
  for as long as they are kept, whatever the log retention says. Backups hold
  every file in full, so think about `backups.keep` before raising the file
  limits. Scheduled backups sit on the same disk as the data, so copy them
  somewhere else as well; the Jobs screen shows how the last one went.
- **Private webhook targets (HOOK-12).** Leave the switch off unless whoever is the
  owner should have that reach: with it on, the Webhooks screen can call anything
  this server can, and turning it off again stops an endpoint that relied on it.
- **The container's outbound network.** The container can reach the network, and
  webhooks are the one thing in the template that uses it. Nothing else limits
  where it can go, so if it should only reach a few addresses, enforce that on the
  host or a firewall too.
- **The metrics key (MON-3).** There is no read-only key, so whatever scrapes
  `/metrics` holds admin-level access: it can do what an admin key can, short of
  creating credentials. Make a key just for it, keep it where the scraper's other
  secrets are, give it an expiry, and rotate it.
