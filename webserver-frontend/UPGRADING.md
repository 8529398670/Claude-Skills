# Upgrading the shared frontend

Read by the `webserver-upgrade` skill, together with the `UPGRADING.md` of the
app's own skill. Add an entry whenever `template/` changes. The entry format is
at the end of `go-webserver/UPGRADING.md`. Earlier frontend changes are listed
in each skill's own `UPGRADING.md`.

## After 37994d2

`static/` and `config/language.yaml` moved here from both skills' templates.
Nothing in an app changes: a render before and after the move produces the
same files.
