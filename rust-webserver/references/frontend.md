# Frontend reference

The rules for the frontend (one `index.html`, plain scripts, no build step,
`language.yaml` for every word, themes, undo, shortcuts, always-fresh assets)
are in `../../webserver-spec/spec/10-frontend.md`, rules UI-1 onwards. How to
build screens that keep them is `../../webserver-spec/guides/frontend.md`.
`static/` and `config/language.yaml` are one copy in
`../../webserver-frontend/template/`, shared by every webserver skill, so the
script names, helpers and screens are the same here as there. This file keeps
what is particular to the Rust template: how the files are served, and where a
new screen's server half goes.

## Where the files come from

The scaffolder copies `static/` and `config/language.yaml` from
`../../webserver-frontend/template/` into every project. The template under
`assets/template/` has no `static/` of its own. Edit the
frontend in `webserver-frontend`, never in a copy inside a skill. In an app,
the files are the app's own.

## Which static/ is served

`src/assets.rs` serves `server.static_dir` (default `./static`, beside
`config.yaml`) when that folder exists, and the copy compiled into the binary
with `include_dir!` when it does not. A binary from `scripts/build.sh` and the
container image have no `static/` on disk, so they serve what was compiled in.

- Text assets (HTML, JS, CSS and the like) are read on every request and sent
  with `Cache-Control: private, no-cache`, a weak ETag and gzip, so an edit is
  live on the next load (UI-46). Everything else gets seven days.
- A page that has its own route (`/login/<credential>`, `/join/<credential>`,
  `/view/<credential>`, and each `data-path` that `index.html` declares) is
  `index.html`, read each time (UI-49, HTTP-25). Opening one spends nothing: a
  link preview may be what opens it.
- A missing `.js` or `.css` answers with a short text that reads clearly in
  the console. Any other missing path is a 404.
- A path is served only when it stays inside the folder once symlinks are
  followed.
- `/robots.txt` has a default when the frontend has none (UI-51).

Edit, reload, done: there is no build step (UI-1). While the app is being
worked on, `server.live_reload` (`auto` by default) makes `live.js` show a
change without a refresh (UI-45). The server half is
`src/routes/live_reload.rs`.

## language.yaml

Every user-facing string lives in `config/language.yaml` (UI-29 to UI-35,
OVR-4). `src/language.rs` reads it once at start. The first file that exists
of these is used (CFG-51); with none on disk, the copy compiled in is:

1. `server.language_file`, when it is set;
2. `<app_dir>/language.yaml` (`/app/data/language.yaml` in the container);
3. `language.yaml` beside `config.yaml`.

A new screen adds its keys to `language.yaml` in the same change. The page
fetches `/api/language` once and stamps the values in (`data-i18n`).

## Adding a third-party library

```bash
misc/vendor.sh https://cdnjs.cloudflare.com/ajax/libs/htmx.org/2.0.4/htmx.min.js
```

It writes `static/vendor/<file>` and prints the size and the SHA-256, and it
refuses to overwrite a file. Then `<script src="/vendor/htmx.min.js"></script>`.
Commit the file. Do not link a CDN: `src/http/headers.rs` sends
`script-src 'self'` (UI-52), so the browser refuses a cross-origin script.

## A new screen: the server half

The page and its scripts are the frontend's. What a screen needs from the
server is a route (`architecture.md`, "A route"), and when its data changes
under the reader, a live topic:

```rust
c.app.changes.publish(&scope.id, "notes");
```

and on the page `Changes.watch( "notes" , { ... } )`. A topic matches
`^[a-z][a-z0-9_]{0,39}$`, and a stream has 1 to 32 of them
(`GET /api/changes`). The Jobs screen publishes `jobs` this way.

A list route takes `Page` from `src/routes/paging.rs` and the page uses
`Pager`, so a long list is paged and sortable (UI-25). A job an app adds
appears on the Jobs screen with no frontend change; a friendlier name goes in
`language.yaml` as `jobs.job_<name>`, with dashes as underscores.

An editable thing is a `POST` verb route, such as `POST /api/notes/{id}/rename`,
never `PUT` or `PATCH`.

## Brand and themes

`/js/brand.js` and the icons come from `src/brand.rs`, from `app.accent`,
`app.initials`, `app.look` and `app.name`. `static/js/theme.js` takes the
app's colour from it. `ui.md` has the details.

`scripts/check_themes.js` holds every built-in theme to a readable contrast.
Run it with `node scripts/check_themes.js`. The Rust tests do not run it.

## Checking the hard rules

The rules every screen follows are UI-55, with UI-8 (paths), UI-26 (tables)
and UI-38 (row colours); the reasons are in
`../../webserver-spec/guides/frontend.md`, "Hard rules". No Rust test checks
them. Look at each new screen at 375, 1440 and 1920 px, and check by eye that
a table sits in a `.table-responsive`, that a `max-width` query has
`phone-only`, that every screen has a `data-path`, and that no route uses a
`#hash` or a `?query`.

The test that serves the shipped frontend is `the_shipped_frontend_serves_its_own_screens`
in `src/assets/tests.rs`. It reads the copy compiled into the binary, so it
checks the project's own `static/`.
