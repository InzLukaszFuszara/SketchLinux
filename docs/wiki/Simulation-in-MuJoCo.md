# Simulation in MuJoCo

SketchLinux can export a model to [MuJoCo](https://mujoco.org), the physics engine for
robotics and biomechanics, in its modelling language MJCF. The physics properties are saved
in the `.skl` document with the model, so you can change the shape, export again and simulate
the new version.

![The Physics (MJCF) group in the inspector for the top of the sample table](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-mjcf-physics-en.png)

## Physics of an object

Select one body, group or component instance (in the 3D view or in the outliner). The
inspector then shows **Physics (MJCF)**:

| Field | Meaning | Unit |
|---|---|---|
| Mass | Mass of the body | kg |
| Density | Instead of the mass: MuJoCo computes the mass from the volume | kg/m³ |
| Friction: sliding, torsional, rolling | Three numbers, e.g. `1 0.005 0.0001` | – |
| Contact dimension | 1 (no friction), 3, 4 or 6 | – |
| Collides with other bodies | Off: the body passes through others | – |
| Joint | How the object moves relative to the object that holds it: hinge, slide, ball or free | – |
| Joint name, axis, range | The axis as three numbers in the document's axes; the range in degrees (hinge) or millimetres (slide) | ° or mm |

Type a value and press **Enter** or the tick button. Each change is one step of undo. An empty
field is left out of the export, so MuJoCo's default applies. Mass, density, friction and
contacts belong to bodies; a group or component instance can have a joint. A value that is
refused turns the field red, and its tooltip (read by screen readers too) says why, e.g.
*Give either the mass or the density, not both*.

At the end of the inspector, **Simulation (MuJoCo)** holds the gravity (m/s²) and the time
step (s) of the whole document.

## Export

Choose **Export to MuJoCo…** in the main menu (or *Export to MuJoCo (MJCF)* in the command
palette, Ctrl+K) and a file name ending in `.xml`. SketchLinux writes:

- the MJCF model, with one `<body>` per object; groups and component instances hold their
  parts, and every instance of a component gets its own copy, named after its place, e.g.
  `Table/Leg 2/Leg`;
- the meshes as binary STL files in the `meshes` folder next to it; the instances of a
  component share one file;
- all lengths in **metres** (SketchLinux models in millimetres), angles in degrees.

Open the result in MuJoCo, e.g. with `python -m mujoco.viewer --mjcf=table.xml`. Groups and
components must not be scaled or sheared for the export (a body may be: its scale is built into
its mesh).

## Actuators, sites and more from Ruby

Actuators (motors and servos that drive joints), sites, several joints per object, the
inertia given by hand, damping and stiffness are set from a script (see [[Scripting with
Ruby]]):

```ruby
doc = SketchLinux.active_document
arm = doc.find(101)
arm.update_mjcf(density: 2700,
                joints: [{ name: "shoulder", kind: "hinge", axis: [0, 1, 0], range: [-90, 90],
                           damping: 0.1 }],
                sites: [{ name: "tip", pos: [0, 0, 100], size: 5 }])
doc.mjcf_model = doc.mjcf_model.merge(
  "actuators" => [{ name: "shoulder", kind: { position: { kp: 10 } }, object: arm.id,
                    joint: "shoulder", ctrlrange: [-1.57, 1.57] }]
)
doc.export_mjcf("arm.xml")            # => {"path" => …, "meshes" => [...], "xml" => "<mujoco …"}
```

An actuator drives the joint of one object; when that object is part of a component, the
export writes one actuator per instance (`shoulder`, `shoulder 2`, …).
