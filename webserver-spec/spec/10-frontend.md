# 10. Frontend

## Purpose

Everything a browser is given: one HTML page that holds every screen, the plain
scripts that run it, the stylesheet, the vendored libraries, and the rules for
how they are served and how they are kept fresh. All words on the page come
from `language.yaml`; the colors from a theme; the app's name, color and icon
from `app.*` in `config.yaml`. The two templates share `static/` almost byte
for byte, so this section describes one frontend and lists the differences in
Implementation notes. What the page calls is the API (`05-http.md`); what it
shows for a setting is `09-config.md`.

How to build screens that keep these rules (hard rules in full, layout, helpers, themes): `../guides/frontend.md`.

## Rules

### The page and its screens

- **UI-1** The app MUST be one `index.html` plus plain scripts. No bundler, no
  transpiler, no framework, no module loader, no CDN: each script is a
  `<script src>` that defines one global `const Name = { ... }`, and the order
  in `index.html` is the dependency order. `brand.js` and `theme.js` load in
  `<head>` so a saved dark theme never flashes light; the rest load at the end
  of `<body>`, `app.js` last.
- **UI-2** `index.html` holds, in this order inside `<main>`: the banners
  (maintenance, announcement, error, and in the Go template view only first), a
  loading spinner, the signed-out
  card (with the optional password form), the two-factor step, the login-link
  confirmation card, the invite-link (join) card, then `#signed-in`, which holds
  every signed-in screen. Three shared dialogs sit after `<main>`: confirm,
  shortcuts list, and the generic form dialog.
- **UI-3** Start-up (`App.init`) MUST run in this order: load the language file
  and stamp it into the page; start shortcuts; wire the theme toggle and the
  password reveal buttons; ask `GET /api/me`; then branch. A path under
  `/login/` shows the confirmation card; a path under `/join/` hands over to the
  join flow; no session shows the signed-out card; a session renders the
  signed-in screens. The page MUST NOT keep its own notion of "signed in": the
  server's answer to `/api/me` is the only authority, asked again whenever the
  page needs to know (UI-45, and any 401 from the API sends the browser to
  `/signed-out/ended`).
- **UI-4** Each signed-in screen is `<section class="view" data-view="NAME"
  data-path="/PATH">` and has a sidebar link `data-nav="NAME"`. Its own script
  un-hides the section only when the viewer may see it and the feature is on
  (UI-12); `Nav.init` runs last and offers exactly the screens that were
  un-hidden. A sidebar group heading with no visible link left is hidden too.
- **UI-5** Screens (name, path, who, script, feature):

  | `data-view` | Path | Shown to | Script | Feature |
  |---|---|---|---|---|
  | `account` | `/account` | everyone signed in | `app.js` | always |
  | `appearance` | `/appearance` | everyone signed in | `themes_editor.js` | `appearance` |
  | `shortcuts` | `/shortcuts` | everyone signed in | `shortcuts.js` | `shortcuts` |
  | `files` | `/files` | everyone, unless `files_enabled` is false | `files.js` | `files` |
  | `about` | `/about` | everyone, only while `show_about` is true | `about.js` | `about` |
  | `users` | `/admin/users` | role `admin` | `app.js` | always |
  | `invite-links` | `/admin/invite-links` | role `admin`, unless `invite_links_enabled` is false | `invites.js` | `invite_links` |
  | `all-keys` | `/admin/api-keys` | role `admin`, unless `api_keys_enabled` is false | `keys.js` | `api_keys` |
  | `logs` | `/admin/logs` | the owner or an `instance_admin`, while `logs_enabled` | `logs.js` | `logs` |
  | `webhooks` | `/admin/webhooks` | the owner, unless `webhooks_enabled` is false | `webhooks.js` | `webhooks` |
  | `jobs` | `/admin/jobs` | the owner | `jobs.js` | `jobs` |
  | `settings` | `/admin/settings` | the owner | `settings.js` | `settings` |
  | `instances` | `/owner/instances` | the owner, in a control session only (`14-instances.md` INST-41) | `instances.js` | always |

  The Account screen also holds cards that have their own path and open by
  scrolling to them: `/account/password` (`password-panel`), `/account/pin`
  (`pin-panel`), `/account/two-factor` (`two-factor-panel`) and
  `/account/api-keys` (`api-keys-panel`). The Account screen is the fallback:
  `/`, an unknown path, or a path naming a screen the viewer does not have shows
  it and rewrites the address bar to `/account`.
- **UI-6** The screens that hide the cards on Account follow the same test as
  their screen: the Password card needs `passwords_enabled`, no
  `password_blocked` and a browser session (`auth` is `session`); the PIN card
  needs an account that is not an admin, a browser session and
  `invite_links_enabled` not false; the Two-factor card needs `two_factor_enabled`
  and a browser session; the API keys card needs `api_keys_enabled` not false;
  the MCP card needs `mcp_enabled` true and `api_keys_enabled` not false.
- **UI-7** The sidebar lists Account first (its second line reads
  `<display name> (<role>)`), then Appearance, Shortcuts, Files and About, then
  an admin group headed by `nav.admin_heading` holding the admin screens in the
  order of UI-5. For an admin it ends with `nav.version` (`{version}` filled
  from `/api/me`).

### Navigation

- **UI-8** The URL's path is the only navigation state. Every screen and every
  linkable card MUST have a `data-path` of lowercase letters, digits and hyphens
  in nested segments. The page MUST NOT route by `#hash` and MUST NOT put a
  `?query` on a page URL (queries belong to `/api/` calls). `#` is allowed only
  for the skip link and an in-page heading anchor on the docs pages.
- **UI-9** A plain left click on a link to a path the page shows MUST switch
  screen without a page load (`history.pushState`); back and forward re-render.
  A modified click, a new-tab link, a download, or a path that is not a screen
  here is left to the browser. A trailing slash and a query or fragment are
  ignored when matching a path.
- **UI-10** Links from before screens had paths (`#users`, `#two-factor`,
  `#two-factor-panel`) MUST be turned into their path on load with
  `history.replaceState`, so Back does not return to the old form. Four
  card ids moved from screens to cards on Account and are mapped: `password`,
  `pin`, `two-factor`, `api-keys`.
- **UI-11** After each change of screen the page MUST: toggle `view-active` on
  the sections and `active` plus `aria-current="page"` on the links; scroll to
  the card a path names, or to the top; set the tab title from `nav.page_title`
  (`{screen}` is the text of the screen's sidebar link, `{app}` is `app.title`)
  and the section's `aria-label` from the same text; move focus to the section
  except on first load; send the activity log a `nav` event
  (UI-41); and dispatch a `nav` event on `window` with `detail.screen`. Moving
  between screens is not an undo step. A screen MUST NOT open with a heading
  that names it: the sidebar already does.
- **UI-12** Feature switches the server reports in `/api/me` are authoritative
  for what shows: a screen whose feature is off stays hidden and its sidebar link
  with it. The same checks run again on the server for every call.
- **UI-13** The menu button (far left of the top bar) MUST fold the sidebar
  column on a wide screen and slide the panel in on a phone. The sidebar is a
  Bootstrap `offcanvas-lg`: a fixed column from the `lg` breakpoint up. The
  folded state is kept in `localStorage` under `sidebar-collapsed` (`"1"` when
  collapsed, removed otherwise), applied before the sidebar is shown, and the
  fold is an undo step. Picking a screen closes the phone panel.
- **UI-14** The top bar MUST hold the app's name as the way home (`/`), the
  `app.tagline` text, and, only when the Appearance feature is off, a button
  that switches the one theme between light and dark. A skip link (`nav.skip`)
  moves focus to `#main` without adding a history step.

### Roles and view-only

- **UI-15** `/api/me` reports `role` (`admin`, `user` or `viewer`) and
  `is_owner`. The page decides what to show from those two and from the feature
  flags alone. The owner is an admin who also sees Logs, Webhooks, Jobs and
  Settings; each of those scripts checks `is_owner` itself.
- **UI-16** A viewer MUST be given a read-only page. `App` sets the attribute
  `data-view-only` on `<html>` when `role` is `viewer`; the stylesheet then hides
  every element carrying the attribute `data-write` with `display: none
  !important`. Every control that writes MUST carry `data-write`. Hiding is
  cosmetic: the server refuses every viewer write with 403 `view_only`
  (`03-auth.md`, `05-http.md`).
- **UI-17** Screens that build rows in script (Files rename, API key names)
  check `data-view-only` or the role and render plain text instead of an editable
  cell, and a row control is marked `data-write` when it writes.
- **UI-18** The page MUST tell a viewer why controls are missing: the
  `view-only-banner` above the screens, a badge (`app.view_only_badge`) and a
  sentence (`app.view_only_body`). A viewer still sees its own API keys and
  files, as plain text, without the create forms.
- **UI-65** A browser opened through a view link (`viewing` in `/api/me`,
  AUTH-66) hides the view-only banner. If the link has `show_banner`
  (AUTH-77) it shows instead the viewing banner: "Viewing <name>'s account
  (read only)", the link's label, and a Stop viewing button that signs out;
  otherwise no banner. Either way `App` sets `data-viewing` on `<html>`, and the stylesheet hides every card marked
  `data-sign-in` (login link, password, PIN, two-factor, API keys, sessions,
  view links), which the server refuses to such a session anyway.
- **UI-19** The role picker on the Users screen offers user, viewer and admin, in that order,
  for every account the viewer may manage (an admin account only by the owner);
  changing to or from admin, and to viewer, asks first with its own
  `admin.make_*_confirm` text and, being unrecoverable, is not an undo step.
  The create-user form offers `user`, `viewer` and `admin`; the invite-link form
  offers `user` and `viewer`. A key's role choice is limited to the roles at or
  below its account's own (`viewer < user < admin`).

### Scripts

- **UI-20** `static/js/` MUST contain these modules, one global each. The
  inventory with one line apiece is in Wire formats, "Script inventory". A
  module named after a feature (marked `whole-file feature:NAME` in its first
  line) is removed whole when the feature is off.
- **UI-21** Every call to the server goes through `Api` (`api.js`), so the
  cookie (`credentials: "same-origin"`), the CSRF token (`csrf_token` in every
  POST body, learned from `/api/me`) and error handling happen once. A non-2xx
  reply becomes an `Error` carrying `status` and `payload`; when the body has a
  `request_id` the message is worded with `errors.reference`, so what is read out
  can be found in the log; a 401 on any call but
  `/api/me`, while signed in, ends the session on the page (UI-3). Sign-in
  posts send JSON without a CSRF token (`03-auth.md` AUTH-46). Every reply's
  `X-App-Version` header is passed to `Fresh.heard` (UI-45).
- **UI-22** User-supplied text MUST be put on the page with `textContent` or
  `Dom.el`, never by building HTML from strings. The one place HTML is made from
  text is the docs pages, which sanitize it (UI-48).
- **UI-23** `Dom` (`dom.js`) is the only toolkit screens use for the DOM:
  lookup and show/hide (`get`, `all`, `show`, `text`, `clear`, `el`, `swap`),
  busy buttons (`busy`, `onPress`, `onSubmit`), clipboard and file helpers
  (`copy`, `download`), time words (`ago`, `when`), dialogs (`confirm` over the
  confirm modal, `form` over the form modal), inline editing (`editable`),
  validation (`fieldError`, `clearFieldError`, `worded`), password reveal
  (`revealable`), debounced input (`typed`, 300 ms by default), scroll steadiness
  (`steady`, `settle`, `reveal`, `movedOnPurpose`, `runway`), row controls
  (`rowActions`, `rowMenu`, `menuButton`), badges (`badge`) and toasts (`toast`).
- **UI-24** A toast is a Bootstrap toast, `success` styling unless the kind is
  `error`. It stays 4000 ms, or 8000 ms when it carries an action button
  (Undo, Reload); the timer pauses while the pointer or focus is on it. A
  message that is empty or missing does nothing.
- **UI-25** Long lists (`pager.js`) MUST be filled from a paged route: a
  refresh is a load from the start and replaces the rows; a "Load more" button
  (`ui.load_more`, class `pager-more`) follows the `next` cursor the server
  returned while rows remain; an older answer arriving late is dropped. Sorting
  (`th[data-sort] button`: ascending, descending, then the list's own order)
  and searching (`q`, debounced) are done by the server, since the browser
  holds one page, and are sent as `sort`, `dir` and `q`.
- **UI-26** Every table MUST sit directly inside a `.table-responsive` box so a
  wide one scrolls in its own box and never the page.
- **UI-27** The `Qr` helper draws a QR code with the vendored `qrcode.js`, black
  on white whatever the theme, for the two-factor setup and for moving a login or
  invite link to a phone. `LoginLinks` fills the "works N times / expires"
  choices and describes a link afterwards; the server checks the same limits.
- **UI-28** `Track` (`track.js`, feature `logs`) is the browser half of the
  activity log. It runs only when `/api/me` has `logs_enabled`; it sends
  `session_start` (with time zone, language and screen size), screen moves,
  clicks (only when `logs_ui_clicks`), form submits, undo steps, and browser
  errors and failed calls. It MUST NOT send anything typed: a submit names its
  fields not their values, a click names the control (its language key, id or
  first few words). Events are batched (up to 50) and sent every 5000 ms, and
  once more as the page goes away. A failed send is dropped. A region marked
  `data-no-track` is skipped (the Logs screen is).

### Language file

- **UI-29** All text MUST come from `language.yaml`, read by `GET /api/language`
  (public, `Cache-Control: no-store`, the whole tree as JSON). The file is read
  once, at start; changing it takes a restart. `I18n.load` fetches it; `I18n.get`
  resolves a dotted key and returns `""` for anything missing or not a string.
  It is a plain YAML mapping; an empty file is `{}`, and any other top level
  stops the start. The template's own copy has some keys twice, under
  `# feature:x` and `# feature:!x` marks. Those are for the scaffolder, which
  keeps one of the two (`!x` is the text for an app built without `x`), so the
  file an app has never repeats a key and a strict parser reads it. A feature
  that is switched off, not cut, keeps the text of the feature.
- **UI-30** In the markup, `data-i18n="a.b"` replaces an element's text with
  `textContent`; a missing or empty key hides the element (`hidden`). `i18n`
  never un-hides: elements shown or hidden by state stay under the script's
  control. `data-i18n-attr="attr:key,attr:key"` sets attributes, skipping a pair
  whose key is empty. `data-i18n` replaces icons too, so where an icon sits
  beside a label the key goes on an inner `<span>`.
- **UI-31** `<title>` is set from `app.title` (a `data-i18n` on `<title>` sets
  `document.title`). Placeholders in values are written `{name}` and filled by
  the page with `replace`; the placeholder names a key uses are listed in the
  YAML comment above it.
- **UI-32** If the language file cannot be loaded, the page MUST show one
  hardcoded message ("Could not load language file.") in the error banner: the
  only English string in the scripts.
- **UI-33** The server's own error pages (`error_page` group) are drawn by the
  server from the same file so they work when the app cannot load.
- **UI-34** The top-level keys of `language.yaml` are these 32, in file order.
  Both templates have exactly this set; an app adds one group of its own for
  each screen it adds, after them:

  | Key | What it holds |
  |---|---|
  | `app` | title, tagline and the view-only wording |
  | `view_confirm` | the confirm step a view link opens (AUTH-64) |
  | `view_links` | the View links card, on the Account screen and for an account on the Users screen |
  | `mirrors` | the Mirrors card for an account on the Users screen (AUTH-69) |
  | `nav` | sidebar and top bar labels, skip link, page title format, version line |
  | `ui` | short toasts and shared words: saved, copied, copy, loading, load more, unchanged |
  | `shortcuts` | the Shortcuts screen, the `?` list and the names of each action |
  | `fresh` | the "new version available" toast and its Reload button |
  | `undo` | undo and redo toasts and the label of each undoable action |
  | `theme` | the Appearance screen, built-in theme names, contrast check names |
  | `signed_out` | the signed-out card and its reasons (invalid link, expired, ended) |
  | `login_confirm` | the card a login link opens |
  | `login_links` | how many uses and how long a login link lasts, and how one is described |
  | `join` | the invite-link join flow |
  | `account` | the Account screen and its cards |
  | `sessions` | the "where you are signed in" card |
  | `password` | password sign-in and the set-password card |
  | `two_factor` | the code step and the two-factor card |
  | `admin` | the Users screen, role names and role-change confirmations |
  | `api_keys` | API keys card |
  | `docs` | the `/docs/api` and `/docs/mcp` pages |
  | `mcp` | the MCP setup card |
  | `about` | the About screen |
  | `files` | the Files screen |
  | `pin` | the PIN card |
  | `invite_links` | the invite links screen |
  | `portal` | the ProjectPortal card |
  | `admin_keys` | the All API keys screen |
  | `logs` | the Logs screen |
  | `jobs` | the Jobs screen |
  | `webhooks` | the Webhooks screen |
  | `settings` | the Settings screen (help text under a field is the comment in `defaults.yaml`, not a language key) |
  | `instances` | the Instances screen and Back to Instances |
  | `error_page` | server-drawn error pages |
  | `maintenance` | the maintenance banners |
  | `errors` | generic, network and reference error texts |

- **UI-35** A feature that is switched off removes its language keys with its
  markup (they carry `# feature:NAME` markers like code does); a key a script
  asks for that is absent hides the element, so a half-pruned file does not
  break the page.

### Themes

- **UI-36** Light is the default and stays so; the OS preference is never
  followed. Dark is Bootstrap's own dark mode (`<html data-bs-theme="dark">`);
  light is the attribute absent. A theme is a mode, an accent, a second color,
  optional background and surface, optional button choices, and optional
  `overrides` by color name, plus its colors for the other mode so the
  light/dark switch swaps them in.
- **UI-37** Every color the page needs MUST be derived from those few, each text
  color pushed until its contrast with the ground it lands on is at least 4.5
  (`minContrast`). The derived set is applied as `--app-*` CSS variables on
  `<html>`. The pairs held to the check are: `text_card`, `text_nested`,
  `text_info`, `link`, `button`, `outline_primary`, `heading`, `active_nav`,
  `sidebar_link`, `top_bar`, `row_odd`, `row_even`, `link_row`. An override may
  break one; the built-in themes may not (`scripts/check_themes.js` and the
  template tests hold them to it).
- **UI-38** Table rows alternate in `--app-row-odd` and `--app-row-even`; no
  `.table-striped`, no hand-colored rows. Odd defaults to the card color; even
  to a mix of the second color into the card.
- **UI-39** Built-in themes, with the Appearance feature on: `default`, `mono`,
  `ocean`, `forest`, `sepia`, `grape`, `cerise`, `pink`, `wsu`, `osu`, `midnight`,
  `slate`. With it off, only `default`, switched light/dark by the top-bar
  button, remembered only in this browser. `default` is a fixed blue and teal
  (`#1f5fd6`, `#0b7a75`). `mono` (since 4) takes its colors from `Brand`
  (`accent`, `second`, `second_dark`; UI-58) so the page matches the tab icon,
  and exists only when `brand.js` defines `Brand`. A theme added later carries `since`, one more
  than the highest so far, and a saved list remembers the highest `since` it has
  seen so a newer built-in reaches people with their own list; changes to a
  built-in after release are listed in `builtInChanges` and applied once, only
  where the field is still what it was.
- **UI-40** Where themes live: the whole theme in use is kept in this browser's
  `localStorage` under `theme` (and the highest built-in seen under
  `theme.builtins`) so the first paint, and the pages before sign-in, are already
  themed; plain Default in light is stored as nothing. The account is the
  authority: `/api/me` replaces the kept value when it answers. A person's own
  list is saved with `POST /api/account/themes` (`themes`, `theme_id`,
  `builtins`; `themes: null` goes back to the defaults) and the one in use with
  `POST /api/account/theme`; an admin sets what people without their own list
  see with `GET` and `POST /api/admin/theme-defaults`.
  The Appearance screen has "My themes" for everyone and "Defaults for everyone"
  for an admin; it can add, duplicate, rename, delete and edit colors, and shows
  the contrast check.

### Shortcuts, undo, freshness

- **UI-41** Every keyboard shortcut MUST be an action in the one list
  (`Shortcuts.register`) with an id, a language-key label, default keys and a
  context: `page` (anywhere except while typing in a field or with a dialog open),
  `editing` (a name being edited in place) or `dialog`. Keys are written
  identically everywhere, modifiers in the order `Mod`, `Ctrl`, `Alt`, `Shift`,
  where `Mod` is Cmd on a Mac and Ctrl elsewhere; `keys` may be `{mac, other}`.
  Two actions may share keys only in different contexts. A person's changes
  (only what they changed; `""` is switched off) come from `/api/me`
  (`shortcuts`) and are saved with `POST /api/account/shortcuts`. The shipped
  actions and defaults are:

  | id | Keys | Context |
  |---|---|---|
  | `search` | `/` | page |
  | `help` | `?` | page |
  | `undo` | `Mod+Z` | page |
  | `redo` | Mac `Mod+Shift+Z`; elsewhere `Mod+Y`, `Mod+Shift+Z` | page |
  | `edit_save` | `Enter` | editing |
  | `edit_cancel` | `Escape` | editing |
  | `close_dialog` | `Escape` | dialog |

  Setting `shortcuts.heading` to `""` removes the screen, the list and its
  button; the keys keep working with their defaults.
- **UI-42** Anything a person does that can be undone MUST go through `Undo`:
  `Undo.run({label, do, undo})` for an action not yet done, or
  `Undo.record({label, undo, redo})` for one that already happened. Optional
  `toast: true` (say what happened, with an Undo button), `merge: "key"` (repeats
  within 1500 ms fold into one step) and `screen: null` (do not go back to the
  screen it happened on). History holds at most 100 steps, in memory only, so a
  reload (and sign-out, which reloads) clears it. Steps await before the next is
  taken; each remembers its screen and undoing from elsewhere goes back there
  first. Text fields keep the browser's own undo while they have focus. A rename
  is the worked example and checks the name it expects to find (409 on a mismatch,
  worded by `undo.conflict`).
- **UI-43** Static assets MUST never be stale (UI-49). A tab left open is kept
  honest by `Fresh`: on returning to a hidden tab, and no more often than every
  5 minutes, it asks `/api/me` again; no session sends the page to
  `/signed-out/ended`; otherwise it re-shows the maintenance and announcement
  banners and checks the build.
- **UI-44** Every API reply names the build that answered in `X-App-Version`.
  When it differs from the build the page was loaded from (neither being
  `dev`), the next move to another screen MUST be a real page load onto the path
  asked for. If the person stays put, a toast offers Reload after 60 s, once.
  Nothing reloads while a modal is open or a screen has registered a hold
  (`Fresh.holdWhile`: an upload in progress, unsaved settings).
- **UI-45** Live reload (`live.js`) is offered only when the server mounted
  `GET /api/live` (`server.live_reload`, see `09-config.md`); the first request
  finds out and a 404 ends it. The page asks `?boot=<id>&since=<n>` and the
  server holds the request up to 25 s (long poll) until the static tree changes.
  A hidden tab asks nothing and asks once when shown. A stylesheet-only change
  is swapped in place (the new `<link>` loads before the old leaves); any other
  change reloads at once on a build whose version is `dev`, and on a stamped
  build is left to `Fresh` (UI-44). A changed `boot` means the server
  restarted: reload on `dev`. A request is abandoned after 30 s and retried
  after 1 s.

### Serving the assets

- **UI-46** Text assets (`.html .htm .css .js .mjs .json .svg .txt .map .xml
  .webmanifest .yaml .yml`) MUST be read on every request and sent with
  `Cache-Control: private, no-cache`, a weak ETag of the bytes, and
  `Vary: Accept-Encoding`. `If-None-Match` is compared before compressing and
  an unchanged file answers 304 with no body; otherwise the body is gzipped when
  the request accepts it, at the fastest level. There are no content hashes, no
  `?v=` strings and no build step to keep in sync: a deploy is live on the next
  load.
- **UI-47** Every other file (images, fonts) gets `Cache-Control: public,
  max-age=604800` (7 days) and `Vary: Accept-Encoding`, ungzipped.
- **UI-48** The server MUST NOT serve: a path with a `..` segment, a path
  that resolves outside the static root, or any file whose path has a segment
  starting with `.`, except under `.well-known/`. Startup refuses a static
  directory that would hand out a secret (`09-config.md`, CFG-33).
- **UI-49** There is no blanket fallback to `index.html`. The server answers
  `index.html` for a path only if `index.html` declares it with `data-path`
  (read again whenever the file changes, so a pruned feature needs nothing
  registered), or it is one of `signed-out/invalid`, `signed-out/expired`,
  `signed-out/ended`; any other path with no file is a real 404 (a browser gets
  the error page, a script or stylesheet request gets plain `Not found`).
- **UI-50** Pages whose URL holds a credential (`/login/<credential>`,
  `/join/<credential>`) and the docs pages are served by their own routes with
  `Cache-Control: no-store, private`, no ETag, and `Referrer-Policy:
  no-referrer`. The docs pages also send `X-Robots-Tag: noindex`. While
  `auth.invite_links` is off, `/join/<credential>` is the error page.
- **UI-51** `robots.txt` MUST disallow everything (`User-agent: *`, `Disallow:
  /`); the app is private. Every response also carries `X-Robots-Tag: noindex,
  nofollow`.
- **UI-52** The Content-Security-Policy MUST stay tight: `default-src 'self'`,
  `script-src 'self'`, `style-src 'self'`, `img-src 'self' data:`, `font-src
  'self'`, `connect-src 'self'`, `object-src 'none'`, `base-uri 'self'`,
  `form-action 'self'`, `frame-ancestors 'none'`. No inline `<script>` or `<style>`, no `style=` attribute in the markup, no
  third-party origin. A library is
  vendored, not allowed through the policy.

### Docs pages

- **UI-53** `GET /docs/api` and `GET /docs/mcp` serve `docs.html` (public; the
  Markdown it fetches needs a sign-in). `docs.js` reads its own path, fetches
  `/api/api.md` or `/api/mcp.md`, renders it with `marked`, sanitizes the result
  with `DOMPurify` before it touches the page, and rebuilds the heading anchors
  and the cross-links between the two files so each works on this page. Any other
  `/docs/` path shows `docs.failed`. The tab title follows `nav.page_title`.
  The Account cards link here only when `app.repo` is not set; with it they link
  to the repository's own rendering. Feature `openapi|mcp`.

### Libraries and the hard UI rules

- **UI-54** Third-party libraries MUST be vendored in `static/vendor/` as plain
  files, committed with the app: Bootstrap 5.3.8 (`bootstrap.min.css`,
  `bootstrap.bundle.min.js`, which includes Popper), Bootstrap Icons 1.13.1
  (`bootstrap-icons.min.css` with `fonts/bootstrap-icons.woff2` and `.woff`
  beside it), qrcode-generator 1.4.4 (`qrcode.js`), and for the docs pages marked
  15.0.12 (`marked/marked.min.js`) and DOMPurify 3.2.6
  (`dompurify/purify.min.js`). Bootstrap's own color-mode script is not
  included.
- **UI-55** The hard rules every screen, card and dialog follows:
  1. Bootstrap for everything it has: layout is its grid, spacing and display
     are its utilities, components are its components. `style.css` holds only the
     color tokens, the shell, touch sizes and the inside of a few components
     (the calendar's seven days, a theme's preview, the `?` key list).
  2. Mobile first: the base is a 375 px phone; wider screens only add, with
     breakpoint classes or `min-width` queries. The one `max-width` query allowed
     is a phone-only form of a component and has the word `phone-only` in the
     comment right above it.
  3. A table takes the most room on its screen and sits in a `.table-responsive`
     (UI-26); no `grid-template-columns` outside the components above.
  4. Icons are Bootstrap Icons (`<i class="bi bi-NAME" aria-hidden="true">`),
     never emoji. Another icon only when Bootstrap Icons has none, with a
     one-line comment.
  5. URLs are paths (UI-8).
  6. `hidden` MUST beat Bootstrap's `!important` display utilities
     (`[hidden] { display: none !important; }` after Bootstrap's CSS); buttons are
     sized by Bootstrap's classes, never by hand.
  The first, second, third and fifth are checked by tests in each template
  (`static/frontend_rules_test.go`, `app/tests/test_frontend_rules.py`); the
  rest are checked by eye at 375, 1440 and 1920 px.
- **UI-56** Every screen MUST work by keyboard and be announced: skip link,
  `aria-label`s from language keys (`data-i18n-attr`), focus moved to the
  screen on a screen change (UI-11), `role="status"` on banners.

### Brand, About, announcement

- **UI-57** The app's name, color and icon are worked out from `app.name`,
  `app.accent`, `app.initials` and `app.look` (`09-config.md`), never from
  files to replace. The server MUST serve, as always-fresh text-style responses
  (`Cache-Control: private, no-cache` with an ETag), these paths:
  `/favicon.ico`, `/icon.svg`, `/icon-192.png`, `/icon-512.png`,
  `/apple-touch-icon.png`, `/site.webmanifest` and `/js/brand.js`. They are
  made on first ask and kept until a setting or `static/icon.png` changes.
- **UI-58** Brand values: `look` is `style1` (the default) or
  `style2`. `accent` empty takes the look's palette color
  chosen by FNV-1a 32-bit of the lowercased, trimmed name modulo ten (the same
  ten colors per look in both templates); `app.accent` is `#rrggbb`. `initials`
  empty takes the first letters of the name's first two words, where a capital
  inside a word starts a new one (`Todo board` and `TodoBoard` are both `TB`,
  `inventory` is `I`), `A` if none; uppercased, at most three characters.
  `/js/brand.js` is: one comment line (its wording differs by template),
  `const Brand = {name, initials, accent, look, ink, second, second_dark};` (JSON,
  with `<`, `>` and `&` escaped in Python), and
  `document.documentElement.setAttribute( "data-look" , Brand.look );`. `ink`
  is the initials' color on the icon and `second` and `second_dark` the Mono
  theme's second color in light and dark mode.
- **UI-59** The web manifest is `{name, short_name}` both the app name,
  `start_url` `/`, `display` `standalone`, `theme_color` the accent,
  `background_color` `#ffffff`, and three icons (`/icon-192.png` 192x192,
  `/icon-512.png` 512x512, `/icon.svg` any size).
- **UI-60** An app with a real logo puts a square PNG at `static/icon.png`
  (512 px or larger); every icon path then serves it instead of the monogram (a
  file that is not a PNG is ignored). See Implementation notes for how each
  template resizes it. Without that file the monogram replaces any other icon
  the app has (an old `favicon.ico`, a `static/favicon.svg`, `misc/icon/`) with
  no error, so an update that brings the brand routes into an older app MUST
  make `static/icon.png` from the app's own icon first: `webserver-upgrade`'s
  `prepare` stages one (an SVG rendered at 512 px, or a square PNG of 512 px or
  more copied) and reports `NOT kept` when it cannot.
- **UI-61** The on-page name is `app.title` in `language.yaml` (written at
  scaffold time); `app.name` drives the icon, manifest, startup log, backups and
  the MCP server name, not the page text.
- **UI-62** The About screen (`about.js`, feature `about`) appears only while
  `app.show_about` is true (`show_about` in `/api/me`). It shows `app.description`
  (hidden when empty), the running version, and links to `app.repo` (the source),
  the OpenAPI reference (`openapi_url`) and the MCP reference (`mcp_url`, only
  while `mcp_enabled` and API keys are on). A link and its row are hidden when
  there is nowhere to go. It asks the server for nothing: all four arrive in
  `/api/me`.
- **UI-63** The announcement banner shows `announcement` from `/api/me`
  (`server.announcement`, at most 500 characters, plain text) on every signed-in
  screen until dismissed. Dismissing stores the text itself in `localStorage`
  under `announcement-dismissed`, so the next different message shows however
  the last one went; the banner is re-evaluated whenever `Fresh` asks `/api/me`
  again. The maintenance banner (`maintenance` in `/api/me` is `read_only` or
  `full`) says so on every screen with `maintenance.read_only_banner` or
  `maintenance.full_banner`.
- **UI-64** Signed-out screens: the signed-out card shows `signed_out` text,
  the reason banner for `/signed-out/invalid`, `/signed-out/expired` or
  `/signed-out/ended` when its language key is non-empty, and the password form
  while the owner has passwords on (`Password.initLogin`). A login link only
  shows a confirmation card (`login_confirm`); the link is spent by the button's
  POST, so a link preview cannot use it, and a signed-in person is warned they
  are about to switch accounts. A `400` on that POST goes to
  `/signed-out/invalid`; anything else leaves the link unspent and shows the
  error.

## Wire formats

- Page-side routes (served by the static server, not in `api.json`): `GET /`,
  every `data-path` in `index.html`, `GET /signed-out/{invalid,expired,ended}`,
  `GET /login/<credential>`, `GET /join/<credential>`, `GET /docs/api`,
  `GET /docs/mcp`, `GET /robots.txt`, the brand paths of UI-57, and everything
  under `/css/`, `/js/`, `/vendor/`.
- `/api/me` fields the frontend reads: `authenticated`, `csrf_token`,
  `display_name`, `role`, `is_owner`, `auth`, `account_role`, `version`,
  `announcement`, `maintenance`, `shortcuts`, `login_link`, `show_about`,
  `description`, `repo`, `openapi_url`, `mcp_url`, `mcp_enabled`, and the
  switches `files_enabled`, `api_keys_enabled`, `invite_links_enabled`,
  `webhooks_enabled`, `logs_enabled`, `logs_ui_clicks`, `passwords_enabled`,
  `password_blocked`, `two_factor_enabled`. Exact schema: `Me` in `api.json`.
- `GET /api/live?boot=<string>&since=<int>` answers `{"boot": string, "stamp":
  int, "changed": [path] | null}` with `Cache-Control: no-store`. `changed` is
  the paths (relative to the static root, `/`-separated) of the latest change,
  present only when the page is exactly one stamp behind; otherwise `null`. The
  stamp starts at 0 and rises by one per change; `boot` is new on every process
  start. Files whose name starts with `.` are ignored; the tree is scanned every
  300 ms by modification time and size.
- `GET /api/language`: the `language.yaml` tree as JSON.

### Script inventory

Every file in `static/js/`, one line each. Rows marked with a feature are
removed with it.

| File | Global | What it does |
|---|---|---|
| `brand.js` | `Brand` | Generated by the server (UI-58); not a file in `static/`. |
| `theme.js` | `Theme`, `ThemePalettes` | Themes, derived colors, contrast check, first paint (UI-36 to UI-40). |
| `dom.js` | `Dom` | DOM, dialog, toast, editable-cell and scroll helpers (UI-23, UI-24). |
| `qr.js` | `Qr` | Draws and toggles QR codes with `vendor/qrcode.js`. |
| `login_links.js` | `LoginLinks` | The "works N times / expires" choices and how a link is described. |
| `i18n.js` | `I18n` | Loads `/api/language`, resolves keys, stamps `data-i18n` (UI-29, UI-30). |
| `undo.js` | `Undo` | Undo and redo history, toast with an Undo button (UI-42). |
| `shortcuts.js` | `Shortcuts` | Action registry, key matching, the Shortcuts screen and `?` list (UI-41). `shortcuts` |
| `api.js` | `Api` | Every server call, CSRF, error mapping, `X-App-Version` (UI-21). |
| `track.js` | `Track` | Browser half of the activity log (UI-28). `logs` |
| `nav.js` | `Nav` | Path-based screen switching, sidebar, titles (UI-8 to UI-14). |
| `pager.js` | `Pager` | Paged, sortable, searchable tables with Load more (UI-25). |
| `keys.js` | `Keys` | API keys card and the All API keys screen. `api_keys` |
| `portal.js` | `Portal` | The owner's ProjectPortal card on the API keys screen. `api_keys` |
| `mcp.js` | `Mcp` | The MCP setup card. `mcp` |
| `sessions.js` | `Sessions` | "Where you are signed in" card and an admin's view of one account's sessions. `sessions` |
| `files.js` | `Files` | The Files screen: chunked, resumable uploads, rename, download, delete. `files` |
| `about.js` | `About` | The About screen (UI-62). `about` |
| `join.js` | `Join` | The page an invite link opens: name, match, PIN, create or claim. `invite_links` |
| `pin.js` | `Pin` | The PIN card on Account. `invite_links` |
| `password.js` | `Password` | The password form on the signed-out page and the set-password card. `passwords` |
| `two_factor.js` | `TwoFactor` | The code step during sign-in and the two-factor card. `two_factor` |
| `invites.js` | `Invites` | The invite links screen. `invite_links` |
| `logs.js` | `Logs` | The Logs screen: day calendar, search, detail. `logs` |
| `jobs.js` | `Jobs` | The Jobs screen, kept current through `Changes.watch( "jobs" )` while shown. `jobs` |
| `changes.js` | `Changes` | Live screens: `Changes.watch( topic , { screen , refresh , hold } )`, one stream per tab. |
| `webhooks.js` | `Webhooks` | The Webhooks screen: endpoints and deliveries. `webhooks` |
| `settings.js` | `Settings` | The Settings screen (`09-config.md`, CFG-37 onward). `settings` |
| `instances.js` | `Instances` | The Instances screen, Open, and Back to Instances for the seat (`14-instances.md` INST-41). |
| `themes_editor.js` | `ThemeEditor` | The Appearance screen. `appearance` |
| `fresh.js` | `Fresh` | What changed while the tab was open (UI-43, UI-44). |
| `live.js` | `Live` | Frontend change without pressing refresh (UI-45). |
| `app.js` | `App` | Start-up, signed-out and signed-in rendering, Account and Users screens, banners. |
| `docs.js` | `DocsPage` | The `/docs/api` and `/docs/mcp` pages, loaded by `docs.html` only. `openapi\|mcp` |

Other files in `static/`: `index.html`, `docs.html`, `css/style.css`,
`css/docs.css`, `robots.txt`, `vendor/` (UI-54).

## State and flows

Nothing here is stored by the frontend except, in `localStorage`: `theme`,
`theme.builtins`, `sidebar-collapsed` and `announcement-dismissed`. Everything
else is the server's.

```
GET page --> App.init
   I18n.load (/api/language) --> I18n.apply --> Shortcuts.init
   Api.me (/api/me)
     /login/<cred>  --> confirmation card --POST /api/login--> / (or code step)
     /join/<cred>   --> Join.init
     not signed in  --> signed-out card (+ password form)
     signed in      --> each screen's init (in parallel, allSettled)
                        --> Nav.init (offers what was un-hidden)
                        --> Fresh.init, Live.init
```

```
tab hidden --> shown (>= 5 min since last)   Fresh.check --> /api/me
any API reply  X-App-Version != page's        Fresh.notice --> next screen change reloads
/api/live      change in static/              css: swap in place; else reload (dev) or Fresh
```

## Implementation notes

| | Go | Python |
|---|---|---|
| Static server | `server/static/static.go` (`Server.Handler`, `IsScreen`, `sendText`) | `app/core/static_files.py` (`StaticServer.endpoint`, `screen_paths`, `_send`) |
| Static source | `fs.FS`: `./static` on disk, else the copy embedded in the binary (`server/assets`); a symlink pointing out of the tree is refused by `os.Root` | `server.static_dir` if it exists, else the `static/` bundled beside `app/`; no embedding; the resolved path must stay under the root |
| ETag | weak, FNV-64a of the bytes, hex | weak, BLAKE2b with an 8-byte digest, hex |
| gzip | `compress/gzip`, `BestSpeed` | `gzip.compress`, level 1 |
| Binary files | Fiber `SendFile`, `MaxAge` 7 days, byte ranges | `FileResponse`, explicit `public, max-age=604800` |
| `.well-known` allowed | yes | yes |
| Credential pages | `ServeIndex` and routes set `no-store, private`, `no-referrer` | `serve_login_page`, `serve_join_page`, `serve_docs_page` |
| Brand | `server/brand/` (`brand.go`, `icon.go`, `handler.go`); own `static/icon.png` is decoded and rescaled for every size | `app/core/brand.py`, `app/core/brand_glyphs.py`, `app/routes/brand.py`; own `static/icon.png` is read from the static directory on disk and sent as is for every size (no imaging library): the browser scales it; `favicon.ico` holds that one picture; a non-PNG is ignored |
| Initials (by design: Python draws the icon from built-in outlines of `A-Z0-9` with no imaging library; Go has a font for any script; see each skill's `references/deviations.md`) | `app.initials` accepts one to three letters or digits of any script; derived initials are the first rune of each of the first two words, uppercased | `A-Z0-9` only (`[A-Za-z0-9]{1,3}`); a derived initial outside `A-Z` is written without its accent, a word starting with a letter with no such form is skipped |
| Live reload | `server/livereload/livereload.go`; on in `auto` only when version is `dev` **and** the static files are on disk (`LiveReloads( version , static_dir )`); skips files whose name starts with `.` | `app/core/live_reload.py`; in `auto` on whenever version is `dev` (the static tree is always on disk); skips dot files and dot directories; the poll task starts on the first request |
| Language | `server/language`; parse with `yaml.v3`, `Replace` also exists; embedded copy as fallback | `app/core/language.py`; `yaml.safe_load`; the bundled `config/language.yaml` as fallback |
| `static/` and `language.yaml` | one copy in `webserver-frontend/template/`, which both scaffolds copy into the app, so their text has to be true of both (`settings.apply_scripts_help` names the `scripts/` and `docker/` folders, not `scripts/build.sh`, which only Go has) | the same |
| Frontend tests | `server/static/static_test.go`, `frontend_rules_test.go`, `theme_test.go` | `app/tests/test_static_files.py`, `test_frontend_rules.py`, `test_themes.py`, `test_theme_routes.py` |
| Scripts | `scripts/check_themes.js` (Node) holds built-in themes to the contrast pairs | same file |

Both templates serve the same 32 language groups (UI-34), but the wording
inside them differs in places (for example the keys named in the two rows above).

## Why

The reasoning and how-to for each group is in `../guides/frontend.md`:

- No build step, vendored libraries, the language contract, JS file conventions
  and the hard rules: "Hard rules", "No build step, ever", "Adding a
  third-party library", "The language.yaml contract", "JS file conventions".
- Bootstrap use, the shell, desktop layout, nothing moves under the reader:
  "Bootstrap", "The shell every page shares", "Desktop layout", "Nothing moves
  under the reader".
- Undo and redo: "Undo and redo".
- Activity tracking: "Activity tracking and the Logs screen".
- Long lists, error references, the Settings screen, themes: "Long lists",
  "Error references", "The Settings screen", "Themes".
- Screens a viewer sees and the paths rule: "What every screen gets", "Sign-in
  screens".
- Brand, tokens and the two looks: "The brand: one color and a monogram",
  "Tokens: no one-off values", "The look: style1 or style2", "Before calling a
  screen done".
- Always-fresh assets and caching: the module comment of `static.go` and
  `static_files.py`, and `05-http.md`, Why (static caching).

- **A live screen is two lines (LIVE-8).** One where the change happens, after it
  is saved (tell the topic, in the scope it happened in; never blocks), and one
  on the screen, in its `init()`, where `refresh` is the function that already
  loads the list. The Jobs screen is the worked example:

  ```js
  Changes.watch( "orders" , { screen: "orders" , refresh: () => this.refresh() } );
  ```

- **What `changes.js` does, so a screen does not have to (UI-28 inventory,
  LIVE-8):**
  - One event stream per tab, at `GET /api/changes?topics=jobs,orders`, carrying
    every topic the tab watches. A browser allows about six connections per
    server over HTTP/1.1, so a stream per screen would run out. The server sends
    a page only the topics it asked for.
  - A burst is one refresh: at most one per `waitMs` (1 s) per watcher, and the
    last nudge always gets one. Two nudges arriving while a refresh is running
    make one more refresh after it.
  - `screen` is the watcher's `data-view`. While that screen is not showing,
    nothing is read; it is marked, and refreshed when it is opened. Leave
    `screen` out for something that is always on the page (a badge, a count).
  - `hold: () => bool` holds a refresh off while it would get in the way: a row
    being edited, an open form. It is tried again after `waitMs`.
  - A hidden tab closes its stream after 30 seconds, and reopens it when shown.
    Every connection starts with `event: changed`, which marks every watcher, so
    whatever happened in between is read once.
  - If the server refuses the stream (signed out, or over the per-scope limit),
    it tries again a minute later. Until then every watcher counts as changed
    when its screen is opened, which is how the screens behaved before.
  - `watch` returns a function that stops watching, for a watcher that does not
    live as long as the page.
- **A key's list, and ending sessions from the page (AUTH-9, AUTH-13).** A key has
  no device of its own, so nothing in its list is current and revoke-others signs
  every browser out. Ending this device is refused with a 400, because ending it
  here would leave the browser holding a dead cookie; log out does that properly.
  Ending any other session is never undoable (it is the button for a lost phone),
  so the page asks first and it stays done, like revoking a key. An admin can look
  at someone's sessions from the Sessions button on the Users screen, where
  `revoke-access` would end everything. Addresses go to the owner and to service
  accounts (the owner's portal) only; the activity log keeps them from other
  admins too.
- **A link's state on the screens (AUTH-19, AUTH-21).** An account's live link
  shows on its row in Users (uses so far, limit, expiry, last use) and on its own
  Account screen, each with a Cancel link button. An API key may cancel and make
  links too; a link a key made dies with the key.
