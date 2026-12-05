# M1 usability test: viewport, ribbon, units and typed plane vectors

**Goal:** can first-time users navigate the 3D view, change views, zoom, switch units and set a
sketch plane by typing percentages — without help?

**Build:** nightly AppImage or Flatpak, sample objects on the welcome screen, `LANGUAGE` per participant.

| # | Task (read aloud, in the participant's language) | Success criterion | Target |
|---|---|---|---|
| 1 | "Look at the vase from all sides and come back to a view you like." | orbits with the mouse; uses Iso/standard view or undo-like return | 5/5, < 60 s |
| 2 | "Show the vase from above, then from the front." | uses ribbon views or keys 7/1 | 4/5, < 30 s |
| 3 | "Get closer to the top rim of the vase, then see the whole vase again." | wheel zoom at the rim; *Zoom extents* or Home | 4/5, < 45 s |
| 4 | "Work in inches from now on." | changes units in the ribbon | 4/5, < 30 s |
| 5 | "Tilt the sketch plane 45° so it rises towards X." | types `0; 0; 100` (fields or Measurements) or uses the preset | 3/5, < 90 s |
| 6 | "Show only a 20 mm thick slice in the middle of the vase." | Section tab: *Slab* mode, height/depth typed | 3/5, < 90 s |
| 7 | "What does the button with ⟳ do?" | finds out from the tooltip | 5/5 |

**Measured:** success (yes / with hint / no), time on task, errors, comments; afterwards the SUS
questionnaire (`sus-en.md`, `sus-pl.md`). **Pass:** mean SUS ≥ 68 in M1 (≥ 75 by 1.0) and no
task below its target without an accepted design change.
