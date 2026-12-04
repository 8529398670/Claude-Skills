# Plan: UI polish from the template

Goal: a freshly scaffolded app (go-webserver and python-webserver) looks finished on
the first pass, and its icon shows consistently.

## Decisions

| Topic | Decision |
|---|---|
| API URLs | Leave JSON raw. Browsers show a generic icon for non-HTML responses; accepted. |
| App icon | Generated monogram SVG: app initials on an accent color. |
| Accent color | Hashed from the app name into the look's curated palette (pastels for style1, clear accents for style2); `config.yaml` can override. |
| Accent use | Themes the UI too: buttons, links, focus rings, selection. |
| Look | Both, picked by `app.look` [live]: style1 (default: pastels, rounder shapes, gentle motion) or style2 (clear accents, neutral surfaces, modest corners, grey shadows, color-only motion). Style2 added 2026-12-04. |
| Motion | Style1: 180ms ease, button press, card lift. Style2: 150ms color and shadow only. Both honour `prefers-reduced-motion`. |
| UI rules | Design tokens; consistent page shell on every page. |
| Rules live in | `references/ui.md` per skill, plus tokens and shell built into the template. |
| Not now | Lint test for hard-coded values; upgrading existing apps via webserver-upgrade. |

## Icon work

1. Scaffold step generates `static/icon.svg` from initials + accent, and from it
   `favicon.ico` (16/32), `icon-192.png`, `icon-512.png`, `apple-touch-icon.png`,
   and `site.webmanifest` (name, theme color = accent).
2. Every HTML head (index, docs, error page, any shell page) links:
   `icon.svg` (type image/svg+xml), `favicon.ico` (sizes 32x32 fallback),
   `apple-touch-icon.png`, the manifest, and `<meta name="theme-color">`.
3. Cache fix: icon links carry a content hash (`?v=<hash>`) so a replaced icon
   shows immediately despite the long image max-age. `/favicon.ico` itself keeps a
   short max-age, since browsers fetch it unversioned.
4. Replacing the icon: drop in your own `static/icon.svg` and rerun the icon
   generator; document this in `references/ui.md`.

## Tokens (style.css)

- Color: `--accent` and derived `--accent-soft`, `--accent-strong`, `--on-accent`;
  neutral surface/text scale; light and dark both defined. Must fit the existing
  theme system (`theme.js`, `themes_editor.js`): accent becomes a theme variable,
  not a second mechanism.
- Space scale (4px base), type scale, radius scale (rounder: 10/14/20px, pill),
  soft shadow scale, motion durations/easing.
- Components use tokens only; no one-off pixel or color values.

## Page shell

- One shared layout: header with monogram + app name, nav, page title, content
  max width, footer. Used by app pages, login, admin, docs and error pages.
- Per-page `<title>`: `Page · AppName`.

## references/ui.md

Rules Claude reads before adding any page or component: use tokens, use the shell,
set the page title, gentle motion only, how the accent and icon are generated and
overridden. SKILL.md points to it.

## Open questions

- Palette: exact 8-10 colors, each checked for contrast with `--on-accent`.
- Initials rule: first letters of the first two words, or first two letters of a
  single word.
- Icon generation tool: pure Go / pure Python at scaffold time (no ImageMagick
  dependency).

## Status (2026-12-04)

- go-webserver: done (server/brand, tokens, shell, references/ui.md, UPGRADING entry).
- python-webserver: done. app/core/brand.py draws the icons in plain Python
  (no imaging library) from Go Bold outlines in app/core/brand_glyphs.py, so
  colors match Go exactly and pixels match to within edge antialiasing.
  Differences from Go: app.initials is A-Z and 0-9 only (accented letters
  fold, É is E), and an own static/icon.png is sent unscaled for every size.
