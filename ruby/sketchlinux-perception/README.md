# sketchlinux-perception

Perceptual tests of SketchLinux. The gem drives the real window as a person does — clicks,
long presses, drags with the left, right and middle button and the mouse wheel — types values
only where the window asks for them, and has Claude judge PNG screenshots against a BDD
scenario and the preferred behaviours of the interface.

- `Mouse`, `Keyboard` (printable text, Return and BackSpace only), `Screen`, `Session`
  (starts the program on an X display) — over `XdotoolBackend`, or `RecordingBackend` in tests.
- `Judge#locate` finds what a description names; `Judge#assess` returns a `Verdict`.
- `require "sketchlinux/perception/cucumber"` adds the steps and hooks.

Credentials: `ant auth login` or `ANTHROPIC_API_KEY`. The default model is `claude-opus-5-5`
(`SKETCHLINUX_PERCEPTION_MODEL`).

The manual is the wiki page *Perceptual tests* (`docs/wiki/Perceptual-tests.md`).
