# How the app looks

Read this before adding a screen, card, dialog or any page the server sends.
A new app should look finished from its first run, and a screen added later
should look like it was always there. Most of that is already built: these
rules are about using it rather than working around it.

The rules themselves are in `../../webserver-spec/spec/10-frontend.md`
(UI-36 to UI-40 themes, UI-55 and UI-56 hard rules, UI-57 to UI-61 brand). How
to build screens on the shared frontend is
`../../webserver-spec/guides/frontend.md`, and this skill's `frontend.md` says
how the files are served.

## The brand: one colour and a monogram

Every app has its own icon and accent colour from the first run, worked out by
`src/brand.rs` from `app.name`, `app.accent`, `app.initials` and `app.look` in
`config.yaml` (UI-57, UI-58). Nothing for it lives in `static/`.

- **The paths** are `/favicon.ico` (16, 32 and 48 px), `/icon.svg`,
  `/icon-192.png`, `/icon-512.png`, `/apple-touch-icon.png` (180 px, a full
  square), `/site.webmanifest` and `/js/brand.js`. All of them answer
  `private, no-cache` with a tag.
- **The monogram** is drawn from `src/brand_glyphs.txt`, which holds the
  outlines of A to Z and 0 to 9 from Go Bold, and written as PNG by the `png`
  crate. There is no font on the viewer's machine and no imaging library.
  `app.initials` is one to three of A-Z and 0-9; with it empty, the
  initials of the first two words of the name are used (`Todo board` and
  `TodoBoard` are both `TB`), and `A` when nothing is left. A letter that is
  not in A-Z or 0-9 is written without its accent, and a letter with no outline
  is skipped.
- **The accent** is `app.accent` when it is set. Otherwise it is one of ten
  colours of the chosen look (`PALETTE_STYLE1`, `PALETTE_STYLE2`), picked by a
  hash of the name. The ink on it is held to a contrast of 7 by the test
  `every_palette_color_has_readable_ink` in `src/brand/tests.rs`.
- **A real logo** (UI-60): put a square `static/icon.png`, 512 px or larger,
  in place. Each icon size is made from it with a box filter, and `/icon.svg`
  wraps it. A file that is not a PNG is ignored.
- **Every HTML page links all of them.** `static/index.html`, `docs.html` and
  the server's error page (`src/error_page.rs`) carry the same five lines. A
  new page the server sends copies them:

  ```html
  <link rel="icon" href="/icon.svg" type="image/svg+xml" />
  <link rel="icon" href="/favicon.ico" sizes="48x48" />
  <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
  <link rel="manifest" href="/site.webmanifest" />
  <script src="/js/brand.js"></script>   <!-- before theme.js -->
  ```

- **JSON has no icon.** A browser opening an `/api/...` URL shows its generic
  icon, because the reply is not a page. That is expected.
- **The accent is the Mono theme.** `theme.js` builds the Mono theme from
  `Brand.accent` and `Brand.second`, so in Mono the buttons match the tab icon.
  A hand-set `app.accent` is not checked here: the Appearance screen shows any
  pair that falls short. `scripts/check_themes.js` holds every built-in theme
  to a readable contrast; run it with `node scripts/check_themes.js`.

`app.accent`, `app.initials` and `app.look` are `[live]`: change them on the
Settings screen and the next page load has the new icon and colour.
`app.look` is `style1` or `style2`.

## Tokens: no one-off values

`style.css` defines every value a rule needs, and a screen uses the token,
never a number of its own: colours are the `--app-*` tokens at the top of
`style.css`, set by the theme; space is `--app-space-1` to `--app-space-7` (in
markup, Bootstrap's `p-*`, `m-*`, `gap-*`); corners are `--app-radius-sm`,
`--app-radius`, `--app-radius-lg` and `--app-radius-pill`; depth is
`--app-shadow-sm`, `--app-shadow` and `--app-shadow-lg`; motion is
`--app-duration` and `--app-ease`. Buttons take their corners from the theme
(`--app-btn-radius`). The full table is in
`../../webserver-spec/guides/frontend.md`, "Tokens: no one-off values".

## The look: style1 or style2

`brand.js` sets `data-look` on `<html>` and `style.css` swaps the token values
(the `[data-look="style2"]` rules), so a screen is written once and looks right
in either. A rule that moves something adds a `[data-look="style2"]` rule that
does not. `prefers-reduced-motion` is handled by the block at the end of
`style.css`.

## The shell and the tab title

- **Every screen is a `.view` in `index.html`**, inside the one
  navbar and sidebar. Never a separate HTML page for something the shell
  can hold.
- **No page heading.** A screen starts with its description or first card,
  never a heading that names it: the sidebar already does (UI-11).
- **The navbar shows the brand**: `/icon.svg` beside `app.title`.
- **The tab title** is `nav.page_title` in `language.yaml` (UI-11). A new
  page the server sends sets it the same way.
- **A page the server sends**, like the error page, links the brand files
  above, loads `brand.js` and `theme.js`, uses `style.css`, and shows the mark
  (`.app-brand-mark-lg` on a page with nothing else).

## Before calling a screen done

UI-55 and UI-56. Empty, loading and failed states say something (`data-empty`,
`.app-loading`, the error banner), never a blank area. The full checklist is in
`../../webserver-spec/guides/frontend.md`, "Before calling a screen done".
