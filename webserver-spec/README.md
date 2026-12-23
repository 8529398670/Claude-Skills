# Webserver spec

A language-neutral description of the server that the `go-webserver`,
`python-webserver` and `rust-webserver` skills scaffold. All three templates
are implementations of this one spec. Go and Python came first and the spec
was written from them; Rust was written from the spec.

## What it is for

- **Build from scratch.** Hand an agent this folder plus the four contract
  files below, and it can build an equivalent server in any language, without
  the template.
- **Port.** Moving to another language or framework: the spec says what must
  stay true; `spec/12-structure.md` says where each piece lives today.
- **Review.** When a template changes, the spec is what the change is checked
  against. A behavior change updates the spec in the same edit.

It is not a tutorial and not the rationale. The "why" stays in each skill's
`references/*.md`; each spec section links to it instead of repeating it.

## Contract files

Four files are normative alongside the prose. They are generated or maintained
in the templates and are not copied here, so they cannot drift:

| File | What it fixes | Canonical copy |
|---|---|---|
| `config/api.json` | Every HTTP route: method, path, access, request and reply schema, error codes (OpenAPI 3.1) | `go-webserver/assets/template/config/api.json` |
| `config/mcp.json` | Every MCP tool: name, arguments, the route it stands for, destructive or not | `go-webserver/assets/template/config/mcp.json` |
| `config/defaults.yaml` | Every config key, its default, its comment (help text) and its apply mode tag | `go-webserver/assets/template/config/defaults.yaml` |
| `config/language.yaml` | Every user-facing string, keyed by screen | `webserver-frontend/template/config/language.yaml` |

Two more things are shared verbatim rather than specified: `static/` (the
whole frontend, kept once in `webserver-frontend/template/`; a port serves it unchanged, see `spec/10-frontend.md`) and the
scripts' user-visible output where `spec/11-ops.md` quotes it.

A port's storage does not have to read the templates' database files: the
templates already use different engines (bbolt, SQLite, redb). What must match
is behavior on the wire: routes, replies, cookies, headers, config keys.

The Python and Rust templates carry their own copies; where they differ from
Go, the difference is a placeholder, is listed in the relevant section's
Implementation notes, or is a rule Go does not follow yet (`OPEN-QUESTIONS.md`).

## Reading order

1. `SPEC.md`: conventions, glossary, and the index.
2. `spec/01-overview.md`: what the product is, roles, feature switches.
3. The section you need. `spec/03-auth.md` is the model every other section
   follows and the best one to read first.

## What is not settled yet

`OPEN-QUESTIONS.md` lists what a port could not answer from the spec alone,
where the templates disagree with each other or with their docs, and which
rules a template does not follow yet.

## Keeping it true

`tests/test_spec_coverage.py` fails when a route, config key, language group or
MCP tool exists in a template and is not named in the spec. Run it with:

```bash
cd ~/.claude/skills/webserver-spec && python3 -B -m unittest discover -s tests
```

It checks coverage, not correctness. Correctness is kept by updating the spec
in the same change as the template.
