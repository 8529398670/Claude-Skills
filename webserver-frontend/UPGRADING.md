# Upgrading the shared frontend

Read by the `webserver-upgrade` skill, together with the `UPGRADING.md` of the
app's own skill. Add an entry whenever `template/` changes. The entry format is
at the end of `go-webserver/UPGRADING.md`. Earlier frontend changes are listed
in each skill's own `UPGRADING.md`.

## After cd3768e

**Indentation only, in every HTML, CSS and JavaScript file.** A level is now one tab, shown 5 wide by
`.editorconfig` in the skills repo. Nothing behaves differently. Run
`restyle.py` at the top of that repo on the app's `static/` before merging and it causes no
conflicts.

## After 7e58581

**Screens no longer open with a heading.** The sidebar already names the
screen, so every `<h2 class="view-title">` is gone from `static/index.html`.

- `nav.js` `announce` takes the screen's name from its sidebar link's
  `data-i18n` text: the tab title, the section's `aria-label`, and the focus
  moves to the section. A screen of the app's own needs a sidebar link with a
  `data-i18n` label.
- `style.css`: `.view-title` is removed, and `.view-description` has no negative
  top margin.
- `language.yaml`: `heading` is removed from `account`, `theme`, `files`,
  `about`, `admin`, `invite_links`, `admin_keys`, `logs`, `webhooks`,
  `instances`, `jobs` and `settings`. `shortcuts.heading` stays: it titles the
  `?` list and switches the feature.
- Remove the `<h2 class="view-title">` from the app's own screens too, and any
  language key only it used.
- **Test:** open each screen; no heading above the first card, and the tab
  names the screen.

## After 37994d2

`static/` and `config/language.yaml` moved here from both skills' templates.
Nothing in an app changes: a render before and after the move produces the
same files.
