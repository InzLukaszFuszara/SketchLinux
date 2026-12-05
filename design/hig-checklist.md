# UI review checklist (ROADMAP §5)

- [ ] Follows GNOME HIG and uses libadwaita widgets (no custom replacements without reason)
- [ ] The context bar tells the user what to do next; active plane, slab, filter and operator visible
- [ ] Every value can also be typed; units and decimal comma work in Polish
- [ ] No confirmation dialogs for undoable actions; destructive actions offer *Undo* in a toast
- [ ] Errors are inline, short, actionable and translated
- [ ] Keyboard reachable, visible focus, accessible names (checked with Orca/Accerciser)
- [ ] Information not conveyed by colour alone; works in light, dark and high contrast
- [ ] Layout fits Polish strings (~30 % longer) and narrow windows (breakpoints)
- [ ] Long operations run in the background with progress and *Cancel*
- [ ] Screenshots attached: light + dark, English + Polish
