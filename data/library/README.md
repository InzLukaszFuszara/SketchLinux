# The bundled component library

These 100 parts are the component library that ships with SketchLinux (ROADMAP §7 M2). Each
`.skl` file holds one body. They are compiled into the program, so the library works without
any installed data.

## Licence

The parts are licensed under the
[Creative Commons Attribution-ShareAlike 4.0](../../LICENSES/CC-BY-SA-4.0.txt) licence
(`CC-BY-SA-4.0`), © 2026 SketchLinux contributors. `REUSE.toml` records this for everything
under `data/`, so `reuse lint` checks it.

Models you make with these parts are your own work. If you share the parts themselves, or
changed versions of them, keep the attribution and the licence.

## Contents

| Folder | Category | Parts |
|---|---|---|
| `furniture/` | Furniture | 18 |
| `kitchen/` | Kitchen | 19 |
| `food/` | Food | 15 |
| `household/` | Household | 14 |
| `garden/` | Garden and nature | 12 |
| `vehicles/` | Vehicles | 9 |
| `buildings/` | Buildings and street | 13 |

The file name gives the part's name (`cutting_board.skl` → *Cutting board*); the names and
categories are translated in `po/`.

## Notes

- The parts are **miniatures**, about 20–60 mm in size (a chair is about 46 mm tall), and their
  scales do not match each other. Scale an inserted part with the Scale tool when you need
  real sizes.
- Every part stands on its own origin: the program centres the bottom of its bounding box when
  it is inserted, whatever the file holds.
- `household/pencil.skl` is not a closed solid (it has open edges).

## Adding a part

1. Model the part in SketchLinux and save it as `<category>/<name>.skl` here.
2. Add its name to `po/sketchlinux.pot`, `po/en.po` and `po/pl.po`.
3. Update the counts above and in `crates/sketch-doc/src/library/checks.rs`.
