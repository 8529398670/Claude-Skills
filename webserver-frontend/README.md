# webserver-frontend

The browser side that every webserver skill shares: `template/static/` (the
page, its scripts, styles and vendored libraries) and
`template/config/language.yaml` (every user-facing string). It is not a skill
and has no SKILL.md.

`go-webserver/scripts/scaffold.py` and `python-webserver/scripts/scaffold.py`
copy the skill's own `assets/template/` into the new project, then copy
`template/` here on top of it. Every app therefore gets its own full copy, and
feature markers in these files are cut by the skill's `prune.py` as before.
Nothing in an app refers back to this folder.

The server code that serves these files is in each skill's template. What the
frontend must do is in `../webserver-spec/spec/10-frontend.md`, and how each
skill builds on it in its own `references/frontend.md`.

## Changing it

- Edit the files here, never a copy inside a skill. Neither template has a
  `static/` or `config/language.yaml` of its own, and
  `webserver-spec/tests/test_spec_coverage.py` fails if one comes back.
- A change here reaches apps of both skills through `webserver-upgrade`, which
  counts it as a template change for either.
- Add an entry to `UPGRADING.md` in this folder, in the format at the end of
  either skill's `UPGRADING.md`. Entries made before the move are in the
  skills' own files.
- A change that needs server code in both skills (a new route a screen calls)
  also gets an entry in each skill's `UPGRADING.md`, with its own marks.
