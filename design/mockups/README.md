# Mockups

SVG wireframes of the main window, generated as plain SVG so that **Penpot imports them
directly** (*Import → SVG*), keep their texts editable and stay reviewable in pull requests.
PNG previews are rendered from the SVGs.

| File | Width | What it checks (ROADMAP §5.3–5.4) |
|---|---|---|
| `m1/main-window-wide-en.svg` | 1440 px | ribbon with captions and group titles, inspector, context bar |
| `m1/main-window-wide-pl.svg` | 1440 px | the same with Polish strings (~30 % longer) |
| `m1/main-window-medium-en.svg` | 980 px | ribbon without captions, inspector as an overlay |
| `m1/main-window-narrow-en.svg` | 360 px | ribbon collapsed to tabs and one scrollable row of symbols, inspector as a bottom sheet |

The Penpot project (`SketchLinux UI`, shared team file) is built from these imports; exported
`.penpot` files go next to the SVGs once the project exists.
