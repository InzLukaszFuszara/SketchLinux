# VisualBDD_AI Roadmap

The plan for VisualBDD_AI from its first version to 1.0. This is a living document: scope
changes are made by pull requests that edit this file. It holds the assumptions of the project
and the normative definitions (§3). Where the code lives, the checklist for a change and the
commands are in [KNOWLEDGE.md](KNOWLEDGE.md); how to use the gem is in [README.md](README.md).

| | |
|---|---|
| **Status** | V0 done: version 0.1.0 is used by the SketchLinux visual suite (62 scenarios, 9 feature files). The gem still lives in the SketchLinux repository. V1 (its own repository) is next; see §7 |
| **Code, comments, commits, docs** | English |
| **Licence** | LGPL-3.0-or-later ([§10](#10-licensing)) |
| **Ruby** | 3.3 or newer; Cucumber 9; `cucumber-gherkin` for the converter |
| **Platform** | X11 (a desktop session or Xvfb) with `xdotool` and ImageMagick |
| **First user** | [SketchLinux](https://github.com/InzLukaszFuszara/SketchLinux) (`visual/`, plans in `features/visual/plans/`) |

## Contents

1. [Vision](#1-vision)
2. [Assumptions and guiding principles](#2-assumptions-and-guiding-principles)
3. [Core concepts](#3-core-concepts) (normative: operations, snapshots, review modes, the
   review, plans, faults)
4. [Architecture](#4-architecture)
5. [Using the gem](#5-using-the-gem)
6. [Quality](#6-quality)
7. [Milestones](#7-milestones)
8. [After 1.0](#8-after-10)
9. [Risks](#9-risks)
10. [Licensing](#10-licensing)
11. [Withdrawn during the work](#11-withdrawn-during-the-work)

---

## 1. Vision

Automated tests check what a program computes. They rarely check what a person sees and does:
that a click lands on a control, that a drag moves the right thing, that an error is stated
where the person looks. Design reviews check that, by hand and rarely.

VisualBDD_AI makes such a review part of a test suite. A Cucumber scenario **drives a real
desktop window the way a person does**, with the mouse. After every operation a **snapshot** is
kept. **Claude reviews the whole sequence** against the behaviour the scenario describes and the
preferred behaviours of the interface. The review is a series of `[INFO]`, `[WARNING]` and
`[ERROR]` lines that a person can read and check against the snapshots.

The gem works for any desktop application on X11. The application only has to start from a
command. A text snapshot needs the application to describe its window in words, for example from
its accessibility tree.

## 2. Assumptions and guiding principles

1. **As a person uses the program.** Scenarios use the mouse: clicks, double and triple clicks,
   long presses, drags with the left, right and middle button, and the wheel. The keyboard only
   types values where the window asks for them (printable text, Return, BackSpace). Shortcuts
   are forbidden (`ForbiddenKey`). A test that passes with shortcuts says nothing about the mouse
   path.
2. **A snapshot after every operation.** The reviewer judges a sequence, not a final state: what
   happened after each operation, in order. An unexpected flicker, dialog or message between
   two steps counts too.
3. **The scenario is the specification.** The expected results are plain language
   (`Then the screen should show "…"`). The reviewer reads the scenario text, including the
   feature description and the Background, as Cucumber has it.
4. **The review is evidence, not a verdict alone.** Every line names the snapshot(s) it is
   about (`#3`, `#1-#2`) and, for a preferred behaviour, its ID (`PB-30`). A person can check any
   line against the files.
5. **A failure may be the application's or the test tool's.** A target that misses its control,
   a snapshot taken too early, a wrong text snapshot or diff, or an expected result the
   application was never meant to show are faults of the test, not of the application. The
   reviewer says which side is at fault and why (§3.6).
6. **The run needs no AI; the review does.** Recording is deterministic and offline. The review
   happens afterwards: in the Claude Code chat by default (no API key), or through the Claude
   API as an option (CI, batches). The same recorded sequence can be reviewed either way.
7. **Independent of any application.** The gem has no code, test or file outside its folder
   and knows nothing about SketchLinux. All that is particular to an application lives in the
   suite's settings file (command, environment, size, targets, text probe, start steps).
8. **Reproducible.** Feature files convert to JSON plans with every operation and its window
   pixels. A plan or a recorded `sequence.json` replays without Cucumber. API answers can be
   kept and replayed (`VISUALBDD_AI_CACHE`, `VISUALBDD_AI_REPLAY=1`).
9. **Cheap where possible.** A scenario takes only the snapshots its review mode needs. Text
   snapshots go to the reviewer as diffs. The initial prompt is the cached system prompt of the
   API judge.
10. **Tested offline.** The gem's unit tests use a fake display (`RecordingBackend`) and a fake
    Claude. No test needs a display, a network or an API key.

## 3. Core concepts

This section is normative: the code, the README and the skill template follow it. A change here
comes first, then the code.

### 3.1 Operations `[VB-1]`

Every step of a visual scenario becomes zero or more **operations**: plain Hashes that JSON
keeps as they are. The step list (`Steps`) is the only definition. Cucumber, the converter and
replay all use it.

| `op` | Fields | Snapshot after it |
|---|---|---|
| `start` | `env` | #0, the application after it started |
| `click` | `target`, `button`, `count` (1–3) | yes |
| `long_press` | `target`, `button`, `seconds` (default 1.5) | yes |
| `drag` | `from`, `to` or `offset`, `button` (moves in small steps) | yes |
| `scroll` | `target`, `direction`, `notches` | yes |
| `type` | `text` (printable only) | yes |
| `press` | `key` (`Return`, `KP_Enter` or `BackSpace`) | yes |
| `expect` | `text` (an expected result) | no |
| `behaviours` | (none) | no |

`I type "…" into "…"` is three operations: a triple click on the field, typing, Return. A
scenario starts the application exactly once, before any other operation.

### 3.2 Targets `[VB-2]`

A target is a point of the window: window pixels (`"640, 400"`) or a name from the targets file
(matched without regard to case). Names hold for one window size and start-up state, measured
on a snapshot. The converter resolves every target to pixels (`at`, `from_at`, `to_at`). An
unknown name is a conversion error.

### 3.3 Snapshots and review modes `[VB-3]`

| Tags | Mode | Kept after every operation |
|---|---|---|
| `@visual` | `visual` | a screenshot (PNG) |
| `@text` | `text` | a text snapshot (from the suite's text probe) |
| `@visual @text` | `visual+text` | both |

A tag on the feature applies to all its scenarios. A scenario without a tag is reviewed in the
`default_mode` (`visual`), with a conversion warning. Snapshots are numbered from #0 and named
after their operation (`03-left-button-drag-from-…-to-….png`).

In the text modes snapshot #0 goes to the reviewer in full and each later one **as a line diff
against the one before**: LCS order, `- ` removed, `+ ` added, one unchanged line of context,
`  …` for unchanged lines left out. The diff follows the order of the lines, so a changed line
shows even when the same text appears elsewhere.

A text probe must be stable: no clocks, frame times or other values that change on their own.

### 3.4 The sequence `[VB-4]`

One folder per scenario in the output folder: the snapshots, `sequence.json` (format
`visualbdd_ai-sequence`, version 1: title, location, mode, expected results and the replayable
`steps`), `prompt.md` (the review request) and, once written, `review.txt`.

### 3.5 The review `[VB-5]`

The reviewer answers **only** with lines that start with a level tag. A line without a tag
continues the message before it. Text before the first tag is kept as a warning.

- `[INFO]`: what the snapshots show that agrees with the expected behaviour.
- `[WARNING]`: something doubtful or confusing, a preferred behaviour not followed without
  breaking the scenario, or a result the snapshots do not show clearly.
- `[ERROR]`: the snapshots contradict the scenario or an expected result, an expected result is
  not visible, or a preferred behaviour is clearly broken.

A sequence **passes** without `[ERROR]` lines. In strict mode (`--strict`,
`VISUALBDD_AI_STRICT=1`) it also needs no `[WARNING]` lines. `visualbdd_ai verdict` exits 0
when every review passed, 1 when one failed and 2 when a review is missing.

Preferred behaviours are a Markdown list with an ID per item (`- **PB-10** …`) under `##`
section headings. The step `the sequence should follow the preferred behaviours` adds them to
the review.

### 3.6 Who is at fault `[VB-6]`

For every `[ERROR]` the reviewer, and in the chat the `visual-review` skill, decides whether
the snapshots point to the **application** or to the **test tool**, with the evidence:

| Points to the test tool | Points to the application |
|---|---|
| the pointer or click lands beside the named control | the control was hit and reacted wrongly |
| the snapshot was taken before the window settled (an animation, a half-drawn view) | the wrong state stays in later snapshots |
| the text snapshot or its diff contradicts the screenshot | screenshot and text agree on the wrong result |
| the expected result asks for something the application was never meant to show | a stated or preferred behaviour is broken |

When it is unclear, the scenario runs once more, alone, before a fault is reported.

### 3.7 Plans `[VB-7]`

`visualbdd_ai convert` writes one plan per feature file: format `visualbdd_ai-plan`, version 1,
with `generator`, `source`, `feature` and `scenarios` (`name`, `location`, `tags`, `mode`,
`replayable`, `text`, `steps`). Backgrounds, outlines and tags are expanded as Cucumber expands
them. A **start step** of the suite (`c.start_step(regexp) { … env }`) keeps its environment in
the plan, so that replay starts the application in the same state.

The conversion log has one line per finding, `LEVEL file:line [scenario] message`, and a
summary line. `ERROR` makes a scenario not replayable (a syntax error, an unknown step, an
unknown target, a forbidden key, no start or two starts). `WARNING` marks a likely mistake (no
mode tag, nothing to review, a text mode without a probe, a file without scenarios). `INFO`
lists each converted scenario. The command exits 1 when the log has errors.

A change to the plan or sequence format raises its `version` and keeps reading the earlier
one.

## 4. Architecture

```text
feature files ──► Steps (one vocabulary) ──► Cucumber steps ─┐
                         │                                   ├─► Recorder ──► Sequence ──► Judge ──► Report
                         └──────► Converter ──► JSON plan ───┴─► Runner (replay)
```

| Layer | Classes | Role |
|---|---|---|
| Display | `XdotoolBackend`, `RecordingBackend` (tests) | pointer, buttons, keys, window capture |
| Input | `Mouse`, `Keyboard` | gestures of a person; `ForbiddenKey` |
| Application | `Application`, `Configuration`, `Screen`, `Screenshot`, `Png` | start, place and stop the window; capture |
| Scenario | `Steps`, `Targets`, `Behaviours`, `Modes`, `ScenarioText` | step vocabulary, named points, preferred behaviours, review modes |
| Recording | `Recorder`, `Sequence` | operations, snapshots, `sequence.json` |
| Plans | `Converter` (+ `checks`), `Runner` | feature files to JSON plans; replay |
| Review | `Prompt`, `Diff`, `ChatJudge`, `ApiJudge` (`ClaudeTransport`), `ResponseCache`, `Report` | the request, text diffs, the two judges, kept answers, parsing the lines |
| Front ends | `cucumber.rb`, `CLI` (`plans`, `reviews`), `exe/visualbdd_ai`, `templates/claude` | Cucumber hooks, the command, the Claude Code skill |

The gem has one runtime dependency (`cucumber-gherkin`). The `anthropic` gem is optional and
loaded only by the API judge.

## 5. Using the gem

The README is the user manual: install, settings file, step table, review modes, targets,
preferred behaviours, both ways of reviewing, plans, the command and the Ruby API. Every
user-visible change updates the README in the same commit, and the skill template
(`templates/claude/skills/visual-review/SKILL.md`) when the review process changes.

## 6. Quality

- **Unit tests** (`rspec`, offline): a fake display records every event, and a fake Claude
  answers reviews. Each class has a spec. Converter specs cover every log level.
- **Style**: `rubocop` with the gem's own `.rubocop.yml` (line length 120). Metrics are fixed by
  splitting code, not by disabling cops.
- **`bundle exec rake`** runs both. In SketchLinux, `rake spec:visual` runs the specs and
  `rake visual:plans` checks that the plans match the feature files.
- **Use in a real suite**: SketchLinux runs the suite by hand (`rake visual`) and reviews it in
  the chat. Every fault of the tool found there gets a spec before its fix (the LCS diff came
  from such a fault).
- Never skip, disable or quarantine a test.

## 7. Milestones

| # | Version | Goal | State |
|---|---|---|---|
| V0 | 0.1 | Mouse and keyboard operations, screenshots, chat and API review, review modes with text snapshots, JSON plans, replay, conversion log, fault attribution | done |
| V1 | 0.2 | Its own repository and CI | next |
| V2 | 0.3 | Robust recording: wait until the window settles, find targets by accessible name | planned |
| V3 | 0.4 | Wayland and more platforms | planned |
| V4 | 0.5 | Reports for people: an HTML page per run with the snapshots beside the review | planned |
| V5 | 1.0 | Stable step vocabulary, plan and sequence formats; published on RubyGems | planned |

### V0 — Foundation (0.1.0) — done

- [x] `Mouse` (click, double and triple click, long press, drag, wheel) and `Keyboard` (typed
      values, Return, BackSpace; `ForbiddenKey`) on `xdotool`.
- [x] `Application`: start from a command and environment, fresh folders, window placement and
      size, stop.
- [x] Cucumber steps from one vocabulary; start steps of the suite.
- [x] A snapshot after every operation; `sequence.json` with replayable steps.
- [x] Review in the Claude Code chat (`prompt.md`, skill `visual-review`, `pending`,
      `verdict`) and through the Claude API (one request per sequence, cached system prompt,
      server-side fallbacks, response cache and replay).
- [x] Review modes `@visual`, `@text`, both; text probe; text diffs (LCS).
- [x] `convert` to JSON plans with a conversion log; `replay` of a plan or a sequence.
- [x] The reviewer says whether a failure lies in the application or in the test tool.
- [x] Offline unit tests and rubocop.

### V1 — Its own repository (0.2)

- [ ] Move with history (`git subtree split --prefix=ruby/VisualBDD_AI`), see the README.
- [ ] Licence text, `REUSE.toml`, CI that runs `bundle exec rake` on every push.
- [ ] Release notes per version (`docs/releases/`), a changelog.
- [ ] SketchLinux takes the gem from the new repository.

### V2 — Robust recording (0.3)

- [ ] Wait until the window settles before a snapshot (two equal captures, or a probe that
      says so), instead of a fixed settle time.
- [ ] Targets by accessible name and role, from the text probe's report, with pixels as the
      fallback; the converter checks that every named target exists.
- [ ] Mark in the review prompt which snapshot shows the pointer where.

### V3 — More platforms (0.4)

- [ ] A Wayland backend (e.g. through a compositor's test interface or `ydotool`), behind the
      same backend interface as `XdotoolBackend`.
- [ ] A text probe through AT-SPI, for applications without a report of their own.

### V4 — Reports for people (0.5)

- [ ] An HTML report per run: each scenario's snapshots in order, the review lines linked to
      their snapshots, the fault attribution.
- [ ] A summary across runs: which scenarios failed before and now pass.

### V5 — 1.0

- [ ] The step vocabulary, the plan and sequence formats and the review line format frozen
      (version 1 read for ever).
- [ ] Published on RubyGems; documentation for a suite from scratch.

## 8. After 1.0

- Other reviewers behind the judge interface, such as a local model for a quick first pass.
- Scenarios recorded from a person's session and turned into a draft feature file.
- Comparing a sequence with an approved one, to point the reviewer at what changed.

## 9. Risks

| Risk | Answer |
|---|---|
| The reviewer misses a fault or reports one that is not there | Evidence per line; a person can check every line; fault attribution; strict mode; rerun when unclear |
| Targets in pixels break when the layout changes | Measure on snapshot #0; the converter checks names; V2: targets by accessible name |
| A snapshot taken too early | A fixed settle time now; V2: wait until the window settles |
| API costs | Chat review by default; text modes and diffs; cached system prompt; response cache |
| Flaky runs (timing, the display) | Rerun a failed scenario alone before reporting; replay from plans |
| The gem grows tied to SketchLinux | No file outside its folder; everything particular in the settings file; V1 moves it out |

## 10. Licensing

The gem is LGPL-3.0-or-later. Every code file has an SPDX header. The documentation is covered
by the licence settings of the repository it lives in (`REUSE.toml`).

## 11. Withdrawn during the work

| What | Version | Why | Instead |
|---|---|---|---|
| Keyboard shortcuts in scenarios | 0.1 (never added) | A test that uses shortcuts says nothing about the mouse path | Typed values, Return and BackSpace only |
| Line diff as a set difference | 0.1 | It dropped a changed line when the same text appeared elsewhere in the window | LCS diff with context (§3.3) |
