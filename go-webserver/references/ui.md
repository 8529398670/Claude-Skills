# How the app looks

Read this before adding a screen, card, dialog or any page the server sends.
A new app should look finished from its first run, and a screen added later
should look like it was always there. Most of that is already built: these
rules are about using it rather than working around it.

The mechanics live elsewhere: the shell and the screens in
[frontend.md](frontend.md#the-shell-every-page-shares), what every screen gets
in [frontend.md](frontend.md#what-every-screen-gets), colors and themes in
[frontend.md](frontend.md#themes).

## The brand: one color and a monogram

Every app has its own icon and accent color from the first run, worked out by
`server/brand` from four settings in `config.yaml`:

| Setting | Empty means | Set it to |
|---|---|---|
| `app.name` | (required) | the name in the tab, navbar and manifest |
| `app.accent` | a color from app.look's palette in `brand.Palettes`, picked by a hash of `app.name`: the same name always gets the same color | `#rrggbb` |
| `app.initials` | the first letters of the name's first two words ("TodoBoard" and "Todo board" are TB, "inventory" is I) | one to three letters or digits |
| `app.look` | `style1` | `style1` or `style2`: the palette and the look below |

`app.accent`, `app.initials` and `app.look` are `[live]`: change them on the Settings
screen and the next page load has the new icon and color.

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
page (`server/errorpage`) carry the same five `<link>` lines; a new page the
server sends copies them:

```html
<link rel="icon" href="/icon.svg" type="image/svg+xml" />
<link rel="icon" href="/favicon.ico" sizes="48x48" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
<link rel="manifest" href="/site.webmanifest" />
<script src="/js/brand.js"></script>   <!-- before theme.js -->
```

**They are revalidated, not cached for a week.** Like every text asset they
are `private, no-cache` with an ETag, so a new color or logo shows on the
next load and an unchanged one costs a 304.

**A real logo.** Put a square `static/icon.png`, 512 px or larger, in place.
Every size is made from it, and `/icon.svg` shows it. Nothing else changes.

**JSON has no icon.** A browser opening an `/api/...` URL shows its generic
icon, because the reply is JSON, not a page with a `<head>`. That is expected;
do not wrap API replies in HTML to fix it.

**The accent is the Default theme.** `theme.js` builds the Default theme from
`Brand.accent` and `Brand.second` (light) and `Brand.second_dark` (dark), so
the buttons match the tab icon. Text colors are still worked out by
`theme.js` until they read. `TestEveryAccentIsReadable` (server/brand) runs
`scripts/check_themes.js` over every color of both palettes; a color added to
`brand.Palettes` has to pass it. A hand-set `app.accent` is not checked: the
Appearance screen shows any pair that falls short.

## Tokens: no one-off values

`style.css` defines every value a rule needs. Use the token, never a number
of your own:

| Kind | Tokens |
|---|---|
| Color | `--app-*` at the top of `style.css`, set by the theme ([frontend.md](frontend.md#css-structure)) |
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

style1 is soft and pastel; style2 is clean and neutral.

`app.look` picks one of two looks. Both use the same tokens and the same
markup; `brand.js` sets `data-look` on `<html>` and `style.css` swaps the
token values (the `[data-look="style2"]` rules), so a screen is written once
and looks right in either.

| | `style1` (default) | `style2` |
|---|---|---|
| Accent | a pastel; the initials are its own deep shade | a clear color white reads on |
| Second color | the accent's hue, deeper | a slate grey with a little of the accent |
| Corners | round (`--app-radius` 1rem) | modest (0.5rem) |
| Shadows | soft, tinted with the second color | light, grey |
| Motion | buttons press in, `.app-lift` cards rise | color and shadow only |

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
- **Quiet text.** Headings come from the shell (`.view-title`, `.card-title`);
  muted text is `text-body-secondary`. No custom font sizes.

## The shell and the tab title

- **Every screen is a `.view` in `index.html`** with an `h2` heading, inside
  the one navbar and sidebar ([frontend.md](frontend.md#the-shell-every-page-shares)).
  Never a separate HTML page for something the shell can hold.
- **The navbar shows the brand**: `/icon.svg` beside `app.title`
  (`.app-brand`, `.app-brand-mark`).
- **The tab says where you are**: `nav.page_title` in `language.yaml`,
  "{screen} · {app}". `nav.js` sets it for screens, `docs.js` for the docs
  pages, and `server/errorpage` for the error page. A new page sets it the
  same way.
- **A page the server sends** (like the error page) links the brand files
  above, loads `brand.js` and `theme.js`, uses `style.css`, and shows the
  mark (`.app-brand-mark-lg` on a page with nothing else).

## Before calling a screen done

- It sits in a `.view` with an `h2`, and its content is in cards.
- Every value in any new CSS is a token or a Bootstrap utility.
- It looks right at 375 px wide and in dark mode.
- Empty, loading and failed states say something (`data-empty`,
  `.app-loading`, the error banner), never a blank area.
