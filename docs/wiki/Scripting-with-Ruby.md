# Scripting with Ruby

SketchLinux can be driven from Ruby with the **`sketchlinux` gem**. Every feature of the program
is also available to scripts. In fact, the program's own tests use the same gem.

> In version 0.3 a script starts its own SketchLinux **without a window** and works on its
> own document. Save the result and open it in the window. Scripts that add menu items and run
> inside the open window (extensions) arrive in version 0.11.

## Install

You need Ruby 3.3 or newer. Download the gem for your computer from the
[releases page](https://github.com/InzLukaszFuszara/SketchLinux/releases) and install it:

```bash
gem install sketchlinux-0.3.5-x86_64-linux.gem      # or …-aarch64-linux.gem
```

The gem starts the program named `sketchlinux`. If you use the AppImage or Windows, tell it
where the program is:

```bash
export SKETCHLINUX_BIN=/path/to/SketchLinux-0.3.5-x86_64.AppImage
```

On Windows the program is `bin\sketchlinux.exe` in the installation folder, e.g.
`%LOCALAPPDATA%\Programs\SketchLinux\bin\sketchlinux.exe` when installed for one user.

## A first script

```ruby
require "sketchlinux"

SketchLinux.connect
doc = SketchLinux.active_document
doc.units = "cm"

top = doc.add_box(size: [120, 80, 3], min: [0, 0, 72], name: "Top")
leg = doc.add_box(size: [5, 5, 72], name: "Leg")
leg_component = doc.make_component([leg], name: "Leg")
[[115, 0], [0, 75], [115, 75]].each { |x, y| leg_component.place(translation: [x, y, 0]) }

doc.library.insert("furniture/chair", at: [60, -40, 0])   # a part from the component library

furniture = doc.create_tag("Furniture")
top.tags = [furniture]

doc.save("table.skl")
```

Open `table.skl` in SketchLinux to see the result. Every step is on its timeline (turn on
☰ → **Parametric timeline**).

## Selecting from a script

```ruby
sel = doc.selection
sel.query("face.normal.z > 0.9")                     # faces that point up
sel.query("edge.length < 25 mm", operator: :add)     # add short edges
sel.count                                            # how many elements are selected
sel.history.size                                     # => 2
sel.disable_step(0)                                  # recompute without the first step
sel.undo_step                                        # selection undo, apart from model undo

SketchLinux::SelectionSet.create("Small edges", query: "edge.length < 25 mm")  # a live set
```

Scripts can also use regions (`sel.region(rect: …)`, `lasso:`, `touch:`, `paint:`), edge
loops and rings, faces within an angle and similar elements.

## Planes

```ruby
doc = SketchLinux.active_document
doc.active_plane.pov_scale = "2 m"
doc.active_plane.origin_percent = [0, 0, 50]    # 1 m up
doc.active_plane.angles = [0, -45, 0]           # 45° slope, rising towards +X
SketchLinux::Units.parse("50 %")                # => 1000.0 (half the active plane's scale)
wall = doc.planes.add(name: "Wall", angles: [90, 0, 0])
doc.planes.active = wall                        # new planes get the default scale, 100 mm
```

See [[Sketch planes]] for the position, the angles and the scale of 100 %.

## The tool frame and transforms

```ruby
doc = SketchLinux.active_document
frame = doc.tool_frame
frame.pick(SketchLinux::Ref.face(body, face))  # the frame of a face; or frame.set(source: :view)
frame.set(source: :typed, angles: [0, 45, 0])  # turn it by angles (degrees)
frame.scale = "1 m"
frame.lock                                     # keep it when the tool changes
frame.to_world([0, 0, 100])                    # frame coordinates → world mm
doc.transform.move(by: :pov)                   # 1 m along the frame's vector
doc.transform.rotate(angle: 90, axis: :n)
doc.transform.scale(factor: [2, 1, 1])         # along U only
doc.transform.mirror(copy: true)               # keeps the original
doc.transform.array(count: 6, kind: :circular, angle: 360)
doc.transform.typed(:move, "0; 0; 50 mm")      # as typed in the Measurements box
doc.transform.cut_out                          # what lies in the section becomes "<body> slice"
```

See [[Moving and copying]] for the tools.

## Documents, undo and the timeline

```ruby
doc = SketchLinux.open("table.skl")
doc.timeline.features.map(&:label)    # => ["Change units", "Add body", "Add body", "Make component", …]
doc.add_box(size: [10, 10, 10])
doc.undo                              # undoes the new box
doc.redo
doc.timeline.rollback_to(2)           # like the timeline marker in the window
SketchLinux.migrate("old.skl", "new.skl")
SketchLinux.autosaves                 # autosaves left by a crash
```

## Editing groups and components in place

```ruby
doc.find(202).open                    # opens the instance and the groups that hold it
doc.breadcrumbs                       # => "Table › Leg"
doc.close_editing                     # closes one level and returns what was closed
```

Edits made while an instance is open change its definition, so every instance changes (see
[[Groups, components and tags]]).

## Physics for MuJoCo

```ruby
leg = doc.find(102)
leg.update_mjcf(density: 700, joints: [{ name: "knee", kind: "hinge", axis: [0, 1, 0] }])
leg.mjcf                              # => {"density" => 700.0, "joints" => [...]}
leg.mjcf = nil                        # removes the tags
doc.mjcf_model                        # => {"gravity" => [0.0, 0.0, -9.81], "timestep" => 0.002, …}
doc.export_mjcf("table.xml")          # the model and its STL meshes, in metres
```

See [[Simulation in MuJoCo]] for every tag and for actuators.

## Reference

- The query language: [docs/selection-queries.md](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/docs/selection-queries.md)
- The classes of the gem are documented in its source:
  [`ruby/sketchlinux/lib`](https://github.com/InzLukaszFuszara/SketchLinux/tree/main/ruby/sketchlinux/lib).
- Many examples: the scenarios in
  [`features/`](https://github.com/InzLukaszFuszara/SketchLinux/tree/main/features) use only the
  public gem.

Errors raised by the program arrive as Ruby exceptions with a translated message.
