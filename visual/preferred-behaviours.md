# Preferred behaviours of the interface

The visual tests (see the wiki page *Visual tests*) send this list to the AI reviewer together
with the screenshot sequence of a scenario. The reviewer checks only what a person could see on
the screenshots. Each item has an ID; a review names the IDs a sequence breaks.

The list follows [the UI review checklist](../design/hig-checklist.md) and the GNOME HIG. Add an
item here when a review finds a new rule; keep each one checkable from a picture.

## Layout and text

- **PB-01** The 3D view takes most of the window; no control covers the model in the middle of
  the view.
- **PB-02** Text is not cut off, does not overlap other text and fits its button or field, in
  English and in Polish.
- **PB-03** Every symbol on the ribbon has a caption on one line under or next to it.
- **PB-04** Fields show their unit (for example mm, cm or °) next to a typed length or angle.
- **PB-05** The selected ribbon tab is clearly marked; only one tab looks selected.

## The 3D view

- **PB-10** The gizmo is drawn over the model, never hidden by it, and keeps its size on the
  screen when the view zooms.
- **PB-11** The gizmo's arrows and rings use red for U, green for W and blue for N; the handle
  under the pointer or being dragged turns amber.
- **PB-12** The sketch plane is translucent; the model behind it stays visible.
- **PB-13** Orbiting, panning and zooming never leave the view empty or the model cut in half
  by the edge of the window without a reason the screenshot shows.
- **PB-14** A drag that orbits or pans does not select, move or change the model.

## Feedback

- **PB-20** An action gives visible feedback where the person looked: the changed value, the
  moved object or a short message.
- **PB-21** Errors appear as a short, translated message in a toast or next to the field, never
  as a dialog that blocks the window.
- **PB-22** A box that asks for a value appears next to the place that was clicked and names
  what the value does.
- **PB-23** Information is not shown by colour alone: a coloured state also has a symbol, a
  caption or a shape.
- **PB-24** No confirmation dialog appears for an action that can be undone.

## Appearance

- **PB-30** The window follows the light or dark style consistently: no light panels in a dark
  window or the other way round.
- **PB-31** Text has enough contrast with its background to read easily.
- **PB-32** Controls are aligned on a common grid; groups on the ribbon are separated and named.
