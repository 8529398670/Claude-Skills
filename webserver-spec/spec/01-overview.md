# 01. Overview

## Purpose

A small, security-hardened web server whose only jobs are proving who is
signed in, storing data, and serving the static HTML/JS/CSS that *is* the
application. It ships as a hardened container and (Go) as one portable binary.
Everything an operator configures is in one `config/config.yaml`.

## Rules

- **OVR-1** There MUST be no open signup. Every account starts from a login
  link minted by an admin (or first-run bootstrap), from an invite link, or
  from the CLI.
- **OVR-2** The server MUST stay thin: auth, storage, file serving, and the
  generic subsystems in this spec. App logic and rendering SHOULD live in the
  browser (`static/js/`). There MUST be no server-side templating of pages;
  the one page is `static/index.html`.
- **OVR-3** There MUST be no frontend build step: plain browser JS and CSS,
  third-party libraries vendored into `static/vendor/`, never loaded from a CDN
  at runtime.
- **OVR-4** Every user-facing string MUST come from `config/language.yaml`.
- **OVR-5** Nothing MUST read environment variables for configuration: not
  the server, not the scripts, not the container. `config/config.yaml` is the
  only input, plus `config/secret.key` for the one secret.
- **OVR-6** All state MUST live under the app dir (`~/.config/<slug>/` by
  default, `server.app_dir` to move it, `/app/data` in the container). Nothing
  is written relative to the working directory.
- **OVR-7** Roles are ordered `viewer` < `user` < `admin` < `instance_admin`
  (`14-instances.md`). The same roles apply to accounts and API keys. A viewer MUST be refused (403 `view_only`)
  for every request other than reads, signing out and ending its own sessions;
  one guard in front of every route does this, so app routes are covered too.
- **OVR-8** The first admin ever created is the **owner**. The owner lives in
  `control.db` above every instance and moves only from a shell. Rules:
  `03-auth.md` and `14-instances.md`.
- **OVR-8a** One server hosts one or more **instances**, each a closed world of
  accounts and data that cannot see the others (`14-instances.md`). Instances
  are always on; with one instance the server looks as it did before.
- **OVR-9** Nothing is meant for search engines: `/robots.txt` disallows all
  and every response carries `X-Robots-Tag: noindex, nofollow` (the `/docs/api` and `/docs/mcp` pages send `noindex` alone; both are still excluded by robots.txt).
- **OVR-10** A feature that is part of the project but switched off MUST
  answer 404 on its routes and hide its screens, and MUST keep its stored data
  so switching it back on restores everything.

## Features

A project is scaffolded with a set of features. A feature not chosen is **cut
out**: no code, no routes, no screens, no config keys. Code belonging to a
feature is fenced in the templates with `feature:<name>` markers
(`// >>> feature:x` ... `// <<< feature:x` blocks, or `// feature:x` on one line;
`#` in Python, YAML and shell; `<!-- -->` in HTML).

### Switchable features (part of every project by default, each with a config switch)

| Feature | Switch | Needs | What it adds |
|---|---|---|---|
| `files` | `files.enabled` | | Encrypted chunked uploads, Files screen |
| `api_keys` | `auth.api_keys` | | API keys at the account's role. **Always part of every project** (the portal needs it) |
| `mcp` | `server.mcp` | `api_keys` | `POST /mcp` JSON-RPC for agents |
| `webhooks` | `webhooks.enabled` | | Signed outbound event delivery, Webhooks screen |
| `invite_links` | `auth.invite_links` | | `/join/...` group links, PINs |
| `passwords` | `auth.passwords` (default **false**) | | Optional username + password sign-in |
| `two_factor` | `auth.two_factor` | | TOTP + recovery codes on every browser sign-in |
| `metrics` | `metrics.enabled` (default **false**) | `api_keys` | `/metrics` Prometheus text for an admin key |
| `backups` | `backups.enabled` (default **false**) | | Scheduled backups (manual backup/restore is core) |

### Pieces (no switch; present unless cut with `--without`)

`logs` (activity log, owner's Logs screen), `sessions` (devices list),
`jobs` (Jobs screen), `maintenance`, `settings` (owner's Settings screen),
`appearance` (themes), `shortcuts`, `openapi` (`/api/api.json`, docs pages),
`about` (About screen).

### Core (always present)

Users and roles, login links, session cookies, the owner rule, CSRF, rate
limits, error pages, static asset serving, `manage backup` / `manage restore`,
the config loader, the CLI, the scripts, Docker packaging.

## Where each feature is specified

| Feature / piece | Section |
|---|---|
| login links, sessions, owner, invite links, passwords, two_factor | `03-auth.md` |
| api_keys, mcp, portal | `04-api-keys-mcp.md`, `11-ops.md` |
| files | `06-files.md` |
| webhooks, logs, jobs, maintenance, metrics, backups | `08-background.md` |
| settings | `09-config.md` |
| appearance, shortcuts, about | `10-frontend.md` |
| openapi | `05-http.md` |

## Implementation notes

| | Go | Python |
|---|---|---|
| Framework | Fiber v3 | Starlette + uvicorn |
| Storage | bbolt, one file; records sealed while `server.encrypt_at_rest` is on (default) | SQLite, one file; the same switch and default |
| Ships as | container, and a portable binary with the frontend embedded (`go:embed`) | container; runs from the checkout |
| Admin CLI | the same binary, `myapp manage ...`; talks to a running server over the control socket | `python -m app manage ...`; opens the database directly (no control socket) |
| Feature markers | `//` | `#` |

## Why

- No signup, links first: `references/architecture.md` "Auth model: links first".
- Thin server: "Why the server holds so little app logic".
- Everything on by default: SKILL.md "Step 1b" (ProjectPortal can only manage
  what an app has).
