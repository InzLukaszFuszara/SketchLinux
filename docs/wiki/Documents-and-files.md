# Documents and files

*Since version 0.2.*

SketchLinux keeps your work in **documents**, which are `.skl` files. A document holds the
model, its timeline, the selection sets, the tags, the unit, the active plane and the section
settings.

## New, open and save

| To | Do |
|---|---|
| Start a new document | ☰ → **New**, or Ctrl+N |
| Open a document | ☰ → **Open…**, or Ctrl+O |
| Open a recent document | ☰ → **Open recent** |
| Open a sample | ☰ → **Open sample** |
| Save | ☰ → **Save**, or Ctrl+S |
| Save under another name | ☰ → **Save As…**, or Ctrl+Shift+S |

The open and save dialogs are your desktop's own file chooser.

Other ways to open a document:

- Drop a `.skl` file on the window.
- Double-click it in your file manager. `.skl` files open in SketchLinux.
- Name it on the command line: `sketchlinux table.skl`.

Only SketchLinux documents can be opened for now. Dropping another kind of file, such as STL,
OBJ or SVG, shows the message *Only SketchLinux documents (.skl) can be opened for now*. Import
of other formats arrives in version 0.12.

## Unsaved changes

The window title marks a document with unsaved changes with **•**. Selecting does not count
as a change: only edits to the model do.

When you close a window or open another document with unsaved changes, SketchLinux asks
**Save changes?**. You can **Save**, **Discard** the changes or **Cancel**.

### Saving is safe

SketchLinux first writes a new file next to the old one and replaces the old file only when the
new one is complete. If saving fails or is interrupted, for example because the disk is full or
the power goes out, the file you had before is still whole.

## Autosave and crash recovery

While a document has unsaved changes, SketchLinux saves a copy of it in the background **every
two minutes** and **after every 50 edits**. You do not have to do anything for this. The copy
is deleted when you save the document or close it normally.

If SketchLinux or the computer crashes, the copy remains. The next time you start
SketchLinux, it asks **Recover unsaved work?**:

- **Recover** opens the newest copy as an unsaved document. Save it under a name you choose.
- **Not now** keeps the copies, and SketchLinux asks again at the next start.
- **Discard** deletes the copies. Your work since the last save is lost.

![The question after a crash](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m2-recovery-en.png)

The copies are kept in `~/.local/state/sketchlinux/autosave`. For the Flatpak they are in
`~/.var/app/io.github.inzlukaszfuszara.SketchLinux/.local/state/sketchlinux/autosave`.

## Files from other versions

- **A newer version.** A document saved by a newer SketchLinux may use features this version
  does not know. SketchLinux refuses to open it, with the message *The file was made with a
  newer version of SketchLinux. Update SketchLinux to open it.* It never guesses.
- **An older version.** A document from an older version is upgraded automatically when you open
  it. Saving it writes the current format, which older versions of SketchLinux may not open.
  To upgrade a file without opening the window, run:

  ```bash
  sketchlinux --migrate old.skl new.skl
  ```

  Without `new.skl`, the file is upgraded in place.

The file format is described for developers in
[docs/file-format.md](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/docs/file-format.md).
