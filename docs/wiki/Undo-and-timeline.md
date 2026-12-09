# Undo and timeline

*Since version 0.2.*

## Undo and redo

Every change to the model can be undone.

| To | Do |
|---|---|
| Undo the last change | **Ctrl+Z**, or the undo button in the header bar |
| Redo it | **Ctrl+Shift+Z**, or the redo button |

The tooltip of each button names the step it will undo or redo, for example
*Undo: Move (Ctrl+Z)*. After you undo or redo, a short message names the step, for example
*Undone: Move*.

Small changes made quickly one after another are merged into one step. For example, all the
small moves of one drag, or several adjustments of the section, are undone together.

The undo history lasts while the document is open. It is not saved in the file: after you
open a document, there is nothing to undo yet. The **timeline**, below, is saved.

Changing the **selection** is not a change to the model. It has its own undo,
**Ctrl+Alt+Z** (see [[Selection]]). So undoing a move never loses what you had selected.

## The timeline

SketchLinux records every change as a **feature** on a timeline: adding a box, moving it,
splitting an edge, grouping, and so on. The document is the result of replaying these features
in order.

![The parametric timeline along the bottom of the window](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m2-table-timeline-outliner-en.png)

To see the timeline, turn on ☰ → **Parametric timeline**. It appears along the bottom of the
window. Each feature is a button with its number and name; the newest is on the left, so the
latest edits are in view without scrolling. If the document has no features
yet, the strip says *Every edit appears here*.

Click a feature to open its menu:

- **Roll back to after this feature** moves the *timeline marker* there. Features after the
  marker are not applied: the model looks as it did at that point. They are shown dimmed.
  **Roll forward** applies all of them again.
- **Suppress** leaves this one feature out, as if it had never been made. **Restore** brings
  it back.
- **Delete feature** removes it from the timeline.

When rolling back, suppressing or deleting means that a later feature can no longer be
applied, for example a move of an element that no longer exists, that feature is shown in the
error colour and its tooltip says what is wrong. Restore the missing feature, or delete the
one that fails.

The setting is stored in the document. Without the timeline shown, SketchLinux works in
*direct modelling* mode: you edit the model, and the features are still recorded in the
background.

Element numbers (ids) stay the same for the whole life of a document and are never reused,
even after undo. Scripts and selection sets can rely on them.

> In the window you cannot change the values of a feature yet, for example the distance of a
> move. Scripts can do it with `Timeline#edit` (see [[Scripting with Ruby]]). Editing in the
> window arrives together with user parameters in version 0.6.
