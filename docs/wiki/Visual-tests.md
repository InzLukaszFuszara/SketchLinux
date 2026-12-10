# Visual tests

Visual tests check the window the way a person does. A scenario drives SketchLinux **with the
mouse**: clicks, long presses, drags with the left, right and middle button, and the wheel. The
keyboard only types values into fields. **After every operation a snapshot is taken**: a
screenshot, a text snapshot of the window or both (see [Review modes](#review-modes)). Claude
reviews the whole sequence of snapshots against the scenario and the
[preferred behaviours of the interface](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/visual/preferred-behaviours.md).

The visual tests add to the ordinary BDD suite and do not replace it. The BDD suite checks the
document through the Ruby API, exactly and quickly. The visual tests check what that suite
cannot see, for example:

- whether the gizmo is drawn over the model;
- whether a drag orbits the view;
- whether the box that asks for a value appears where you clicked and goes away after Enter.

The tests use the **VisualBDD_AI** gem (`ruby/VisualBDD_AI`). It does not depend on SketchLinux
and may move to its own repository; its [README](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/ruby/VisualBDD_AI/README.md)
describes every step and option. The SketchLinux part is in `visual/`:

| File | Contents |
|---|---|
| `visual/features/*.feature` | the scenarios |
| `visual/visualbdd_ai.rb` | the settings: how to start SketchLinux (window 1440 × 860, fresh preferences), the text snapshot, and the step `Given SketchLinux shows the sample "box" on the "plane" tab` |
| `visual/features/support/env.rb` | loads the settings and the gem's steps for Cucumber |
| `visual/translation.yml`, `visual/translation.rb` | why a scenario of the BDD suite has no visual version, and the check that every one has a version or a reason |
| `features/visual/plans/*.json` | the visual scenarios converted to JSON plans, next to the BDD suite |
| `features/visual/plans/conversion.log`, `translation.log` | the log of the conversion, and which BDD scenarios were translated |
| `visual/targets.yml` | named points of the window, e.g. *the Modify tab*, *the red arrow of the gizmo* |
| `visual/preferred-behaviours.md` | the preferred behaviours, with IDs such as `PB-10` |

## Review modes

Every scenario says with tags what is kept after each operation; the choice is part of writing
the scenario:

| Tags | Mode | Kept after every operation | Used for |
|---|---|---|---|
| `@visual` | `visual` | a screenshot | how things look: the orbit, pan and zoom of the view, the gizmo drawn over the model |
| `@text` | `text` | a text snapshot | values and states: a typed position, no menu or error after a click |
| `@visual @text` | `visual+text` | both | gestures whose result is seen and stated: dragging a gizmo arrow moves the plane and changes its origin |

The text snapshot is SketchLinux's accessibility report, asked for after every operation
(`SKETCHLINUX_A11Y_WATCH`, see `docs/building.md`): the window title, the view, the
active plane, the controls with their values and states, and the visible texts. The renderer's
timing is left out, as it changes on its own. Snapshot #0 goes to the reviewer in full; each
later one as the lines that changed.

The current scenarios: 24 `text`, 9 `visual`, 29 `visual+text` (62). Each feature's
description explains why its scenarios have their modes.

## Translated from the BDD suite

Most visual scenarios are translations of scenarios of the BDD suite (`features/`): the same
behaviour, done with the mouse and typed values in the window instead of through the Ruby API.
Each names its source in its description:

```gherkin
@text
Scenario: Incomplete angles are refused
  Translated from features/planes.feature: Incomplete angles are refused

  When I type "angles 90; 0" into "the Measurements box"
  Then the screen should show "the message Enter three angles in degrees, e.g. 0; 45; 0, and the plane still at 0°; 0°; 0°"
```

A BDD scenario has no visual version when it needs what a visual scenario cannot do: a
modifier key or shortcut, an element picked at an exact place of the model, a file dialog, a
second start of the program, or a check of exact numbers. `visual/translation.yml` gives the
reason for every such feature file or scenario. `features/visual/plans/translation.log` lists
each BDD scenario as `TRANSLATED` (with its visual versions) or `SKIPPED` (with the reason):
68 of the 308 scenarios (outlines counted once) are translated into 53 visual scenarios. A new
BDD scenario needs a visual version or a reason, or `rake` fails.

The targets of the ribbon, the header bar, the side panel and the Measurements box are the
centres of the controls in the accessibility report, which gives the place of every control
(`bounds`).

## Plans: the scenarios as JSON

```bash
bundle exec rake visual:convert
```

converts `visual/features/` into `features/visual/plans/<feature>.json` with `visualbdd_ai convert`:
for every scenario its mode and every mouse and keyboard operation with its window pixels. The
problems found go to `features/visual/plans/conversion.log`: errors (a step the gem does not know, an
unknown target, a keyboard shortcut; the scenario cannot be replayed), warnings (no mode tag,
nothing to review) and one line per converted scenario. `rake` checks that `features/visual/plans`
matches the feature files (`rake visual:plans`): change a scenario, then run
`rake visual:convert` and commit the plans with it.

A plan runs again without Cucumber:

```bash
DISPLAY=:99 bundle exec visualbdd_ai replay features/visual/plans/window_controls.json --scenario "right click" --config visual/visualbdd_ai.rb
```

Every recorded `sequence.json` holds the same steps, so one recorded run can be repeated too.

## Running them

You need Xvfb (or a desktop session), `xdotool` and ImageMagick.

```bash
Xvfb :99 -screen 0 1600x1000x24 &
DISPLAY=:99 bundle exec rake visual
```

`rake visual` builds the program, plays every scenario and lists the sequences in
`artifacts/visual/`. Then the sequences are reviewed. A scenario fails during the run only when
it cannot be played, for example when the window does not start.

### Review in the Claude Code chat (the default)

No API key is needed. In Claude Code, in this repository, ask: *review the visual tests*. The
`visual-review` skill (`.claude/skills/visual-review/SKILL.md`) tells Claude what to do:

1. List the waiting sequences.
2. For each one, read `prompt.md` (with the text snapshots) and every screenshot in order, and
   write `review.txt`.
3. Run `bundle exec visualbdd_ai verdict`.

### Review through the Claude API (an option)

```bash
ant auth login   # or set ANTHROPIC_API_KEY
DISPLAY=:99 VISUALBDD_AI_JUDGE=api bundle exec rake visual
```

Each scenario is reviewed as it ends and fails on an `[ERROR]` line. The model is Claude Opus 5.5
(`claude-opus-5-5`) unless `VISUALBDD_AI_MODEL` says otherwise. Every review uses the API and
costs money.

## The review

The reviewer answers only with lines that start with `[INFO]`, `[WARNING]` or `[ERROR]`. Each
line names the snapshots it is about:

```text
[INFO] #1: after the right click a box "Move origin along W (mm)" appears next to the green arrow.
[WARNING] #1-#2: the box is drawn on a black rectangle (PB-30).
[INFO] #3: after Return the box is gone, the gizmo moved along the green axis and Position Y shows 10 mm.
```

A sequence fails on an `[ERROR]` line. **A failed visual test means a fault either in
SketchLinux or in the test tool** (the VisualBDD_AI gem, `visual/visualbdd_ai.rb`, a target in
`visual/targets.yml` or the scenario's text). The reviewer says which, with the evidence: a
click that missed its control, a snapshot taken too early or a text snapshot that disagrees
with its screenshot points to the test tool; a correct operation followed by a wrong result
points to SketchLinux. A failure that does not repeat when the scenario runs again points to
timing in the test tool. Fix a test-tool fault in the tool, not by loosening the expected
result. With `VISUALBDD_AI_STRICT=1` it also fails on a
`[WARNING]` line.

## Writing a scenario

```gherkin
@text
Scenario: The plane position can be typed
  Given SketchLinux shows the sample "box" on the "plane" tab
  When I type "25" into "the X field of the Position group"
  Then the screen should show "the X field showing 25 mm, and the active plane's origin at 25 mm; 0 mm; 0 mm"
  And the sequence should follow the preferred behaviours
```

- **Choose the mode.** `@text` when every word of the expected result can be read in the text
  snapshot; `@visual` when it is about how something looks; both when it is both.

- **Say what a person should see, in words.** The review is a judgement, not a measurement.
- **Point at the window by name.** A new name goes into `visual/targets.yml`, measured on a
  screenshot of the start-up state (window 1440 × 860, the *box* sample, default view). If the
  layout or the default view changes, measure the points again.
- **No keyboard shortcuts.** Use the mouse for commands. `I type … into …` selects a field's
  text with a triple click, not Ctrl+A.
