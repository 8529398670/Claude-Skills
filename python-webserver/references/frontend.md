# Frontend reference

The rules for the frontend (one `index.html`, plain scripts, no build step,
`language.yaml` for every word, themes, undo, shortcuts, always-fresh assets)
are in `../../webserver-spec/spec/10-frontend.md`, rules UI-1 to UI-65; how to
build screens that keep them is `../../webserver-spec/guides/frontend.md`. This
file keeps what is particular to the Python template: where things live, which
helpers to call, and how to build a new screen on them. `static/` and
`language.yaml` are one copy in `../../webserver-frontend/template/`, shared
with the Go template, so the JS names here are the same there.

## Hard rules

The six hard rules every screen, card and dialog follows are UI-55 (with UI-8
for paths, UI-26 for tables, UI-38 for row colors). A screen that breaks one
is not done. The rules in full, with their reasons and examples, are in
`../../webserver-spec/guides/frontend.md`, "Hard rules".

`app/tests/test_frontend_rules.py` fails on a `max-width` query without
`phone-only`, a `grid-template-columns` outside the components UI-55 allows, a
table not right inside a `.table-responsive`, a screen without a `data-path`,
and a `#hash` route or a `?query` on a page URL. How much room a table gets and
which icons are used are judgement calls, so those are checked by eye, at 375,
1440 and 1920 px, as is whether a bar's controls share one height and one
centre line.

## No build step, ever

UI-1 and UI-46. Files in `static/` are served exactly as they sit on disk;
`app/core/static_files.py` sends text assets with `private, no-cache` and an ETag, so an
edit is live on the next load. While the app is being worked on (or wherever
`server.live_reload` says), `live.js` shows a change without even a refresh
(UI-45).

In full: `../../webserver-spec/guides/frontend.md`, "No build step, ever" (why there is none and what it costs).

## Adding a third-party library

Download it once and serve it yourself:

```bash
misc/vendor.sh https://cdnjs.cloudflare.com/ajax/libs/htmx.org/2.0.4/htmx.min.js
```

Then `<script src="/vendor/htmx.min.js"></script>`. Commit the file: it is part
of the app, not a build artifact, and it ships in the Docker image with the rest
of `static/`.

Do not reference a CDN directly: `app/core/middleware.py` sets
`script-src 'self'` (UI-52), so a cross-origin `<script src>` is refused by the browser. The
vendored set and versions are UI-54.

In full: `../../webserver-spec/guides/frontend.md`, "Adding a third-party library" (why a CDN is refused).

## The language.yaml contract

Every user-facing string lives in `config/language.yaml` (UI-29 to UI-35, OVR-4);
none are hardcoded in HTML or JS. A `language.yaml` in the app directory
(`/app/data/` in the container) overrides the bundled one (`server.language_file`,
`09-config.md`). `static/js/i18n.js` fetches `/api/language`
once and stamps the values in:

```html
<h3 class="card-title" data-i18n="admin.create_heading"></h3>
<input data-i18n-attr="placeholder:admin.new_name_placeholder" />
```

Adding a screen means adding its keys to `language.yaml` in the same commit.
A `data-i18n` key with no entry renders as a hidden element, which looks
exactly like a missing feature.

In full: `../../webserver-spec/guides/frontend.md`, "The language.yaml contract" (the two rules, the one-way hiding, nothing sensitive in the file).

## Which static/ is served

At startup the server serves `server.static_dir` (default `./static` beside
`config.yaml`) if that directory exists, and the `static/` that ships beside
the `app/` package otherwise, logging which it chose:

```
[assets] static=/srv/app/static (server.static_dir) language=/srv/app/language.yaml
```

In a source checkout those are the same directory, so editing files behaves
exactly as described above -- edit, refresh, done. The Docker image copies
`static/` in, so anything you add there ships; a new asset directory placed
*outside* `static/` would need its own `COPY` line in the Dockerfile and is
not served by the catch-all -- putting it under `static/` is simpler.

## JS file conventions

Plain scripts, loaded in dependency order, each adding one global. The list of
files and what each does is "Script inventory" in
`../../webserver-spec/spec/10-frontend.md` (UI-20).

**Give each new screen its own file with its own `init()`**, included from
that page's HTML. Do not keep appending to `app.js` -- the whole layout exists
to avoid a monolith, and the frontend is the easiest place to accidentally
build one.

`keys.js` is the worked example: it owns its own screen, its own tables, and its
own refresh, and `app.js` knows it exists in exactly one line
(`Keys.init( me )`). Copy that shape rather than the alternative.

Anything talking to the server goes through `api.js` (UI-21): `Api.post`
attaches the CSRF token automatically, so a new endpoint cannot forget it.

### Never build HTML from strings containing user data

UI-22. Build elements with `Dom.el` and `text:`, which sets `textContent`:

```js
Dom.el( "td" , { text: user.display_name } )
```

There is deliberately no escaping helper in `dom.js` -- the safe path should
be the only path.

In full: `../../webserver-spec/guides/frontend.md`, "Never build HTML from strings containing user data".

## Bootstrap

Bootstrap 5 and Bootstrap Icons are vendored like any other library
(UI-54); `static/vendor/README.md` lists the files and versions. To upgrade,
delete the old files from `static/vendor/` and re-run `misc/vendor.sh` for the
new version (the commands are in the vendor README).

`[hidden] { display: none !important; }` after Bootstrap's CSS is in `style.css`
(UI-55, 6); keep it. `app-icon-button` is a `style.css` class for a bare icon.

In full: `../../webserver-spec/guides/frontend.md`, "Bootstrap" (what to know when mixing it with this frontend's rules: icons beside labels, buttons, the 44 px floor, badges inside buttons).

## The shell every page shares

The shell, screens, sidebar, roles and navigation are UI-2 to UI-14. Names to
know in the template:

- The menu button folds the sidebar with `Nav.toggleSidebar`, which sets a
  `sidebar-collapsed` class on `<html>` and keeps it in `localStorage` (UI-13).
- Old `#hash` links are swapped for their path on load by `Nav.adoptHash` and
  `Nav.moved` (UI-10). `Nav.init()` is called last in `App.renderSignedIn`
  (UI-4). Admin-only links go inside `#sidebar-admin`, whose heading
  disappears when it has nothing left.
- The sidebar's second line (`#sidebar-user`) is `App.labelAccount` (UI-7);
  `#app-nav` on the right of the navbar is left for the app's own top-level
  links.
- `Dom.toast( I18n.get( "ui.saved" ) , "ok" )` shows the toast (`#toast`,
  UI-24); `Dom.copy( element )` toasts `ui.copied` itself. Page-level errors go
  in `#error-banner` at the top of `<main>`. `Dom.badge( text , "success" )` is
  a status cell.
- A folding card is `<details class="card card-collapse">` (see `sessions.js`).

In full: `../../webserver-spec/guides/frontend.md`, "The shell every page shares" (screen anatomy, one card per job, folding cards, cards with their own path).

### Desktop layout

The layout rule is UI-55 (3): a table takes the most room on its screen and
sits in a `.table-responsive` (UI-26). `style.css` supplies the width tiers
`view-narrow`, `view-wide` and `view-full`, and `aside-sticky`; a screen uses
them with Bootstrap's `.row` and `.col-*` rather than writing its own widths or
grids. The Logs calendar is the worked example of a
control that picks a table's rows living in a popup (`#logs-date-button`, a
Bootstrap dropdown with `autoClose: "outside"`, closed by `Logs.pick`).

In full: `../../webserver-spec/guides/frontend.md`, "Desktop layout" (the layout table, width tiers, main and aside, card grids, the checklist).

### Undo and redo

UI-41 and UI-42. `static/js/undo.js` owns the history and the toast button;
screens only hand it their actions with `Undo.run` or `Undo.record`. The keys
are `static/js/shortcuts.js`'s (an app without `shortcuts` gets the fixed ones
in `Undo.onKey`). Out of the box it covers theme picks, folding the sidebar,
renaming the account, deleting an API key, invite link, webhook or file, and
saving Settings. `Undo.record` examples: `App.onRename`, `Keys.deleteButton`;
a server-backed undo with `expect`: `App.applyRename`. A form that has saved
calls `Undo.saved( form )`; `Undo.replaying` is set while a step runs;
`Undo.canUndo()` and `canRedo()` are there for toolbar buttons. Labels and the
toast prefixes are the `undo:` block in `language.yaml`: every new undoable
action adds its label there.

In full: `../../webserver-spec/guides/frontend.md`, "Undo and redo" (every option, merging, server-backed undo, what is never undoable).

### Activity tracking and the Logs screen

UI-28 and `08-background.md` (the activity log). `Track.init( me )` runs for
every signed-in user when `me.logs_enabled`; the hooks are `Nav.render`
(`nav`), `Undo.step` (`undo`/`redo`) and `Api.request` (`fetch_fail`). A new
event is `Track.event( "click" , { target , detail } )` with names and ids
only, never a value. `data-no-track` marks a part of the page that is not
tracked.

`logs.js` is the screen (`Logs.init( me )` returns at once unless `me.is_owner`,
or `me.account_role` is `instance_admin` and `me.scope` is not `c`). The month
calendar is `renderCalendar`; its toggle is `#logs-date-button`; kind buttons
update in place with `Logs.paintKinds`, and live updates are added with
`Logs.liveRead`. Live is an `EventSource` on `Api.logStreamPath()`, refreshing
at most once per `liveMs` (LIVE-6). Its text is the `logs:` block in
`language.yaml`.

In full: `../../webserver-spec/guides/frontend.md`, "Activity tracking and the Logs screen".

### The Jobs screen

`jobs.js`, owner only (JOB-5, JOB-6). A job an app adds appears with no frontend
change; give one a friendlier name with `jobs.job_<name>` in `language.yaml`,
dashes as underscores. The list is live through `Changes.watch( "jobs" , ... )`.

In full: `../../webserver-spec/guides/frontend.md`, "The Jobs screen".

### Live screens (changes.js)

`Changes.watch( topic , { screen , refresh , hold } )` (the server half is
LIVE-8). `Changes.init()` runs in `app.js` before the screens' own `init`, and
the stream opens once they have all called `watch`.

In full: `../../webserver-spec/guides/frontend.md`, "Live screens (changes.js)".

### The Files screen

`files.js` (`06-files.md`, FILE-1 onward). `Api.request` takes `raw` and
`headers` for the upload chunks: the one body that is not JSON. See
[File uploads](architecture.md#file-uploads).

In full: `../../webserver-spec/guides/frontend.md`, "The Files screen".

### The Webhooks screen

`webhooks.js`, owner only. See [Webhooks](architecture.md#webhooks).

In full: `../../webserver-spec/guides/frontend.md`, "The Webhooks screen".

### Long lists

UI-25. `Pager.load( tableId , field , fetchPage , renderRow )` answers the page,
or `null` if the call failed; `Pager.sortable( tableId , refresh )`,
`Pager.params( tableId )`, `Pager.search( tableId , inputId , refresh )`,
`Pager.filter`, `Pager.label( table )`, `Pager.reset( table )`, `Pager.empty`
and `Dom.typed( input , run )` are the helpers; the route calls `match_rows`
with the fields to look in. Use `Pager` for any new list: a plain `forEach`
would quietly stop at the first page. See [Paging lists](architecture.md#paging-lists).

In full: `../../webserver-spec/guides/frontend.md`, "Long lists" (sorting, searching, the empty row).

### Where you're signed in

`sessions.js` draws the devices table on the Account screen (sessions and
devices: `03-auth.md`).

In full: `../../webserver-spec/guides/frontend.md`, "Where you're signed in".

### Error references

UI-21: `Api.request` turns `request_id` into the message with
`errors.reference`, so every screen shows it through `App.showError` with no
extra code. The banner stays up 12 seconds.

In full: `../../webserver-spec/guides/frontend.md`, "Error references".

### The Settings screen

CFG-37 in `09-config.md`. `settings.js`: `Settings.init( me )`
returns at once unless `me.is_owner`; the save is recorded in `Undo` as a
server-backed step. Its text is the `settings:` block in `language.yaml`.

In full: `../../webserver-spec/guides/frontend.md`, "The Settings screen".

### The Instances screen

UI-5, INST-41, INST-22 and INST-26. `instances.js`: `app.js` calls
`Instances.init( me )` for everyone; the screen exists only when `me.is_owner`
and `me.scope === "c"`. As the owner's seat (`me.kind === "owner"`, scope not
`c`) the sidebar gets **Back to Instances** (`#back-to-control`), and Account
leaves out the password, PIN, two-factor and login-link cards
(`App.isSeat( me )` in `password.js`, `pin.js`, `two_factor.js` and
`#my-link-panel`). Open and Back are `Api.enterInstance( iid )` and
`Api.backToControl()`, which ask for the one-use link and `handOff` signs in
with it through `Api.login`; a `{two_factor: true, challenge}` answer goes to
`TwoFactor.ask`. `App.isAdminRole` accepts `instance_admin`; on Users the
buttons follow `App.mayManage( user )` and the role picker offers
`instance_admin` through `App.rolesOffered()`. The notice about legacy
credentials uses `legacy_used_30d`. Its text is the `instances:` group (status
names `status_active`, `status_archived`, `status_offline`, `status_purged`),
plus `nav.instances`, `admin.role_instance_admin` and
`admin.make_instance_admin_confirm`; the three Sign-in switches carry feature
markers.

In full: `../../webserver-spec/guides/frontend.md`, "The Instances screen".

### Themes

UI-36 to UI-40. `static/js/theme.js` is loaded in `<head>` and applies the kept
theme at once. Names to know: `Theme.builtIn` (Default first, then mono, which
takes the app's color from `/js/brand.js`, and the ready-made themes),
`Theme.setMode( theme , mode )`, `Theme.derived( theme )`,
`Theme.colors( theme )` (derived plus the theme's `overrides`),
`Theme.muted( text , ground )`, `Theme.check( theme )` over `Theme.pairs`,
`Theme.variants`, `Theme.buttonChoices`, `buttonDefault`, `buttonHarmony`,
`Theme.buttonStyle( theme )`, `Theme.load( me )`, `Theme.pick( id )`,
`Theme.store( list , id )`, `Theme.withNewBuiltIns( list , seen )`,
`Theme.builtInsSeen()`, `Theme.builtInChanges` and `ThemePalettes`.
`scripts/check_themes.js` holds every built-in to 4.5 in both modes, and the
tests run it. The Appearance screen is `themes_editor.js`
(`ThemeEditor.init( me )`); names of built-in themes come from
`theme.preset_<id>` in `language.yaml` until a list is saved.

In full: `../../webserver-spec/guides/frontend.md`, "Themes" (the theme object, derived colors, button styling, server-side lists, new built-ins, the Appearance screen).

### Nothing moves under the reader

A press must never make the page jump. It is implemented in `dom.js`
(`Dom.press`, `Dom.steady`, `Dom.swap`, `Dom.hold`, `Dom.reveal`,
`Dom.movedOnPurpose`, `Dom.runway`; UI-23). A dev build (version `dev`) prints
`[steady] <element> moved Npx` in the console whenever `Dom.steady` had to
correct: the warning means something on that screen moves the page, so fix it
at the source.

In full: `../../webserver-spec/guides/frontend.md`, "Nothing moves under the reader".

## What every screen gets

These live in `dom.js`, `api.js` and `nav.js` (UI-21, UI-23, UI-24): a new
screen has them by using them, not by writing them again. Names to know:
`Dom.onSubmit`, `Dom.onPress`, `Dom.busy`, `Dom.confirm`, `Dom.fieldError` and
`Dom.clearFieldError`, `App.showFieldError( code , { code: inputId } )`,
`Dom.rowActions`, `Dom.editable`, `Dom.form`, `Dom.when`, `Dom.download`,
`Dom.revealable`, `Qr.toggle` and `Qr.hide`, `Fresh.heard`, `Fresh.holdWhile`,
`Fresh.swap`, `Fresh.notice`, `Nav.announce`. Editing something after it is
made is a POST verb route (`/api/keys/:id/rename`), never PUT or PATCH, which
the spec test would not see; declare it with `@route("POST /api/...", ...)`
(its docs come from its types), and an `expect` so its undo can answer 409, as
`RenameUser` does. Files and Settings each add a
`beforeunload` while there is work to lose, and the same test to
`Fresh.holdWhile`.

In full: `../../webserver-spec/guides/frontend.md`, "What every screen gets" (each helper, session and network behavior, leaving a screen).

## CSS structure

`static/css/style.css` loads after Bootstrap and holds only what Bootstrap
does not (UI-55, 1). Shape, depth, space and motion are tokens too: see
[ui.md](ui.md#tokens-no-one-off-values). Colors are the `--app-*` tokens at the
top of `style.css`; change a token, not a rule. Bootstrap's own color-mode
script is deliberately not included (UI-54).

In full: `../../webserver-spec/guides/frontend.md`, "CSS structure".

## Sign-in screens

`password.js` holds the password form on the signed-out page and the Password
card on Account; `two_factor.js` holds the code step and the Two-factor card.
Any sign-in call can answer `{two_factor: true, challenge}`; hand that to
`TwoFactor.ask( challenge )`. A password never goes into a request: only
`Password.digest()`'s result does (AUTH-40). Signing in to an instance
(`/i/<iid>`, the `instance_hint` cookie) is INST-18 and INST-19.

In full: `../../webserver-spec/guides/frontend.md`, "Sign-in screens" (including signing in to an instance).
