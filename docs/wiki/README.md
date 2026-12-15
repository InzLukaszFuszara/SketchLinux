# User manual sources

These files are the [user manual in the Wiki](https://github.com/InzLukaszFuszara/SketchLinux/wiki)
(ROADMAP §5.8). Edit them here, in a pull request, together with the change they describe. After
a merge to `main`, `.github/workflows/wiki.yml` (started by hand on `main`) copies them to the Wiki
repository, so edits made
directly in the Wiki are overwritten.

- One file per page. The file name is the page title with spaces replaced by `-`, for example
  `Undo-and-timeline.md` for *Undo and timeline*. `Home.md` is the start page; `_Sidebar.md`
  and `_Footer.md` appear on every page.
- Link to other pages with `[[Page title]]` or `[[link text|Page title]]`. These links work in
  the Wiki, not in this directory.
- Screenshots come from `design/screenshots/` through
  `https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/…`.
- This file is not published.
