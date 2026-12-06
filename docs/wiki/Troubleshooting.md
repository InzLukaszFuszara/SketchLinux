# Troubleshooting

## The program does not start, or the 3D view stays empty

SketchLinux needs a graphics driver with **Vulkan 1.2**. Check what it finds:

```bash
sketchlinux --probe-vulkan        # or: ./SketchLinux-0.2.0-x86_64.AppImage --probe-vulkan
```

- If no device is found, install the Vulkan driver of your distribution, for example the
  package `mesa-vulkan-drivers` on Debian, Ubuntu and Fedora. Without a graphics card, Mesa's software driver *lavapipe* works, only more slowly.
- In the window, ☰ → **Diagnostics** shows the device and the driver. *no Vulkan device*
  there means the same as above.

## The AppImage does not start

Some systems cannot mount AppImages because FUSE 2 is missing. Either install it
(`libfuse2` on Debian and Ubuntu, `fuse-libs` on Fedora) or run the AppImage without mounting:

```bash
./SketchLinux-0.2.0-x86_64.AppImage --appimage-extract-and-run
```

## The program is in the wrong language

SketchLinux follows the language of your desktop. To choose English or Polish for one start:

```bash
LANGUAGE=en sketchlinux
LANGUAGE=pl flatpak run io.github.inzlukaszfuszara.SketchLinux
```

## A document does not open

- *The file was made with a newer version of SketchLinux. Update SketchLinux to open it.*:
  install the newest version (see [[Documents and files]]).
- *Only SketchLinux documents (.skl) can be opened for now*: other formats cannot be imported
  yet.
- If a file is damaged, look for an autosave (below) or an older copy.

## SketchLinux crashed

Start it again. If it saved a copy of your work, it asks **Recover unsaved work?**. Choose
**Recover**, then save the document. The copies are in `~/.local/state/sketchlinux/autosave`
(Flatpak: `~/.var/app/io.github.inzlukaszfuszara.SketchLinux/.local/state/sketchlinux/autosave`).

## A key does nothing

Shortcuts without Ctrl or Alt, such as 1, B or Home, work only when the 3D view has the keyboard
focus. Click the view and try again.

## I cannot select something

- Check the filter on the **Select** tab: maybe only faces can be picked, and you clicked an
  edge.
- A **locked** or **hidden** tag keeps elements from being selected (see
  [[Groups, components and tags]]).
- In the section modes **Cut** and **Slab**, hidden parts cannot be picked.
- Parts inside a component instance cannot be picked yet; the click picks the whole instance.

## Settings

Settings are stored in `~/.config/sketchlinux/settings.ini` (Flatpak:
`~/.var/app/io.github.inzlukaszfuszara.SketchLinux/config/sketchlinux/settings.ini`). Delete the
file to go back to the defaults.

## Reporting a problem

[Open an issue](https://github.com/InzLukaszFuszara/SketchLinux/issues). Please include:

- the version (☰ → **About SketchLinux**, or `sketchlinux --version`);
- the text from ☰ → **Diagnostics** → **Copy to clipboard**;
- what you did, what you expected and what happened.
