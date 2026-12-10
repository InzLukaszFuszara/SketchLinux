# VisualBDD_AI

Visual BDD with an AI reviewer, for any desktop application on X11.

A Cucumber scenario drives the application's window the way a person does: clicks, long
presses, drags with the left, right and middle button, and the mouse wheel. The keyboard only
types values where the window asks for them. **After every mouse or keyboard operation the gem
takes a screenshot.** Claude then reviews the whole **sequence** of screenshots against the
behaviour the scenario describes and the preferred behaviours of the interface. The review is a
series of lines, each starting with `[INFO]`, `[WARNING]` or `[ERROR]`.

- **By default the review happens in the Claude Code chat.** The run writes the screenshots and
  a review request; Claude Code reads them and writes the review. No API key is needed.
- **The Claude API is an option** (`VISUALBDD_AI_JUDGE=api`), for runs without a chat, e.g. in
  CI.

The gem does not depend on any particular application. It was written for
[SketchLinux](https://github.com/InzLukaszFuszara/SketchLinux) and lives in its repository
for now (see [Moving to its own repository](#moving-to-its-own-repository)).

## Requirements

- Ruby 3.3 or newer, Cucumber 9.
- An X11 display: a desktop session or Xvfb (`Xvfb :99 -screen 0 1600x1000x24 &`).
- `xdotool` and ImageMagick (`import`, and `convert` for the API judge).
- For the API judge only: the `anthropic` gem and an Anthropic account.

## Install

```ruby
# Gemfile
gem "VisualBDD_AI", git: "https://github.com/InzLukaszFuszara/SketchLinux", glob: "ruby/VisualBDD_AI/*.gemspec"
gem "anthropic", "~> 2.19" # only for the API judge
```

Then add the Claude Code skill to your project, so that Claude knows how to review:

```bash
bundle exec visualbdd_ai install-claude
```

It writes `.claude/skills/visual-review/SKILL.md`.

## Setting up a suite

`features/support/env.rb` of a visual suite:

```ruby
require "visualbdd_ai/cucumber"

VisualBDD_AI.configure do |c|
  c.command = ["my-app", "--no-splash"]            # what starts the application
  c.env = { "MY_APP_THEME" => "light" }            # its environment
  c.fresh_dirs = %w[XDG_CONFIG_HOME XDG_STATE_HOME] # empty folders for every start
  c.size = [1440, 860]                             # window size; omit to read it from the window
  c.targets = "visual/targets.yml"                 # named points of the window
  c.behaviours = "visual/preferred-behaviours.md"  # preferred behaviours of the interface
  c.output = "artifacts/visual"                    # where sequences are written
end
```

Steps that put the application in a particular state belong to your project and call
`start_application(env: { … })`:

```ruby
Given("the editor shows the file {string}") do |name|
  start_application(env: { "MY_APP_OPEN" => name })
end
```

## Writing scenarios

```gherkin
Feature: The gizmo moves the sketch plane

  Scenario: Dragging an arrow moves the plane along it
    Given the application is started
    When I drag "the red arrow of the gizmo" 120 pixels to the right with the left button
    Then the screen should show "the gizmo and the plane moved along the red axis"
    And the sequence should follow the preferred behaviours
```

| Step | What it does |
|---|---|
| `Given the application is started` | Starts the application and takes screenshot #0 |
| `Given the application is started with:` + a table of variables | The same, with extra environment variables |
| `When I click "…"`, `When I double-click "…"` | Left-button click(s) |
| `When I right-click "…"`, `When I middle-click "…"` | Right or middle (wheel) button click |
| `When I long-press "…" with the left button` | Press, hold still 1.5 s, release (`right` and `middle` too) |
| `When I long-press "…" with the left button for 2.5 seconds` | A longer or shorter hold |
| `When I drag from "…" to "…" with the right button` | Press, move in small steps, release |
| `When I drag "…" 200 pixels to the right with the middle button` | Also `to the left`, `up`, `down` |
| `When I turn the wheel up 5 times over "…"` | One notch per time; also `down` |
| `When I type "25" into "…"` | Triple-click the field to select its text, type, press Enter |
| `When I type "10" and press Enter` | Type into the field that has the focus, e.g. one the window opened |
| `Then the screen should show "…"` | An expected result, from the latest screenshot on |
| `Then the sequence should follow the preferred behaviours` | Adds the preferred behaviours to the review |

Every `When` operation adds a screenshot named after it, e.g.
`03-left-button-drag-from-the-red-arrow-of-the-gizmo-352-575-to-472-575.png`. `I type … into …`
adds three: after the triple click, after typing and after Enter.

**No keyboard shortcuts.** The keyboard only types printable text and presses Return or
BackSpace; any other key (Ctrl+A, Escape, Tab, F1…) raises `VisualBDD_AI::ForbiddenKey`.

### Targets

The quoted text names a point of the window. It is either window pixels, `"640, 400"`, or a
name from the targets file:

```yaml
# visual/targets.yml: window pixels for the size and start-up state the scenarios use
the Modify tab: [986, 68]
the red arrow of the gizmo: [352, 575]
```

Names are matched without regard to case. Measure them on a screenshot of the start-up state,
and measure again when the layout changes. Steps work without AI during the run, so the same
run can be reviewed in the chat or through the API.

### Preferred behaviours

A Markdown list with an ID per item; `##` headings name sections:

```markdown
## The 3D view

- **PB-10** The gizmo is drawn over the model, never hidden by it.
```

## The review

The initial prompt (`VisualBDD_AI::Prompt::INITIAL`) tells the reviewer to answer **only** with
messages, one per line:

```text
[INFO] #0: the box and the gizmo at the origin; Position X, Y and Z are 0 mm.
[INFO] #1: after the right click a box "Move origin along W (mm)" appears next to the green arrow.
[WARNING] #1-#2: the box is drawn on a black rectangle (PB-30).
[ERROR] #3: the plane did not move along the green axis.
```

- `[INFO]`: what the images show that agrees with the expected behaviour.
- `[WARNING]`: something doubtful or confusing, a preferred behaviour not followed without
  breaking the scenario, or a result the images do not show clearly.
- `[ERROR]`: the images contradict the scenario or an expected result, an expected result is not
  visible, or a preferred behaviour is clearly broken.

A sequence **passes** without `[ERROR]` lines; with `--strict` (or `VISUALBDD_AI_STRICT=1`) it
also needs no `[WARNING]` lines.

Every scenario leaves a folder in the output folder:

| File | Contents |
|---|---|
| `00-….png`, `01-….png` … | the screenshots, in order |
| `sequence.json` | the scenario, the operations, the expected results |
| `prompt.md` | the review request: the initial prompt, the scenario and the images in order |
| `review.txt` | the review, once it is written |

### In the Claude Code chat (default)

1. Run the suite (on a display): `bundle exec cucumber`. Scenarios pass when they could be
   played; their sequences wait for a review.
2. Ask Claude Code: *review the visual tests*. With the `visual-review` skill it lists the
   waiting sequences (`visualbdd_ai pending`), reads each `prompt.md` and its images in order,
   writes `review.txt`, and runs `visualbdd_ai verdict`.
3. `bundle exec visualbdd_ai verdict` exits 0 when every review passed, 1 when one failed and 2
   when a review is missing.

### Through the Claude API (option)

```bash
ant auth login   # or set ANTHROPIC_API_KEY
VISUALBDD_AI_JUDGE=api bundle exec cucumber      # review each scenario as it ends; fail on [ERROR]
bundle exec visualbdd_ai judge artifacts/visual  # or review recorded sequences later
```

The whole sequence goes in one request: the initial prompt as the (cached) system prompt, then
each operation followed by its screenshot. Screens larger than the API's image limits are scaled
down. Server-side fallbacks are on: when the model is overloaded, the API may answer with
another model instead of failing. Every review uses the API and costs money.

| Variable | Meaning |
|---|---|
| `VISUALBDD_AI_JUDGE` | `chat` (default) or `api` |
| `VISUALBDD_AI_MODEL` | Model of the API judge (default `claude-opus-5-5`) |
| `VISUALBDD_AI_EFFORT` | `low`, `medium` (default), `high`, `xhigh` or `max` |
| `VISUALBDD_AI_STRICT=1` | `[WARNING]` lines fail too |
| `VISUALBDD_AI_CACHE` | A folder that keeps the API's answers, keyed by a SHA-256 of each request |
| `VISUALBDD_AI_REPLAY=1` | Use only kept answers; a missing one fails (no API calls) |

## The command

```text
visualbdd_ai pending [FOLDER]            list the sequences that wait for a review
visualbdd_ai verdict [FOLDER] [--strict] read the reviews: exit 0 passed, 1 failed, 2 missing
visualbdd_ai judge [FOLDER] [--all]      review the waiting sequences (or all) through the API
visualbdd_ai install-claude [PROJECT]    add the visual-review skill to PROJECT/.claude/skills
```

## Ruby API

```ruby
require "visualbdd_ai"

app = VisualBDD_AI::Application.new(command: ["my-app"], size: [1440, 860]).start
sequence = VisualBDD_AI::Sequence.new(dir: "artifacts/visual/demo", title: "Orbit")
recorder = VisualBDD_AI::Recorder.new(app, sequence, targets: VisualBDD_AI::Targets.new("view" => [550, 490]))
recorder.start                                         # screenshot #0
recorder.drag("view", { dx: 200, dy: 0 }, button: :left)
sequence.expect("the model seen from another side")
VisualBDD_AI::ChatJudge.new.review(sequence)           # writes prompt.md for the chat
app.stop
```

`Mouse` (`click`, `double_click`, `triple_click`, `long_press`, `drag`, `scroll`) and `Keyboard`
(`type`, `press`) work without recording too; `RecordingBackend` replaces the display in tests.

## Developing

```bash
bundle install
bundle exec rake   # rubocop and the unit tests (offline: a fake display and a fake Claude)
```

## Moving to its own repository

The gem has no code, test or file outside this folder, and it has its own `Gemfile`,
`Rakefile`, `.rubocop.yml` and `.rspec`. To move it:

1. Copy the history of the folder: `git subtree split --prefix=ruby/VisualBDD_AI -b visualbdd_ai`
   and push that branch to the new repository.
2. Add a copy of the LGPL-3.0-or-later licence text (here in `LICENSES/` at the top of the
   SketchLinux repository) and a CI job that runs `bundle exec rake`.
3. Change `spec.homepage` in the gemspec, and the `Install` section above.
4. In SketchLinux, point the `Gemfile` at the new repository or the published gem.

## Licence

LGPL-3.0-or-later.
