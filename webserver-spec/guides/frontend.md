# Building screens: the shared frontend guide

This guide is shared by the webserver skills (`go-webserver`, `python-webserver` and `rust-webserver`) because the frontend (`static/` and `config/language.yaml`) is one copy, in `../../webserver-frontend/template/`, that both scaffolds copy into the app. The rules are in `../spec/10-frontend.md` (UI-*); this guide is how to build screens that keep them.

Names of source files that differ between the templates (the static server, the brand code, the frontend rule tests, how a route is declared) are in each skill's own `references/frontend.md` and `references/ui.md`, which point back here.

The rules here are what keep the frontend from drifting into a build
pipeline. They are cheap to follow from the start and expensive to retrofit.

## Hard rules

Every screen, card and dialog follows these. They are not style advice: a
screen that breaks one is not done.

1. **Bootstrap for everything it has.** Layout is Bootstrap's grid -- `.row`,
   `.col-*`, `row-cols-*`, `g-*` -- and spacing, flex, display, text and width
   are its utility classes. Components are Bootstrap components. `style.css`
   holds only what Bootstrap has no class for: the color tokens, the shell
   (navbar, sidebar, the `.view` width tiers, `aside-sticky`), touch sizes, and
   the inside of a few components (the log calendar's seven days, the theme
   preview, the stacked phone tables). Never write a layout grid or flex row in
   CSS that a class can say.
2. **Mobile first.** The base is the phone, at 375px, and it is checked first.
   Wider screens only add, through Bootstrap's breakpoint classes
   (`col-lg-6`, `row-cols-xxl-3`, `order-xxl-last`) or `@media (min-width: ...)`.
   No `max-width` media queries for layout. The one allowed is a phone-only
   form of a component that cannot be undone from a breakpoint up (the stacked
   tables), with `phone-only` in the comment right above it.
3. **A table takes the most room on its screen.** Its card spans the whole row
   and the table sits right inside a `.table-responsive`, so a wide one scrolls
   in its own box and never the page. Something beside a table needs a good
   reason that still looks good when you look at it at 1440 and 1920: two or
   three small tables of a few short columns, read together, can sit side by
   side (`row g-3`, each `col-12 col-xl-6`). A form, a filter or a thin tool is
   never that reason; it goes above the table. On a phone every table is the
   full width.
   Rows alternate in the theme's two row colors (`--app-row-odd`,
   `--app-row-even`, set per theme in `theme.js`) on every `.table`; never
   add `.table-striped` or color rows by hand.
4. **Icons are Bootstrap Icons by default:**
   `<i class="bi bi-<name>" aria-hidden="true"></i>`. Another icon (another
   set, an inline SVG) only when Bootstrap Icons has nothing that fits, with a
   one-line comment saying so. Never emoji as icons.
5. **URLs are paths.** Every screen, card and page a person can link to is
   a nested path: `/account`, `/account/two-factor`, `/admin/users`,
   `/signed-out/ended`. Never route by `#hash` (no `href="#screen"`, no
   `hashchange`, no setting `location.hash`) and never put `?key=value` on a
   page's URL to say what it shows. A new screen gets a `data-path` on its
   `<section class="view">` (a card it can open to gets one too) and its
   sidebar link points there; the server reads those paths from `index.html`
   and serves the page for them, so nothing else is registered. `?` belongs
   only to `/api/` calls (`?limit=&offset=`, `?q=`, `?sort=&dir=`), where it
   filters what an API answers; `#` only to the skip link and an in-page
   anchor to a heading (the `/docs/` pages).

The sixth rule of UI-55, that `hidden` beats Bootstrap's `!important` display
utilities and that buttons are sized by Bootstrap's classes and never by hand,
is spelled out under [Bootstrap](#bootstrap).

## No build step, ever

No npm, no bundler, no transpiler, no JSX, no TypeScript compile. Files in
`static/` are served to the browser exactly as they sit on disk.

This is not nostalgia. It means:

- What you debug in the browser is what is on disk -- no source maps, no
  "works in dev, breaks in prod" from a differing build.
- A deploy is a file copy. The server serves text assets with
  `private, no-cache` and an ETag, gzipped per request: the browser re-checks
  every load and downloads only what changed, so an edit is live on the next
  load with no cache-busting machinery. While the app is being worked on
  (or wherever `server.live_reload` says), `live.js` shows a change without
  even a refresh.
- There is no dependency tree to audit, no lockfile to keep current, and no
  build that can break independently of the app.

The cost is real: no npm ecosystem, and you write plain DOM code. For an app
whose server is deliberately thin, that has been a good trade.

## Adding a third-party library

Why a library is downloaded once and served by the app (the commands are in each
skill's `references/frontend.md`, and the vendored set and versions are UI-54):

**Do not reference a CDN directly.** The Content-Security-Policy sets `script-src
'self'` (UI-52), so a cross-origin `<script src>` is refused by the browser. That is
the policy working, not a bug. Self-hosting also means a CDN outage, a DNS
block, or a corporate proxy cannot take the page away, and the version cannot
change under you because someone re-tagged a release.

If a library genuinely cannot be self-hosted, that is a decision to raise with
the user, not to fix by loosening the CSP.

## The language.yaml contract

`i18n.js` stamps every user-facing string from `config/language.yaml` into the page
(UI-29 to UI-35). Two rules make this more than indirection:

1. **Rewording or translating the app is a YAML edit plus a restart.** No
   markup or code changes.
2. **A missing or empty key hides its element.** That is how you switch a
   label, a button, or a whole section off -- set it to `""` and it
   disappears, rather than rendering blank or leaking a raw key name.

Note the asymmetry in `I18n.apply()`: a missing key *hides* an element, but a
present key never *un-hides* one. Elements like the error banner and the admin
panel are shown by `app.js` based on state, and i18n has no business
overruling that. It decides what text says, not what the app reveals.

`language.yaml` is served to anyone, signed in or not, because signed-out
pages need text too. **Never put anything sensitive in it.**

## JS file conventions

The inventory of script files is "Script inventory" in `../spec/10-frontend.md` (UI-20).
These rows say more than its one line each:

| File | Responsibility |
|---|---|
| `themes_editor.js` | The Appearance screen: your themes, and the admin's defaults. See Themes below. |
| `dom.js` | Element helpers, `Dom.copy`, `Dom.toast`, `Dom.onSubmit`, `Dom.confirm`, `Dom.editable`, `Dom.form`, `Dom.fieldError`, `Dom.when`. No app logic. |
| `login_links.js` | How often and how long a login link works: the choices on the create-user form and the New link and Sign in on another device dialogs, and how a link is described. |
| `shortcuts.js` | Every keyboard shortcut, and the Shortcuts screen where each person changes theirs (saved to their account, shown for their OS). `Shortcuts.register` adds an app's own. |
| `mcp.js` | The MCP card on Account: an API key and the setup to paste for Claude Code, Claude Desktop or another client. |
| `sessions.js` | Signed-in devices: your own (a folding card on Account), and an admin's view of an account's. |
| `files.js` | The Files screen: uploads in pieces, with progress, resume and drops. |
| `logs.js` | The owner's Logs screen, and its names for addresses. |
| `settings.js` | The owner's Settings screen: config.yaml as a form, with a filter, jump links and Use default. |
| `live.js` | Where `server.live_reload` is on: swaps a changed stylesheet in place; any other change reloads (dev) or waits for the next screen (stamped). |
| `jobs.js` | The owner's Jobs screen, live through `changes.js`. |

### Never build HTML from strings containing user data

UI-22. Build elements with `Dom.el` and `text:`, which sets `textContent`:

```js
Dom.el( "td" , { text: user.display_name } )
```

A display name containing `<img src=x onerror=...>` then renders as those
literal characters. The same row assembled with `innerHTML` executes it.
There is deliberately no escaping helper in `dom.js` -- the safe path should
be the only path.

## Bootstrap

The UI is [Bootstrap 5](https://getbootstrap.com/docs/5.3/) plus [Bootstrap
Icons](https://icons.getbootstrap.com/), vendored like any other library --
`static/vendor/README.md` lists the files and versions. Use its components
and utility classes (`card`, `btn`, `form-control`, `table`, `alert`, `badge`,
`d-flex`, `gap-2`, `mt-3`, `row`, `col-md-6`, ...) before writing CSS, and an
icon is `<i class="bi bi-<name>" aria-hidden="true"></i>` (see
[Hard rules](#hard-rules)).

What to know when mixing it with this frontend's rules:

- **`data-i18n` replaces an element's text**, icons included. Where an icon
  sits beside a label, the key goes on an inner `<span>`:
  `<a class="nav-link"><i class="bi bi-people"></i><span data-i18n="nav.users"></span></a>`.
- **`hidden` must beat Bootstrap's display utilities.** `.d-flex` and friends
  are `!important`, so `style.css` restates `[hidden] { display: none
  !important; }` after Bootstrap. Keep that rule; the app shows and hides
  whole sections with the attribute.
- **Buttons are sized by Bootstrap, never by hand.** A button is `btn`, a
  variant, and `btn-sm` or `btn-lg` for its size, in the navbar too. Never
  set `height`, `padding`, `font-size` or `line-height` on a `.btn` in
  `style.css`. A row of buttons is `d-flex flex-wrap align-items-center
  gap-2`; an icon and a label are
  `<i class="bi bi-crop" aria-hidden="true"></i> <span data-i18n="..."></span>`
  inside the button; a count is a stock `<span class="badge ...">` beside them.
- **The 44px floor stretches a button without centring it.** `style.css`
  gives every button that is not `btn-sm` a `min-height` of 44px ([CSS
  structure](#css-structure)), but Bootstrap's `.btn` is `inline-block`, so
  its label stays at the top of the taller box. Where that shows (in a bar,
  or beside a shorter control), use `btn-sm`, or add `d-inline-flex
  align-items-center justify-content-center gap-1` to the button: classes,
  not a new rule.
- **`app-icon-button` is for a bare icon.** It sets `font-size: 1.5rem`, so a
  label inside it comes out huge. A link with words on the bar is
  `btn btn-sm btn-link`.
- **Bootstrap lifts a badge inside a button by 1px** (`.btn .badge { top:
  -1px }`). Inside a `d-inline-flex align-items-center` button that leaves the
  count off the line; add `top-0` to the badge.

## The shell every page shares

- **Navbar on top, sidebar on the left, one screen at a time.** The app's
  name in the navbar is the home link. The sidebar is a Bootstrap
  `offcanvas-lg`: a fixed column from the `lg` breakpoint up, a slide-in panel
  on a phone. The menu button (`bi-list`, far left of the navbar) works at
  every width: on a phone it slides the panel in, on a wide screen it
  collapses and expands the column (`Nav.toggleSidebar`, a `sidebar-collapsed`
  class on `<html>`, remembered in `localStorage`). `<main>` takes all the
  space beside the sidebar; each screen decides how much of it to use and is
  centred in it (see [Desktop layout](#desktop-layout)).
- **A screen is a `<section class="view" data-view="name">` in `<main>`
  plus a sidebar link `<a class="nav-link" href="/path" data-nav="name">`.**
  The view is not a card itself. It has no heading of its own, because the
  sidebar already says which screen it is. It holds an optional
  `<p class="view-description">`, and then its
  `<section class="card">`s, each with an `<h3 class="card-title">` -- one
  column, unless what the screen is calls for another layout on a desktop
  ([Desktop layout](#desktop-layout)).
  **One card per job**: a form that makes something and the list it adds to
  are two cards ("Add someone" and "People" on Users), and a set of separate
  settings is one card each (Account: your name, another device, password,
  PIN, two-factor, API keys, where you're signed in, sign out). Each thing
  then has its own edge, and a feature that is off takes its whole card
  with it. A screen that does one thing is one card. Never split one card
  into parts with `<hr>`; make another card instead. A list that most visits
  don't need folds away: `<details class="card card-collapse">` with a
  `<summary class="card-header">` holding the `<h3>`, closed by default,
  and fetched only when opened (see `sessions.js`).
  Something about your own account is a card on Account, not a new screen.
  A card can have a path of its own (`data-path="/account/two-factor"`) and
  `Nav` opens its screen and scrolls to it; old `#hash` links (`#users`,
  `#two-factor`) are swapped for their path on load (`Nav.adoptHash`,
  `Nav.moved`).
  `nav.js` shows the screen whose `data-path` is the URL's path and moves
  between screens with `history.pushState`, so back/forward, reload and a
  pasted link all work. It sends a `nav` event on `window` after each change;
  a screen that refreshes when opened listens for that. The screen's own JS decides whether it
  exists for this user by un-hiding its section; `Nav.init()` (called last in
  `App.renderSignedIn`) offers only the sections that were un-hidden, and a
  path for one that wasn't (or `/`) shows Account and the address bar says
  `/account`. Admin-only links go
  inside `#sidebar-admin`, whose heading disappears when it has nothing left.
- **Your account lives in the sidebar, not a header icon.** The first
  sidebar entry is Account, and its second line (`#sidebar-user`) says who is
  signed in (`App.labelAccount`). `#app-nav` on the right of the navbar is
  left for the app's own top-level links.
- **Signed-out pages have no sidebar.** The signed-out, login-confirm and
  join cards sit in `<main>` on their own.
- **Confirmations are toasts.** `Dom.toast( I18n.get( "ui.saved" ) , "ok" )`
  shows a Bootstrap toast (`#toast`) bottom right for four seconds;
  `Dom.copy( element )` toasts `ui.copied` itself. A message that must stay
  (a key shown once) gets its own `alert` on the screen instead, and
  page-level errors go in `#error-banner` at the top of `<main>`.
- **Statuses are badges.** `Dom.badge( text , "success" )` for a table cell.

### Desktop layout

A wide screen is room, not an obligation. What decides a screen's desktop
layout is **what the screen is** -- the shape of its content -- not how many
pixels are spare. It is specific to each screen, and there is no formula: the
table below is the record of what has worked and what has not. Width used
badly is worse than width left empty: a short table stretched across 1100px
pulls each row's buttons away from its name, a lone input that long reads as
a banner, unrelated cards of different heights side by side leave ragged
edges and holes, and a thin column squeezed beside a table looks broken. So
the default is the width every screen was designed at, and a screen goes
wider only together with a layout its content calls for. Phones are never
affected: the base is the phone, and everything here only adds from a
breakpoint up.

**A table takes the most room** ([Hard rules](#hard-rules), 3). A table is
the thing people scan across, and it wants the width of its screen. By default
its card spans the row and nothing sits beside it: no rail, no calendar, no
filter column, no form squeezed into a strip. A control that picks what a table
shows (a date, a filter) is a button in the bar above it that opens a popup:
the Logs calendar is the worked example (`#logs-date-button`, a Bootstrap
dropdown with `autoClose: "outside"`, closed by `Logs.pick`). A form or tool
that adds rows goes above the table, full width, as on Users and Files (both
once had it beside the table; both read better with it above). Tables side by
side need a good reason and have to look good: a few small tables of a few
short columns, read together.

**First, say what the screen is,** and pick from this table:

| The screen is... | Example | Layout from a breakpoint up | Width |
|---|---|---|---|
| A list of separate settings, read top to bottom | Account, Shortcuts | One column, as on a phone | default |
| One small form | a sign-in step | One column | `view-narrow` |
| A table plus the form or tool that adds to it | Users, Files | Form above, table full width -- as on a phone | default, `view-wide` |
| A big table or log people scan across | Logs | The table gets the width; what picks the rows sits in the bar above, the calendar in a popup | `view-full` |
| A few small tables read together | totals by day and by user | `row g-3`, each table's card `col-12 col-xl-6` | `view-wide` |
| An editor and what shows its effect | Appearance (colors + preview) | `row`: editor `col-xxl-8`, preview `col-xxl-4 order-xxl-last aside-sticky` | `view-full` |
| Several things of the same kind and size | stat tiles, one card per item | `row row-cols-1 row-cols-lg-2 row-cols-xxl-3 g-3`, each card in a `.col` with `h-100` | `view-wide` |

If a screen is none of these, or two of them, it stays one column until
someone decides what it is, and looks at it. That decision is the design
work; the classes below are only how it is written down.

1. **Width tiers** go on the `<section class="view">`. The shell does not cap
   the width; the view does.

   | Class | Max width | Use with |
   |---|---|---|
   | *(none)* | 60rem | one column -- the width every screen was built at |
   | `view-narrow` | 48rem | one small form |
   | `view-wide` | 80rem | a main + aside, cards or small tables side by side |
   | `view-full` | 120rem | an editor with panes, or a table people scan across |

   Never widen a screen without changing its layout: the same column, wider,
   only stretches it. What sits in `<main>` outside a screen (signed-out, join
   and confirm cards, banners) keeps 60rem.
2. **Main + aside** is a Bootstrap row: `<div class="row g-3
   align-items-start">` with the main part `col-12 col-xxl-8` and the aside
   `col-12 col-xxl-4`. Below `xxl` they stack in page order, so put the one a
   phone needs first, first; if that is the aside, give it `order-xxl-last` to
   move it right on a wide screen without changing the keyboard order. Add
   `aside-sticky` to the aside's column to keep it in view under the navbar
   while the main part scrolls (Appearance does this with its preview). Use it
   beside an editor or other non-table content, never beside a table (see
   above).
3. **Card grids** are Bootstrap `row-cols`: `<div class="row row-cols-1
   row-cols-lg-2 row-cols-xxl-3 g-3">`, each card inside a `.col` and `h-100`
   so each row's cards share one height. Only for cards of the same kind and
   similar size. Unrelated cards never go in a grid: that was tried on Account
   and read as chaos, so Account stays one column. A card that needs the width
   is in a `col-12`. The grid sits outside any `feature:` markers.
4. **Inside a card, repeated fields wrap.** A run of the same kind of field
   (colors, toggles) in a wide card is a row-cols grid of units, `row
   row-cols-1 row-cols-sm-2 row-cols-xxl-3 g-3`, each its label over its
   control (the theme colors). A single input never stretches across a wide
   card: a search box (`input[type=search]` inside `[role="search"]`) stops at
   28rem, and a form field in a wide card is `col-md-6 col-xl-4`, not a bare
   `col-md`.
5. **Prose keeps its measure.** `.view-description`, `.card-text`, `.form-text`
   and paragraphs in an alert stop at 70ch.
6. **Breakpoints are Bootstrap's.** The base is the phone. From `sm`: fields
   and repeated units go two across. From `lg`: card grids, and the sidebar
   becomes a column. From `xl`: small tables side by side. From `xxl` (1400px):
   main + aside and editor panes. Each starts where the part that matters most
   (the table, the colors) still has its room beside the new column, not where
   the new column first fits.

**Check every new or changed screen** at 375 first, then 768, 1280, 1440 and
1920 wide, by looking at it -- the numbers above are where to start, not proof:

- Can you say what the screen is, in the table's terms? Does its layout match?
- Does a table have the most room? If anything sits beside it, is there a good
  reason, and does it look good?
- Is everything side by side a Bootstrap `.row`, and one column on a phone?
- Does any row put its buttons far from the name they act on, or wrap?
- Is any lone input or line of text stretched past ~40rem / ~90 characters?
- Do cards side by side leave ragged edges or holes?
- Does a preview or summary scroll out of view while you edit what it shows?
- Does the page scroll sideways anywhere at 375?

### Undo and redo

Ctrl+Z (Cmd+Z on a Mac) undoes the last thing done on the page; Ctrl+Y or
Ctrl+Shift+Z redoes it. Actions that matter -- a delete, a rename -- also
show a toast with an **Undo** button, which is how a phone or anyone who does
not know the shortcut gets the same thing. `static/js/undo.js` owns the
history and the button; screens only hand it their actions. The keys are
`static/js/shortcuts.js`'s, so each person can change them on the Shortcuts
screen (an app without `shortcuts` gets the fixed ones in `Undo.onKey`). Out of
the box it covers theme picks, folding the sidebar, renaming the account,
deleting an API key, invite link, webhook or file, and saving Settings.

```js
const previous = this.current;
Undo.run( {
  label: I18n.get( "undo.theme" ),          // "Undone: theme change"
  merge: "theme",                           // clicking through five is one step
  do: () => this.pick( next ),
  undo: () => this.pick( previous ),
} );
```

- **`Undo.run`** performs `do` and records it. **`Undo.record( { label ,
  undo , redo } )`** is for a change that has already happened -- a form that
  saved to the server first (`App.onRename`), a delete (`Keys.deleteButton`).
- **`toast: true`** announces the action with an Undo button ("API key
  deleted · Undo", 8 seconds, held open while hovered or focused). Use it
  for deletes and anything whose effect is not obvious on screen; leave it
  off for things the person just watched happen (a theme, the sidebar).
  Undo and redo themselves always toast, with the opposite button.
- **`merge: "key"`** folds quick repeats of the same kind (within 1.5s) into
  one step that undoes back to where the run started. Sliders, drags and
  pickers want it.
- **Screens are not steps.** Moving between screens is Back and Forward, not
  Ctrl+Z. Each action remembers the screen it happened on, and undoing it
  from elsewhere goes back there first, so the person sees what came back.
  `screen: null` opts out (the sidebar looks the same everywhere).
- **Text fields keep their own undo.** While an `input`, `textarea`,
  `select` or `contenteditable` has focus the shortcuts are left to the
  browser. So a form that has saved calls **`Undo.saved( form )`**, which
  lets go of the focus -- without it, Ctrl+Z after pressing Enter would undo
  the typing, not the save.
- **Steps may be async.** An undo that calls `Api` is awaited before the
  next key is taken, and one that throws is dropped with an error toast.
  Undoing a server change means calling the server, not repainting the old
  value: `App.applyRename` is the example.
- **Server-backed undo checks before it writes.** Each direction sends the
  value it expects to find (`Api.rename( name , expect )`); the server
  answers 409 when someone changed it in the meantime, and the step is
  dropped with "it was changed somewhere else" instead of overwriting their
  change. Give any new server-backed undo the same `expect`.
- **A step must not record itself.** `Undo.replaying` is set while a step
  runs, so UI code it triggers does not add to the history.
- **Deletes are soft, revokes are final.** The server only marks a deleted
  key or invite link and can restore it for 10 minutes (to whoever deleted
  it, or an admin), so delete asks no confirmation and offers Undo; the
  undo calls the `.../restore` endpoint. A revoke says "stop trusting this",
  so it keeps its confirm dialog and is never undoable -- an undo would
  quietly trust a possibly leaked credential again. Disabling a user is the
  same: it asks first and has no undo, because enabling does not bring back
  the sessions and links it ended. An invite link is the exception: it can be
  switched back on, behind a confirm rather than an undo, because it is how the
  people who joined sign in on a new device. Logout and issuing a login link,
  invite or key stay out too. A new deletable thing follows the
  same soft-delete + restore pattern (`references/architecture.md`).
- History is in memory: a reload (including logout) starts it fresh.
  `Undo.canUndo()` / `canRedo()` are there for toolbar buttons.

Labels and the toast prefixes are the `undo:` block in `language.yaml`.
A label is a phrase that reads after "Undone:" ("name changed"); every new
undoable action adds its label there.

### Activity tracking and the Logs screen

`track.js` reports what people do on the page to the activity log; the
server logs requests on its own. `Track.init( me )` runs for every signed-in
user (when `me.logs_enabled`), and from then on records, with the current
screen:

- `session_start` once per tab: time zone, language, screen and viewport
  size, platform, touch points, theme. A random per-tab id rides on every
  event, so two tabs of one person read apart.
- `nav` from `Nav.render`, `undo`/`redo` from `Undo.step`, and `fetch_fail`
  from `Api.request` (no answer, or a 5xx).
- `click` on any button, link, `summary`, checkbox or radio (when
  `me.logs_ui_clicks`), named by its `data-i18n` key, else `#id`, else
  `aria-label`, else the first words of its label. Only hrefs to a screen's
  path are kept: any other href could be a login link.
- `submit` with the form's id and its field **names**.
- `error` from `window.onerror` and unhandled promise rejections.

**Never send a value.** That one rule is what keeps login links, keys and
PINs, passwords and two-factor codes out of the log, since they only ever live in fields and in `<code>`
boxes. A new event follows it: `Track.event( "click" , { target , detail } )`
with names and ids only. Mark a part of the page that should not be tracked
with `data-no-track` (the Logs screen is, or reading the log would fill it).

Events go in batches every 5 seconds, at 50, and when the tab is hidden,
straight to `fetch` with `keepalive` so the last batch outlives a closing
tab. A failed send is dropped, not retried.

`logs.js` is the owner's screen, and an instance admin's for their own instance's
log (`Logs.init( me )` returns at once unless `me.is_owner`, or `me.account_role` is
`instance_admin` and `me.scope` is not `c`; an instance admin gets no log settings
and no delete or prune). It shows one day at a time as a `<details>` block, today unless
another date is picked on the month calendar. The calendar opens from a
button in the search bar that names the day shown (`#logs-date-button`), so
the log keeps the whole width; picking a day closes it. It is drawn by
`renderCalendar`, from the days listing: shaded dates have entries, a dot
means errors, and while searching only matching dates can be picked. A day's rows load when it is
opened, 200 at a time with "Load more".
The search box goes to the server as typed (debounced), and the kind buttons
add a `kind:` term. Rows are built with `Dom.el` like everything else, and a
row's JSON shows in a `<pre>` via `textContent`. Its text is the `logs:`
block in `language.yaml`.

Live on the Logs screen is an `EventSource` on `Api.logStreamPath()`, not a
timer. The server sends `changed` when new lines reach the disk, and `refresh()`
runs, at most once per `liveMs`, holding off while an entry is expanded. The
stream closes when the screen is hidden and reopens on return. A closed stream
means the server refused it (it also ends one when the session is revoked), so the
button turns off and `logs.live_lost` shows. See Live updates in the skill's `references/architecture.md`.

### The Jobs screen

`jobs.js`, owner only, lists what `GET /api/owner/jobs` returns, so a job an app
adds appears with no frontend change. Each job shows how it last went, when it is
next due, and a Run now button (`POST /api/owner/jobs/<name>/run`, 202 at once; the
list shows the outcome). Give one a friendlier name with
`jobs.job_<name>` in `language.yaml`, dashes as underscores. A run outlasts the
call that starts it, so the list is live: `Changes.watch( "jobs" , ... )`, and the
server says `jobs` when any run starts or finishes, scheduled or not. See below.

### Live screens (changes.js)

`Changes.watch( topic , { screen , refresh , hold } )` calls `refresh()` when
the server says `topic` changed: only while `screen` (a `data-view`) is
showing, at most once a second, and not while `hold()` is true. It keeps one
`EventSource` for the whole tab and closes it while the tab is hidden.
`Changes.init()` runs in app.js before the screens' own `init`, and the
stream opens once they have all called `watch`. The server half, and what a
topic may be, are in Live updates in the skill's `references/architecture.md`.

### The Files screen

`files.js`, for everyone unless `files.enabled` is off: upload, download, rename by
clicking the name, and delete, the last two with Undo. An admin gets a switch to see everyone's files, with an Owner column.
An upload retries a failed piece and goes on from the `received` the server reports,
and deletes itself if it gives up, so it does not hold the quota. `Api.request` takes
`raw` and `headers` for this: the one body that is not JSON. See
File uploads in the skill's `references/architecture.md`.

### The Webhooks screen

`webhooks.js`, owner only: add an endpoint, turn it on or off, send a test, and
see how its deliveries went. Its name edits in place, and Edit changes the address
and events; both can be undone. New secret asks first and has no undo. A signing
secret appears once, in a box like a new key's. Event names are shown as they are, because they are what the receiver
sees. See Webhooks in the skill's `references/architecture.md`.

### Long lists

`pager.js` fills a table from a paged route and offers "Load more" under it while
there are rows left. `Pager.load( tableId , field , fetchPage , renderRow )`
answers the page, or `null` if the call failed. A refresh is a load from the start,
so a change on the screen never leaves a stale page behind. Use it for any new
list: a plain `forEach` would quietly stop at the first page. See
Paging lists in the skill's `references/architecture.md`.

A column sorts on the server, because the browser only holds a page. Give its `th`
`data-sort="<row field>"` with a `.th-sort` button inside, call
`Pager.sortable( tableId , refresh )` once, pass `Pager.params( tableId )` to the Api
call, and list the field where the route sends its page. Status columns worked out
in the browser have no field to sort on, so they stay plain.

Search works the same way. `Pager.search( tableId , inputId , refresh )` wires a box,
and `Pager.filter` a checkbox such as Hide revoked and expired keys; the route calls
`matchRows` or `match_rows` with the fields to look in. An empty table then says
`ui.no_matches` rather than the table's own empty text. `Dom.typed( input , run )` is
the wait for typing to pause, for any box that loads as you type.

### Where you're signed in

`sessions.js` draws the devices table on the Account screen, with `current`
marking this device. It reads a short
name out of the User-Agent, only to help someone tell their devices apart. A device
can be named by clicking it, with Undo. The name worked out from the User-Agent
stays underneath, so a label cannot hide what a device says it is.
Signing a device out, one or all the others, asks first and has no undo: a revoke
stays out of `Undo`, like revoking a key.

### Error references

A 5xx body carries `request_id`, and `Api.request` turns it into the error's
message using `errors.reference`, so every screen shows it through
`App.showError` with no extra code. The banner stays up 12 seconds, long enough
to copy it down. A `request_id` pasted into the Logs search finds that request's line.

### The Settings screen

`settings.js` is the owner's other screen (`Settings.init( me )` returns at
once unless `me.is_owner`): `config.yaml` as a form, one field per key, built
entirely from `GET /api/owner/settings`. The server works out each key's type,
value, default, help (the comment above it in `defaults.yaml`) and apply mode
(`[live]` / `[restart]` / `[scripts]`), so `settings.js` knows nothing about
any one setting -- a key added to `defaults.yaml` appears on the screen with no
frontend change. Bool is a switch, int a number field, a list a textarea with
one item per line.

Save sends only the changed fields plus the `version` the form was loaded
from. A 409 `settings_changed` means the file changed in the meantime (a hand
edit, another tab) and shows a "Reload from file" prompt instead of
overwriting; a 400 `invalid_settings` puts each problem under the field it
names (every problem starts with its `section.key`). The save is recorded in
`Undo` as a server-backed step whose undo posts the old values, expecting the
version the save produced -- so an undo after a hand edit is refused rather
than clobbering it. While the screen is showing and nothing is typed in it, it
re-reads the file every 10 seconds, which is how a hand edit or a reload error
appears without a refresh. Its text is the `settings:` block in
`language.yaml`; the help under each field is not, since it comes from
`defaults.yaml`.

### The Instances screen

`instances.js` is the owner's way into and out of instances in the skill's `references/architecture.md`,
and `app.js` calls `Instances.init( me )` for everyone. It does two things, by who
and where you are:

- **In the owner's control session** (`me.is_owner` and `me.scope === "c"`) it
  shows the Instances screen, at `/owner/instances`: every instance with its
  status, accounts, storage and a line for the server's disk, and a form to create
  one. Creating shows the first instance admin's login link once, in a box like a
  new key's. Each row has Open, Instance admins (a picker over the instance's
  accounts, which is `POST .../admins`), Rename, Limits, Sign-in (the three
  tighten-only switches, each hidden when its feature is off), Download (with an
  "include its key" choice and a warning, see
  Backups, exports and restore in the skill's `references/architecture.md`),
  Archive and, for an archived one, Bring back. When the server still accepts
  two-part credentials from before instances, a box says how many were used in
  the last 30 days (`legacy_used_30d`) and offers to turn them off for good.
- **As the owner's seat, inside an instance** (`me.kind === "owner"` and a scope
  other than `c`) the screen does not exist: the server answers 404 to every
  Instances route, so nothing in an instance learns another exists. The sidebar
  gets one button instead, **Back to Instances** (`#back-to-control`). The seat
  has no password, PIN, two-factor or login link of its own (the server answers
  409 `owner_seat`), so Account leaves those cards out (`App.isSeat( me )` in
  `password.js`, `pin.js`, `two_factor.js` and `#my-link-panel`).

**Open and Back are a hand-off, not a link.** `Api.enterInstance( iid )` and
`Api.backToControl()` each ask the server for a one-use, 60-second login link (for
the instance's seat, or for the control owner), and `handOff` signs in with it
through `Api.login` and then loads `/`. That replaces the session cookie, which ends
the session it left. Where two-factor is on for the owner, the sign-in can answer
`{two_factor: true, challenge}`, and the hand-off goes to `TwoFactor.ask`.

**What control hides.** A control session holds no instance's data, so `app.js`
does not start the screens that need one: Users, Invite links, All API keys, Files
and MCP. The owner's Logs, Jobs, Webhooks and Settings screens are the same
scripts, which each check their own condition.

**What an instance admin gets.** An `instance_admin` is an admin inside one
instance (`App.isAdminRole` accepts both), so they get the admin screens and the
Logs. Logs shows for the owner, or an `instance_admin` that is not in control, and an
`instance_admin` sees a one-line "This log takes ..." (`logs.used_line`) where the
owner has the log settings.
Jobs, Webhooks, Settings and Instances stay the owner's. On Users the buttons
follow the ladder (`App.mayManage( user )`: nobody acts on the seat, only the seat
acts on an `instance_admin`, an `instance_admin` acts on admins and below), and the
role picker offers `instance_admin` only to the seat (`App.rolesOffered()`). Nobody
is offered a login link for the seat.

Its text is the `instances:` group in `language.yaml` (the heading, the table, the
dialogs and the status names `status_active`, `status_archived`, `status_offline`,
`status_purged`), plus `nav.instances`, `admin.role_instance_admin` and
`admin.make_instance_admin_confirm`. A key set to `""` hides its element as
everywhere else; the three Sign-in switches carry feature markers, so a project
without passwords, invite links or API keys loses just that switch.

### Themes

`static/js/theme.js` is loaded in `<head>`, before the stylesheet paints, and
applies the kept theme at once, so a dark choice never flashes light.
`Theme.builtIn` lists Default (first, and light: what a new browser shows) and
eleven ready-made themes -- mono (the app's own color, from
`/js/brand.js`), ocean, forest, sepia, grape, cerise, pink, WSU (Wright
State University green and gold), OSU (Ohio State scarlet and gray), midnight,
slate. Each has colors for both
light and dark. A theme is `{ id , name , mode , accent , second , background? ,
surface? , overrides? , light? , dark? }`: a mode, an `accent` for what you can
press, a `second` for where you are, optional page and card colors. `light` or
`dark` keeps the theme's colors for the mode not in use (`{ accent , second ,
background? , surface? , overrides? }`), and `Theme.setMode( theme , mode )`
swaps them in, so the Appearance screen's Light/Dark switch turns WSU gold on
black and back again. In My themes that switch also puts the theme being edited
to use, and Use opens the theme it picks in the editor. A theme with nothing kept for the other mode keeps its
colors, and from then on remembers them for the mode it left.
`scripts/check_themes.js` holds every built-in to 4.5 in both modes.
`Theme.derived( theme )` works out everything else: the page, card, nested card
(`.app-nested`) and navbar shades, labels that read on each fill, and text
colors pushed until they reach 4.5. `Theme.colors( theme )` is that with the
theme's `overrides` on top -- any derived color replaced by name (`text`,
`link`, `navLink`, `border`, `info`, ...). `chrome` is the sidebar; `bar` and
`barText` are the navbar across the top, which follow `chrome` and `text`
unless a theme sets them (OSU's scarlet, WSU's green or gold), with
`--app-bar-muted` from `Theme.muted( text , ground )` for the tagline:
quieter words that still read. They are set inline on `<html>` as
the `--app-*` tokens (`--app-text` feeds `--bs-body-color`). `Theme.check( theme )`
lists the pairs in `Theme.pairs` that fall under 4.5; `scripts/check_themes.js`
holds every built-in theme to none, and the tests run it. `ThemePalettes` keeps
brand colors by name, used or not. A dark mode sets Bootstrap's
`data-bs-theme="dark"` on `<html>`.

Every Bootstrap button is in the theme. `primary` is the accent; the others
(`Theme.variants`: secondary, success, danger, warning, info, light, dark) each
get three derived colors -- `btnDanger` (the fill: a semantic base per mode
with `buttonHarmony` percent of the accent, or the second color for info,
moved until black or white reads on it), `btnDangerFg` (its label) and
`btnDangerText` (the outline button's label and border, read on a card) --
as `--app-btn-danger`, `--app-btn-danger-fg` and `--app-btn-danger-text`, held
to 4.5 by `pairs` (`button_<v>`, `outline_<v>`) like the rest, and overridable
by name. A theme's optional `button: { shape , weight , depth , case }` picks
from `Theme.buttonChoices` (square/soft/rounded/pill, normal/medium/bold,
flat/raised/glossy, normal/upper; missing is `buttonDefault`: rounded,
normal, raised, as written -- which every built-in theme uses); `Theme.buttonStyle( theme )` turns it into `--app-btn-radius`,
`-weight`, `-shadow`, `-image`, `-transform` and `-spacing`, which style.css
puts on every `.btn` (sizes scale the radius; the sheen is for filled buttons
only).

With `appearance`, themes live on the server. There are two lists: the app's
defaults, which an admin edits (meta key `theme_defaults`; nothing stored means
`Theme.builtIn`), and each person's own (`themes` on the user; nothing stored
means they follow the defaults, including later changes). `/api/me` answers
`themes` (theirs, else the defaults, else null), `themes_custom` and
`theme_id`. `Theme.load( me )` takes that; `Theme.pick( id )` changes the one
in use (`POST /api/account/theme`); `Theme.store( list , id )` replaces their
list (`POST /api/account/themes`, null for "back to the defaults"). Admins use
`GET`/`POST /api/admin/theme-defaults`. The server checks shape only (ids,
names, `#rrggbb`, known override names, known button choices, 1-40 themes); contrast is the screen's
to warn about.

A saved list (someone's own, or the admin's defaults) also keeps which built-in
themes it has seen: `builtins` on both saves, answered as `themes_builtins` by
`/api/me` and `builtins` by the defaults routes (0 for a list saved before it
existed). A built-in theme added after the first ones carries `since`, one more
than the highest so far; `Theme.withNewBuiltIns( list , seen )` adds every
built-in newer than `seen` to the list it shows, just after the built-in before
it, and the next save sends `Theme.builtInsSeen()`. So a new built-in theme
reaches people who already made their own list, and one they delete stays
deleted. Never reuse or lower a `since`. Changing a built-in theme's colors
does not reach saved copies by itself: add each changed override to
`Theme.builtInChanges` (`{ since , id , mode , field , was , now }`, `was:
null` for one that was not set, `now: null` to drop it), with a `since` one
above the highest in `builtIn` and `builtInChanges`. `withNewBuiltIns` (and
`restore()`, for the theme kept in this browser) applies each one a list has
not seen, only where the field is still `was`, so a color someone set
themselves stays. Moving a built-in theme in
`Theme.builtIn` does not move it in lists already saved. The theme in use is also kept whole in `localStorage`, so the
first paint and the signed-out pages are already in it; `/api/me` corrects it.

The Appearance screen is `themes_editor.js` (`ThemeEditor.init( me )`): a list
(use, new, duplicate, rename, delete) beside an editor with a color picker and
hex field for the mode's base colors and every derived one, each derived one
marked Auto until changed and with a Reset back to the worked-out color, a
Buttons section (toggles for the four button choices, then each variant's
fill, label and outline color), a live preview drawn with real Bootstrap
buttons of every variant (the preview carries the theme's own `--app-*`
properties and `data-bs-theme`), and a box naming any text that is hard to read. Admins get a
"Defaults for everyone" tab with the same editor. Every change goes through
`Undo` and sends the whole list. Names of built-in themes come from
`theme.preset_<id>` in language.yaml until a list is saved.

Without `appearance` there is no server state and one theme, Default: the
navbar button switches it between light and dark, kept in this browser's
`localStorage`. Whatever you do, first load is
always light.

### Nothing moves under the reader

A press must never make the page jump: the list someone was reading stays under
their eyes, whatever the press redraws. This is a rule for every screen, and
`dom.js` carries most of it for you.

- **Every press is held still.** `Dom.press`, which every `Dom.el` button and
  every `Dom.onPress` button goes through, runs the handler inside
  `Dom.steady( button , work )`. When the work is done, the window is scrolled so
  the button sits where it sat before. If the button was redrawn, its replacement
  is used: same `id`, or same `data-key`, so give buttons that get rebuilt a
  `data-key`. Otherwise the nearest of its old ancestors still showing is used.
  It does nothing if the reader scrolled meanwhile or the screen changed. A button
  that means to take the reader elsewhere gets `data-scroll="free"`. Call
  `Dom.steady( anchor , work )` yourself for changes that do not come from a press
  (Live updates, timers).
- **Build, then swap.** Never `Dom.clear` a container and fill it after an
  `await`: for that moment the page is shorter, the browser pulls the scroll
  position up, and it does not go back down. Fetch first, build the new nodes, then
  `Dom.swap( holder , ...nodes )`. Clearing and filling in the same synchronous
  step is fine. If what is left is too short to stay where the reader was,
  `Dom.steady` gives the page blank room at its foot (`#steady-runway`), which
  goes away as they scroll up, rather than letting the browser pull the page up. A container that
  really must wait empty uses `Dom.hold( element )` and calls the `release` it
  answers (`Pager.reset` does).
- **Update in place.** A toggle flips its own classes and `aria-pressed`. It does
  not rebuild its row of buttons (see `Logs.paintKinds`).
- **Live data adds; it does not rebuild.** A screen that updates by itself adds
  what is new beside what is there, keeps the row being read where it is, and
  never throws away pages already loaded (see `Logs.liveRead`).
- **Scroll only when asked.** `Dom.reveal( element )` brings something the reader
  just opened into view (a login link, a shown-once secret, the error banner) and
  tells `Dom.steady` the move is meant. Don't call `scrollIntoView` or
  `window.scrollTo` directly (`Dom.movedOnPurpose()` first if you must), and a
  `focus()` after a redraw passes `{ preventScroll: true }`.
- **The scrollbar keeps its gutter.** `style.css` sets
  `scrollbar-gutter: stable`, so a page that crosses one screen in height does
  not shift sideways.

A dev build (version `dev`) prints `[steady] <element> moved Npx` in the console
whenever `Dom.steady` had to correct. The correction hides the jump, but the
warning means something on that screen moves the page. Fix it at the source.

## What every screen gets

These live in `dom.js`, `api.js` and `nav.js`, so a new screen has them by using
them rather than by writing them again.

- **`Dom.onSubmit( form , handler )`** is a form's submit handler, with its
  button busy and showing a spinner until `handler` finishes, so a second click
  sends nothing twice. `handler` has to be async and to await what it sends, or
  the button comes back early.
- **Buttons go busy by themselves.** One from `Dom.el` with an async click handler
  does, and `Dom.onPress( button , handler )` does that for one in the HTML. Neither
  should call `Dom.busy( button , work )` as well: the press is already busy, so
  the inner call would skip its work. A question the handler asks counts as part
  of the wait, with the spinner hidden until it is answered.
- **`Dom.confirm( question )`** answers true or false from a themed modal. An
  empty question answers true, so a `language.yaml` key set to `""` stops the
  asking. Cancel has the focus: Enter on a question nobody read deletes nothing.
- **`Dom.fieldError( input , message )`** shows a problem under one field and ties
  it to the field for screen readers; `Dom.clearFieldError( input )` takes it away.
  Typing clears it too. `App.showFieldError( code , { code: inputId } )` is the usual
  way in: a refusal about a field goes beside it, and any other goes to the banner.
- **A box that stays until dismissed** is an `.alert-dismissible` with a `.btn-close`
  carrying `data-box-close="<id to focus next>"`. Closing clears any `code` inside,
  so a shown-once value does not stay in the page.
- **`Dom.rowActions( name , buttons , keep )`** is a table row's buttons, grouped under
  the row's name so a screen reader can say whose Delete it is. It drops nulls, keeps
  the first two (or `keep`) in the row, and folds the rest into a ⋯ menu, so put the
  most used first.
- **`Pager.label( table )`** names each cell after its column, for the stacked tables
  on a phone. `Pager.load` does it; a table filled by hand calls it after.
- **`Pager.reset( table )`** empties a table at once, for when what it is about to
  hold is someone else's. `Pager.load` keeps the keyboard's place through a redraw.
- **`Dom.editable( value , options )`** is how a name gets edited in a table
  row: it answers a button showing the value, which turns into a field. Enter
  or clicking away saves, Escape cancels, and a refused save keeps the field
  open with what was typed. Give it `label` and `save`; `save` throws to refuse,
  and is where `Undo.record` goes.
- **`Dom.form( { title , fields , save } )`** is for editing more than one value:
  a dialog built from a list of fields, answering `null` if cancelled. A refused
  save says why inside the dialog and keeps the input. See the comment above it
  in `dom.js` for the field types.
- **Editing something after it is made** is a POST verb route, like every other
  change (`/api/keys/:id/rename`), never PUT or PATCH, which the spec test would
  not see. How a route is declared is in the template's own `references/frontend.md`;
  give it an `expect` so its undo can answer 409, as the rename does.
- **`Dom.when( value , fallback )`** is a table cell's time: "3 hours ago", or a
  date past a month, with the exact time on hover. `fallback` is what a missing
  time says ("Never").
- **Empty tables.** Give a `Pager` table a `data-empty` language key and an empty
  list says so in one row. A table filled some other way calls `Pager.empty`.
- **`Qr.toggle( button , canvas , value )`** shows the link in `value` as a QR
  code. Whoever shows a new link calls `Qr.hide`, or the code on screen is still
  the old link's. A login link may work once or several times
  (`login_links.js`), and is shown only when it is made.
- **`Dom.download( name , text )`** saves text as a file.
- **A session that ends.** A 401 from any call but `/api/me`, while someone is
  signed in, goes to `/signed-out/ended`, which says why. 401 only ever means "no
  session": a wrong password is a 400 and a wrong code a 403. A new route must
  keep it that way, or a mistyped code would sign someone out.
- **The network.** A call that never reached the server fails with
  `errors.network`, not the browser's "Failed to fetch".
- **Coming back to a tab.** `fresh.js` asks `/api/me` again when a tab becomes
  visible after five minutes or more, and acts on the session, the maintenance
  and announcement banners, and a new `version`. Only then, and never on a timer:
  a tab nobody is looking at must not count as use, or it would keep its session
  alive.
- **A new build.** Every API reply carries `X-App-Version`; `Api.request`
  passes it to `Fresh.heard`. Once it differs from the page's own version, the
  next screen change is a real page load onto that screen (`Fresh.swap`, from
  `nav.js`), so people move to the new code without noticing. If they stay
  put, the `fresh.new_version` toast offers it after a minute. Nothing reloads
  while a dialog is open or a screen's `Fresh.holdWhile` test says there is
  work to lose. `dev` on either side means nothing: that case is `live.js`.
- **Editing the frontend.** `server.live_reload` (auto: on for an unstamped
  `dev` build serving `static/` from disk; always / never for any build) adds
  `/api/live`, which `live.js` long-polls. A changed `.css` is swapped in
  place. Any other change reloads at once onto the same screen on a dev build,
  and so does a server restart; on a stamped build it goes through
  `Fresh.notice` instead, like a new build: the next screen change, or the
  toast. Without the route `live.js` stops after one 404. A hidden tab asks
  nothing until it is shown again.
- **Leaving.** Files and Settings each add a `beforeunload` while an upload is
  running or there are unsaved changes, and the same test to `Fresh.holdWhile`.
  A new screen with work to lose does both.
- **Password fields.** `App.init` gives every `input[type=password]` a show/hide
  button through `Dom.revealable`. It goes back to dots when its form is sent.
- **Moving between screens.** `Nav.announce` puts the text of the screen's sidebar
  link in the tab's title and the section's `aria-label`, and moves the focus to
  the section, for a screen reader's sake. So a screen needs a sidebar link.

Light stays the default through all of this. The Appearance picker, and the
navbar's light/dark button in an app without `appearance` (the two never ship
together), go through `Theme.pick`, which is undoable, and `prefers-color-scheme` is still never
read.

## CSS structure

`static/css/style.css` loads after Bootstrap and holds only what Bootstrap
does not: this app's colors, the sidebar shell, and touch rules. If a
utility class can do it, use the class instead of adding a rule.

Things worth preserving when editing:

- **Light mode is the default and stays it.** Dark is Bootstrap's opt-in
  `<html data-bs-theme="dark">`, set only by `theme.js`. Bootstrap's own
  color-mode script, which follows `prefers-color-scheme`, is deliberately
  not included, so the app looks the same for everyone unless someone
  chooses otherwise.
- **Shape, depth, space and motion are tokens too** (`--app-radius*`,
  `--app-shadow*`, `--app-space-*`, `--app-duration`): see [ui.md](ui.md#tokens-no-one-off-values).
- **Colors are the `--app-*` tokens at the top of `style.css`.** Change a
  token, not a rule. The block under them hands the tokens to Bootstrap's
  `--bs-*` variables; components Bootstrap compiles colors into
  (`.btn-primary`, `.nav-pills`, focus rings) are re-pointed explicitly.
- **16px input font size.** Smaller makes iOS Safari zoom in on a focused
  input.
- **44px minimum button height** -- the usual floor for a reliable touch
  target. `.btn-sm` (table row actions) is the exception.
- **Mobile first.** Base rules are the phone; wider screens add with
  `min-width` queries or Bootstrap's breakpoint classes ([Hard rules](#hard-rules)).
- **Forms are a Bootstrap grid:** `form.row.g-3.align-items-end` with a
  `.col-md` per label+input and a `.col-md-auto` for the button, so fields
  stack on a phone and line up from `md` up.
- **Wide content scrolls in its own box** (`.table-responsive`), so a table
  never makes the page itself scroll sideways.
- **Layout is Bootstrap's grid.** The shell adds only the width tiers
  (`view-narrow`, `view-wide`, `view-full`) and `aside-sticky`. A screen uses
  them and `.row` / `.col-*` rather than writing its own widths or grids; see
  [Desktop layout](#desktop-layout).

Labels stay visible at every width. A placeholder disappears the moment
someone types and is not a substitute for a label.

## Sign-in screens

`password.js` holds the password form on the signed-out page and the Password
card on Account; `two_factor.js` holds the code step and the Two-factor card.
Both cards
show themselves only when `/api/me` says their switch is on, so nothing else has
to know. Any sign-in call can answer `{two_factor: true, challenge}` instead of
signing in; hand that to `TwoFactor.ask( challenge )`. A password never goes
into a request: only `Password.digest()`'s result does, and there is no fallback
when WebCrypto is missing.

**Signing in to an instance.** `/i/<iid>` is an instance's own address: it serves
this same sign-in page and the server sets an `instance_hint` cookie holding the
scope (not secret, `HttpOnly`, `SameSite=Strict`), so the password form knows
which instance it is for. `/i/c` is the owner's own sign-in. The script sends
nothing about the scope: `GET /api/login/options` reads the cookie, and for an
unknown scope, or one whose owner turned passwords off, it answers with a stand-in
salt, so the form shows and simply fails like a wrong password. A login link needs
no hint, because its scope is in the credential (`/login/<scope>.<id>.<secret>`,
`/join/<iid>.<id>.<secret>`), and the page posts it as it did before.

## The brand: one color and a monogram

How the app's name, color and icon are worked out is UI-57 to UI-60. What a screen
or page needs to know:

The server makes these, never files in `static/`:

| Path | What |
|---|---|
| `/icon.svg` | the monogram: the initials as Go Bold outlines on a rounded square, so it needs no font on the viewer's machine |
| `/favicon.ico` | 16, 32 and 48 px, for browsers and tools that only ask for it |
| `/icon-192.png`, `/icon-512.png` | the manifest's icons |
| `/apple-touch-icon.png` | 180 px, full square (iOS rounds it) |
| `/site.webmanifest` | name, icons, `theme_color` = the accent |
| `/js/brand.js` | `const Brand = {...}`: name, initials, accent, look, ink, second, second_dark; sets `data-look` on `<html>` |

**Every HTML page links all of them.** `index.html`, `docs.html` and the error
page carry the same five `<link>` lines; a new page the server sends copies them:

```html
<link rel="icon" href="/icon.svg" type="image/svg+xml" />
<link rel="icon" href="/favicon.ico" sizes="48x48" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
<link rel="manifest" href="/site.webmanifest" />
<script src="/js/brand.js"></script>   <!-- before theme.js -->
```

**JSON has no icon.** A browser opening an `/api/...` URL shows its generic
icon, because the reply is JSON, not a page with a `<head>`. That is expected;
do not wrap API replies in HTML to fix it.

## Tokens: no one-off values

`style.css` defines every value a rule needs. Use the token, never a number
of your own:

| Kind | Tokens |
|---|---|
| Color | `--app-*` at the top of `style.css`, set by the theme ([CSS structure](#css-structure)) |
| Space | `--app-space-1` … `--app-space-7` (0.25, 0.5, 0.75, 1, 1.5, 2, 3 rem); in markup, Bootstrap's `p-*`, `m-*`, `gap-*` |
| Corners | `--app-radius-sm` (inputs, small panels), `--app-radius` (cards, alerts, menus), `--app-radius-lg` (dialogs), `--app-radius-pill` (badges, chips) |
| Depth | `--app-shadow-sm`, `--app-shadow` (cards), `--app-shadow-lg` (dialogs, menus, a lifted card) |
| Motion | `--app-duration` (180ms, style2 150ms), `--app-ease` |

Bootstrap's `--bs-border-radius*` and `--bs-box-shadow*` point at these, so
`rounded`, `rounded-3`, `shadow-sm` and `shadow` in markup already match.
Buttons are the exception: their corners come from the theme
(`--app-btn-radius`).

A hex color, a `px` radius or a hand-written `box-shadow` in a new rule is a
mistake: it will not follow the theme or dark mode.

## The look: style1 or style2

`app.look` picks one of two looks. Both use the same tokens and the same
markup; `brand.js` sets `data-look` on `<html>` and `style.css` swaps the
token values (the `[data-look="style2"]` rules), so a screen is written once
and looks right in either.

For both:

- **Cards, not loose content.** Group a screen's content into cards (`.card`
  with a `.card-body` and a `.card-title`), one subject each.
- **Corners from the tokens.** Badges and status chips are pills (`.badge`).
- **Gentle motion only.** Controls ease over `--app-duration`. A whole card
  that is one link or button gets `.app-lift`. Nothing bounces, slides across
  the screen or plays on its own. `prefers-reduced-motion` turns it off (the
  block at the end of `style.css`); a new animation needs no rule of its own
  for that. A rule that moves something adds a `[data-look="style2"]` rule
  that does not.
- **One accent.** The accent is for what you can press and the one thing that
  matters most on a screen. Do not add a second bright color; the second
  color (`--app-second`) already says where you are.
- **Quiet text.** Card headings come from the shell (`.card-title`);
  muted text is `text-body-secondary`. No custom font sizes.

## Before calling a screen done

- It sits in a `.view` with no heading naming the screen, and its content is in
  cards.
- Every value in any new CSS is a token or a Bootstrap utility.
- It looks right at 375 px wide and in dark mode.
- Empty, loading and failed states say something (`data-empty`,
  `.app-loading`, the error banner), never a blank area.
