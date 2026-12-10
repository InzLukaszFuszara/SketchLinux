# Visual tests

Visual tests check the window the way a person does. A scenario drives SketchLinux **with the
mouse**: clicks, long presses, drags with the left, right and middle button, and the wheel. The
keyboard only types values into fields. **After every operation a screenshot is taken**, and
Claude reviews the whole sequence of screenshots against the scenario and the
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
| `visual/features/support/env.rb` | how to start SketchLinux (window 1440 × 860, fresh preferences) |
| `visual/features/step_definitions/sketchlinux_steps.rb` | `Given SketchLinux shows the sample "box" on the "plane" tab` |
| `visual/targets.yml` | named points of the window, e.g. *the Modify tab*, *the red arrow of the gizmo* |
| `visual/preferred-behaviours.md` | the preferred behaviours, with IDs such as `PB-10` |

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
2. For each one, read `prompt.md` and every screenshot in order, and write `review.txt`.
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
line names the screenshots it is about:

```text
[INFO] #1: after the right click a box "Move origin along W (mm)" appears next to the green arrow.
[WARNING] #1-#2: the box is drawn on a black rectangle (PB-30).
[INFO] #3: after Return the box is gone, the gizmo moved along the green axis and Position Y shows 10 mm.
```

A sequence fails on an `[ERROR]` line. With `VISUALBDD_AI_STRICT=1` it also fails on a
`[WARNING]` line.

## Writing a scenario

```gherkin
Scenario: The plane position can be typed
  Given SketchLinux shows the sample "box" on the "plane" tab
  When I type "25" into "the X field of the Position group"
  Then the screen should show "the X field showing 25 with a unit, and the gizmo moved along the red axis"
  And the sequence should follow the preferred behaviours
```

- **Say what a person should see, in words.** The review is a judgement, not a measurement.
- **Point at the window by name.** A new name goes into `visual/targets.yml`, measured on a
  screenshot of the start-up state (window 1440 × 860, the *box* sample, default view). If the
  layout or the default view changes, measure the points again.
- **No keyboard shortcuts.** Use the mouse for commands. `I type … into …` selects a field's
  text with a triple click, not Ctrl+A.
