# Perceptual tests

Perceptual tests check the window the way a person does. A scenario is driven **with the mouse
only**, and an AI model (Claude) looks at PNG screenshots of the window. It judges them against
the scenario's text and the [preferred behaviours of the interface](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/perception/preferred-behaviours.md).

They add to the ordinary BDD suite and do not replace it. The BDD suite checks the document
through the Ruby API, exactly and quickly. The perceptual tests check what that suite cannot
see: whether the gizmo is drawn over the model, whether a drag orbits the view, whether a box
that asks for a value appears where you clicked. Their answers are judgements, not
measurements, so a scenario says what a person should see, in words.

The tests live in the second gem of the project, **`sketchlinux-perception`**
(`ruby/sketchlinux-perception`), and the scenarios in `perception/features/`.

## What a scenario can do

| Gesture | Step |
|---|---|
| Click with the left, right or middle button | `When I click "…"`, `When I right-click "…"`, `When I middle-click "…"`, `When I double-click "…"` |
| Long press (hold still, then release) | `When I long-press "…" with the left button` (or `right`, `middle`) |
| Hold and drag | `When I drag from "…" to "…" with the right button`<br>`When I drag "…" 200 pixels to the right with the middle button` (`to the left`, `up`, `down`) |
| Turn the wheel | `When I turn the wheel up 5 times over "…"` (`down`) |
| Type a value into a field the window shows | `When I type "250" into "the X field of the Position group"` |
| Judge the screen | `Then the screen should show "…"`<br>`Then the screen should follow the preferred behaviours` |

The quoted text names what to point at, as you would tell a person: *"the red arrow of the
gizmo"*, *"the Modify tab of the ribbon"*. Claude finds it on a screenshot taken just before
the gesture. Literal window pixels also work: `When I click "640, 400"`.

**No keyboard shortcuts.** The keyboard is used only to type values: printable text, **Enter**
to confirm and **Backspace** to correct. Any other key (Ctrl+A, Escape, Tab, F1…) raises an
error. To replace the text of a field, the step clicks it three times to select it, as a person
would, instead of pressing Ctrl+A.

Each scenario starts the program anew in a window of 1440 × 860 pixels with fresh preferences:

```gherkin
Given the program shows the sample "box" on the "plane" tab
Given the program shows the sample "box" on the "modify" tab in a window of 900x700 pixels
```

## How the judge works

- **Finding a target.** Claude gets the screenshot and the description and answers with the
  pixel a person would click. If the screenshot does not show it, the step fails and says why.
- **Judging the result.** Claude gets the screenshot before the last gesture, the screenshot
  now, the scenario's text (feature, background and steps) and what should be seen. It answers
  *pass*, *fail* or *unsure* and describes what it saw. Only *pass* passes.
- **Preferred behaviours.** `Then the screen should follow the preferred behaviours` sends the
  list in `perception/preferred-behaviours.md` (IDs such as `PB-10`). A failure names the IDs
  the screen breaks. Add an item to the list when a design review finds a new rule; each item
  must be checkable from a picture.
- The answers are structured JSON. A refusal or an answer that is not the expected JSON fails
  the step.
- Every screenshot is kept in `artifacts/perception/<feature>-<scenario>/`, numbered in order.

The model is **Claude Opus 5.5** (`claude-opus-5-5`) by default. Server-side fallbacks are on:
when the model is overloaded the API may answer with another model instead of failing.

## Running them

They are **not** part of `rake`: they need a display, the program and API credentials, and
every run uses the API (and costs money). The offline unit tests of the gem (`rake
spec:perception`, with a fake mouse and a fake judge) are part of `rake`.

You need Xvfb (or a desktop session), `xdotool` and ImageMagick (`import`, `convert`), and an
Anthropic account:

```bash
ant auth login   # or set ANTHROPIC_API_KEY
```

Then:

```bash
Xvfb :99 -screen 0 1600x1000x24 &
DISPLAY=:99 bundle exec rake perception
DISPLAY=:99 bundle exec cucumber --profile perception perception/features/plane_gizmo.feature
```

| Variable | Meaning |
|---|---|
| `SKETCHLINUX_PERCEPTION_MODEL` | Model to use (default `claude-opus-5-5`) |
| `SKETCHLINUX_PERCEPTION_EFFORT` | `low`, `medium` (default), `high`, `xhigh` or `max`: more effort looks harder and costs more |
| `SKETCHLINUX_PERCEPTION_CACHE` | A folder that keeps the answers, keyed by a SHA-256 of each request |
| `SKETCHLINUX_PERCEPTION_REPLAY=1` | Use only the kept answers: no API calls; a missing answer fails |
| `SKETCHLINUX_BIN` | The program to test (default `target/debug/sketchlinux`) |
| `SKETCHLINUX_LOCALE` | `en` or `pl` |

A kept answer is reused only for an identical request, screenshots included, so replay works
when the window draws exactly the same pixels.

## Using the gem in Ruby

```ruby
require "sketchlinux/perception"
include SketchLinux::Perception

session = Session.new(binary: "target/debug/sketchlinux",
                      env: { "SKETCHLINUX_SAMPLE" => "box", "SKETCHLINUX_TAB" => "plane" }).start
judge = Judge.new
before = session.screen.capture
arrow = judge.locate(before, "the red arrow of the gizmo")
session.mouse.drag(arrow, [arrow[0] + 150, arrow[1]], button: :left)
session.settle
puts judge.assess(before: before, after: session.screen.capture,
                  expectation: "the plane moved along the red arrow")
session.stop
```

`Mouse` has `click`, `double_click`, `triple_click`, `long_press`, `drag` and `scroll`, each
with `button: :left`, `:right` or `:middle`. `Keyboard` has only `type`, `press("Return")` (or
`"BackSpace"`) and `enter`.
