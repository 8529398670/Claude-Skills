# How the app looks

Read this before adding a screen, card, dialog or any page the server sends.
A new app should look finished from its first run, and a screen added later
should look like it was always there. Most of that is already built: these
rules are about using it rather than working around it.

The rules themselves are in `../../webserver-spec/spec/10-frontend.md`
(UI-36 to UI-40 themes, UI-55 and UI-56 hard rules, UI-57 to UI-60 brand). The
mechanics live in [frontend.md](frontend.md#the-shell-every-page-shares), what
every screen gets in [frontend.md](frontend.md#what-every-screen-gets), colors
and themes in [frontend.md](frontend.md#themes).

## The brand: one color and a monogram

Every app has its own icon and accent color from the first run, worked out by
`app/core/brand.py` (served by `app/routes/brand.py`) from `app.name`,
`app.accent`, `app.initials` and `app.look` in `config.yaml` (UI-57, UI-58).
The palettes are `brand.PALETTES`, the same ten colors per look as go-webserver. `app.accent`, `app.initials` and `app.look`
are `[live]`: change them on the Settings screen and the next page load has the
new icon and color. The icon paths, the manifest and `/js/brand.js` are UI-57
to UI-59; nothing for them lives in `static/`.

`/icon.svg` draws the initials as Go Bold outlines (`app/core/brand_glyphs.py`)
on a rounded square, so it needs no font on the viewer's machine and matches a
Go app's. `app.initials` is one to three of A-Z and 0-9 ("Émile" gives E). `/favicon.ico` holds 16, 32 and 48 px;
`/apple-touch-icon.png` is 180 px, full square (iOS rounds it).

**Every HTML page links all of them.** `index.html`, `docs.html` and the error
page (`app/core/error_page.py`) carry the same five `<link>` lines; a new page the
server sends copies them:

```html
<link rel="icon" href="/icon.svg" type="image/svg+xml" />
<link rel="icon" href="/favicon.ico" sizes="48x48" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
<link rel="manifest" href="/site.webmanifest" />
<script src="/js/brand.js"></script>   <!-- before theme.js -->
```

**A real logo** (UI-60): put a square `static/icon.png`, 512 px or larger, in
place. Every icon path answers it as it is (the app has no imaging library to
resize it; browsers scale it), and `/icon.svg` shows it. Nothing else changes.

**Drawn in plain Python.** The PNGs are filled and written by
`app/core/brand.py` itself, with no imaging library. Drawing them takes most of
a second, so it runs once per change of setting, off the event loop.

**JSON has no icon.** A browser opening an `/api/...` URL shows its generic
icon, because the reply is JSON, not a page with a `<head>`. That is expected;
do not wrap API replies in HTML to fix it.

**The accent is the Mono theme.** `theme.js` builds the Mono theme from
`Brand.accent` and `Brand.second` (light) and `Brand.second_dark` (dark), so
in Mono the buttons match the tab icon; Default stays blue and teal. Text
colors are still worked out by `theme.js` until they read. `test_every_accent_is_readable` (`app/tests/test_brand.py`)
runs `scripts/check_themes.js` over every color of both palettes; a color added to
`brand.PALETTES` has to pass it. A hand-set `app.accent` is not checked: the
Appearance screen shows any pair that falls short.

In full: `../../webserver-spec/guides/frontend.md`, "The brand: one color and a monogram" (what the server makes, the five `<link>` lines, why JSON has no icon).

## Tokens: no one-off values

`style.css` defines every value a rule needs, and a screen uses the token,
never a number of its own: colors are the `--app-*` tokens at the top of
`style.css`, set by the theme ([frontend.md](frontend.md#css-structure)); space
is `--app-space-1` to `--app-space-7` (in markup, Bootstrap's `p-*`, `m-*`,
`gap-*`); corners are `--app-radius-sm`, `--app-radius`, `--app-radius-lg` and
`--app-radius-pill`; depth is `--app-shadow-sm`, `--app-shadow` and
`--app-shadow-lg`; motion is `--app-duration` and `--app-ease`. Buttons take
their corners from the theme (`--app-btn-radius`).

In full: `../../webserver-spec/guides/frontend.md`, "Tokens: no one-off values" (the full token table and what a new rule must not contain).

## The look: style1 or style2

`app.look` picks one of two looks (UI-58). `brand.js` sets `data-look` on
`<html>` and `style.css` swaps the token values (the `[data-look="style2"]`
rules), so a screen is written once and looks right in either. A rule that
moves something adds a `[data-look="style2"]` rule that does not.
`prefers-reduced-motion` is handled by the block at the end of `style.css`.

In full: `../../webserver-spec/guides/frontend.md`, "The look: style1 or style2" (the rules both looks follow).

## The shell and the tab title

- **Every screen is a `.view` in `index.html`**, inside the one
  navbar and sidebar ([frontend.md](frontend.md#the-shell-every-page-shares)).
  Never a separate HTML page for something the shell can hold.
- **No page heading.** A screen starts with its description or first card,
  never a heading that names it: the sidebar already does (UI-11).
- **The navbar shows the brand**: `/icon.svg` beside `app.title`
  (`.app-brand`, `.app-brand-mark`).
- **The tab title** is `nav.page_title` (UI-11). `nav.js` sets it for screens,
  `docs.js` for the docs pages, and `app/core/error_page.py` for the error page. A
  new page sets it the same way.
- **A page the server sends** (like the error page) links the brand files
  above, loads `brand.js` and `theme.js`, uses `style.css`, and shows the
  mark (`.app-brand-mark-lg` on a page with nothing else).

## Before calling a screen done

UI-55 and UI-56. Empty, loading and failed states say something
(`data-empty`, `.app-loading`, the error banner), never a blank area.

In full: `../../webserver-spec/guides/frontend.md`, "Before calling a screen done" (the full checklist).
