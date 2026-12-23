# Webserver spec: index and conventions

## Conventions

- **MUST / MUST NOT / SHOULD / MAY** are used as in RFC 2119. A MUST is
  something every template does and a port has to do too. A SHOULD is the
  template's choice that a port may change for a stated reason.
- Rules are numbered per section (`AUTH-12`) so reviews and tests can cite them.
  Numbers are never reused; a removed rule keeps its number marked *withdrawn*.
- `<id>.<secret>` means a credential made of two base64url strings joined by
  one `.`; see `spec/07-crypto.md`. Since instances, every issued credential
  is `<scope>.<id>.<secret>` (INST-10); the two-part form is legacy (INST-14).
- Paths use `{name}` for parameters, as in `config/api.json`.
- "Feature `x`" means code that exists only when feature `x` is part of the
  project (see `spec/01-overview.md`). A switched-off feature is different from
  a cut-out one: switched off, the code exists and answers 404; cut out, it does
  not exist at all.
- Durations are written as the config default with its key, for example
  "30 minutes (`auth.login_token_ttl_seconds`)", so a reader knows it can change.

## Section shape

Every section file has the same parts, in this order:

1. **Purpose**: what the subsystem is for, in a few lines.
2. **Rules**: numbered MUST/SHOULD statements. Behavior only; no code.
3. **Wire formats**: exact JSON bodies, cookies, headers, file formats, error
   codes. Where `config/api.json` already fixes a shape, name the schema
   instead of copying it.
4. **State and flows**: stored records involved, state transitions, and the
   order of checks inside a transaction.
5. **Implementation notes**: a two-column table, Go | Python, for every place
   the templates differ, and where the code lives in each. Where the Rust
   template is worth a note it is in `spec/12-structure.md`, and what it leaves
   out is in `rust-webserver/references/deviations.md`.
6. **Why**: one or two lines per non-obvious rule, linking to the skill's
   `references/` section that argues it.

## Glossary

| Term | Meaning |
|---|---|
| owner | The container's one owner, living in `control.db` (`14-instances.md`). Inside an instance the owner acts as the owner seat. |
| instance | One closed world of accounts and data with its own `app.db`, named by an `iid`. |
| `iid` | An instance id: 10 random base64url characters. |
| scope | What a credential belongs to: an `iid`, or `c` for control. |
| owner seat | The owner's user record inside one instance (`kind: "owner"`); it has no credentials of its own. |
| control | `control.db` and the routes that act on it: the owner's own world. |
| role | `viewer` < `user` < `admin` < `instance_admin`. Carried by accounts and API keys alike. |
| service account | An account that only holds API keys (ProjectPortal's). It can never sign in a browser. |
| login link | `/login/<id>.<secret>`: signs in one existing account. |
| invite link | `/join/<id>.<secret>`: lets a group create `user` accounts. |
| session | Server-side record named by the session cookie. |
| challenge | A five-minute record standing in for a session while a 2FA code is awaited. |
| app dir | The state directory, `~/.config/<slug>/` by default, `/app/data` in the container. |
| sealed | Encrypted with a key derived from `config/secret.key` (see crypto). |
| key-born | A session or link that an API key made; it dies with that key. |
| live | Of a link: unused, or reusable with uses left, and unexpired. |

## Index

| File | Covers |
|---|---|
| `spec/01-overview.md` | Product, roles, features and their switches, what is core |
| `spec/02-data-model.md` | Every stored record, ids, soft delete, migrations, encryption at rest |
| `spec/03-auth.md` | Login links, invite links and PINs, passwords, 2FA, sessions, owner rules, account lifecycle |
| `spec/04-api-keys-mcp.md` | API keys, role ceilings, key-born credentials, the portal account, MCP |
| `spec/05-http.md` | Routing, middleware order, CSRF, rate limits, errors, paging, bulk routes, headers |
| `spec/06-files.md` | Chunked encrypted uploads, access, storage, cleanup |
| `spec/07-crypto.md` | Primitives, parameters, key derivation, sealing, key rotation |
| `spec/08-background.md` | Jobs, webhooks, activity log, live updates, maintenance, monitoring, backups |
| `spec/09-config.md` | config.yaml, defaults.yaml, apply modes, live reload, state directory |
| `spec/10-frontend.md` | Screens, navigation, themes, language.yaml, shortcuts, undo, asset freshness |
| `spec/11-ops.md` | scripts/, docker/, the CLI and control socket, portable build, portal contract |
| `spec/12-structure.md` | Module map: neutral, Go, Python, Rust; where a new feature goes |
| `spec/13-conformance.md` | Shared test vectors and what each test suite proves |
| `spec/14-instances.md` | Instances: one database per instance, scope from the credential, the owner above them, `instance_admin`, the move from one database |
