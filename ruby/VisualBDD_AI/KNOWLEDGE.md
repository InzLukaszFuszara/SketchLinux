# KNOWLEDGE — maintaining VisualBDD_AI with Claude

Working notes for an AI assistant (Claude Code) maintaining this gem. Read this file first; it
replaces exploring the folder. The plan and the normative definitions are in
[ROADMAP.md](ROADMAP.md), the user manual in [README.md](README.md).

## 1. Ground rules

- Talk to the maintainer in **Polish**; code, comments, commits and docs in **English**.
- **Independence**: no code, test, file or word of any particular application in the gem.
  What is particular to an application belongs in the suite's settings file, not here.
- **The mouse is the interface**: never add a step that sends a keyboard shortcut. Only typed
  values, Return and BackSpace (`Keyboard::ALLOWED_KEYS`).
- **One vocabulary**: a step exists only in `Steps`. Cucumber, the converter and replay use
  that one list. Do not define a step anywhere else.
- Tests first: a spec in `spec/` before code. Specs stay offline (`RecordingBackend`, a fake
  Claude): no display, network or API key.
- ROADMAP §3 is normative: change it first, then the code, the README and the skill template.
- A change to the plan or sequence format raises its `version` and keeps reading the old one.
- SPDX header on every new code file: `SketchLinux contributors`, `LGPL-3.0-or-later`.
- Never skip, disable or quarantine a test. Fix rubocop metrics by splitting code, not with
  `rubocop:disable`.
- No model identifiers, e-mail addresses or personal paths in commits, code or docs. The one
  exception is the default model of the API judge (`VISUALBDD_AI_MODEL`).
- The Claude API costs money: never run the API judge, or `judge`, unless asked. Reviews in the
  chat cost nothing extra.
- Do not create pull requests or releases, approve or merge unless asked. No force-push.

## 2. Map (where things are)

| Area | Path |
| --- | --- |
| Entry point, require order | `lib/visualbdd_ai.rb` |
| Settings (`configure`, start steps, text probe) | `lib/visualbdd_ai/configuration.rb` |
| Display backend (`xdotool`, capture) and the test fake | `lib/visualbdd_ai/backend.rb` |
| Gestures, typed values | `lib/visualbdd_ai/mouse.rb`, `keyboard.rb` |
| Starting the window, capture, PNG size | `application.rb`, `screen.rb`, `png.rb` |
| Step vocabulary (one list, groups: start, click, gesture, keyboard, review) | `steps.rb` |
| Targets, preferred behaviours, review modes, scenario text | `targets.rb`, `behaviours.rb`, `modes.rb`, `scenario_text.rb` |
| Recording a sequence | `recorder.rb`, `sequence.rb` |
| Feature files to plans; checks for the log | `converter.rb`, `converter/checks.rb` |
| Replay of a plan or a `sequence.json` | `runner.rb` |
| Review request, text diff | `prompt.rb` (`Prompt::INITIAL`), `diff.rb` |
| Judges, kept API answers, parsing a review | `judges.rb`, `response_cache.rb`, `report.rb` |
| Cucumber steps and hooks | `cucumber.rb` |
| The command | `exe/visualbdd_ai`, `cli.rb` (`COMMANDS`), `cli/plans.rb`, `cli/reviews.rb` |
| Claude Code skill (installed by `install-claude`) | `templates/claude/skills/visual-review/SKILL.md` |
| Errors | `errors.rb` (`Error`, `ForbiddenKey`, `UnknownTarget`, `ReviewError`, `CacheMiss`) |
| Specs | `spec/*_spec.rb`, helpers in `spec/spec_helper.rb` |

Every file is small (under 160 lines). In SketchLinux the gem is used by `visual/` (settings,
features, targets, preferred behaviours), `features/visual/plans/` (plans and logs) and
`.claude/skills/visual-review/` (the installed skill).

## 3. Checklist for a change (touch only the layers it needs)

1. ROADMAP §3, when a definition changes (an operation, a mode, the review format, a format
   version).
2. A spec that fails first (`spec/<area>_spec.rb`).
3. A new step: its pattern and operations in `steps.rb` (the right group), its execution in
   `recorder.rb`, its checks in `converter/checks.rb` when it can go wrong, its row in the
   README step table and its row in ROADMAP §3.1 if it adds an operation.
4. Review changes: `prompt.rb` (`INITIAL`) and the skill template, then reinstall the skill
   where it is used (`bundle exec visualbdd_ai install-claude .` in SketchLinux).
5. A new command or option: `cli.rb`, `cli/*.rb`, the README section *The command*.
6. In SketchLinux after a change that affects plans: `bundle exec rake visual:convert`, and
   commit the regenerated `features/visual/plans/`.
7. Docs: README (it is the user manual), ROADMAP checkboxes, and, in SketchLinux, the release
   notes of its next version and the wiki page *Visual tests*.
8. Something removed: a row in ROADMAP §11 *Withdrawn during the work*.

## 4. Commands

```bash
cd ruby/VisualBDD_AI
bundle exec rspec                               # unit tests, offline
bundle exec rspec spec/sequence_spec.rb:42      # one example
bundle exec rubocop
bundle exec rake                                # both

# From the SketchLinux root:
bundle exec rake spec:visual                    # the gem's specs
bundle exec rake visual:convert                 # plans and logs in features/visual/plans/
bundle exec rake visual:plans                   # check the plans match the feature files
Xvfb :99 -screen 0 1600x1000x24 &               # a display for real runs
DISPLAY=:99 bundle exec cucumber --profile visual visual/features/section_tab.feature:31
bundle exec visualbdd_ai pending                # sequences waiting for a review
bundle exec visualbdd_ai verdict                # 0 passed, 1 failed, 2 missing
bundle exec visualbdd_ai replay features/visual/plans/X.json --scenario "text" --config visual/visualbdd_ai.rb
```

API judge (only when asked; it costs money):

```bash
ant auth login   # or set ANTHROPIC_API_KEY
VISUALBDD_AI_JUDGE=api bundle exec cucumber --profile visual
```

If Claude Code warns that its own `/login` is expiring or has ended, run `/login` first.
Server-side fallbacks are on: an overloaded model may be answered by another one.

## 5. Reviewing in the chat

1. `visualbdd_ai pending` lists the folders. For each: read `prompt.md`, then the snapshots in
   order (`.png` with Read, `.txt` as text).
2. Write `review.txt`: only `[INFO]`, `[WARNING]`, `[ERROR]` lines, each naming its snapshot(s)
   and, for a preferred behaviour, its ID.
3. For every `[ERROR]`, decide: application or test tool (ROADMAP §3.6), with the evidence.
   When unclear, rerun the scenario once, alone.
4. `visualbdd_ai verdict`, and report the results in a few lines.

## 6. Saving tokens

- Start from §2 and §3; do not list the folder.
- `grep -n` with a narrow pattern, then read the lines around it.
- Run one spec file first, the whole suite once before committing.
- In the chat review, read the text snapshots as diffs from `prompt.md`; open screenshots only
  in the visual modes.
- Keep logs in files and filter them (`| tail`, `| grep -E`). Do not paste diffs, logs or code
  into replies; report results with commit ids.
- Do not use sub-agents unless asked.

## 7. Current design notes (keep short; update when they change)

- Version 0.1.0; plan and sequence formats version 1.
- The recorder waits a fixed `settle` time (1 s) before each snapshot. No settle detection yet
  (ROADMAP V2).
- `type … into …` triple-clicks the field first, to select its text, and ends with Return.
- Drags move in small steps, so that applications see motion events, not a jump.
- Text snapshots: #0 in full, later ones as LCS line diffs with one line of context.
- The API judge sends the whole sequence in one request; the initial prompt is the cached
  system prompt; screens larger than the API's image limits are scaled down.
- Start steps of a suite return environment variables, which the plans keep for replay.
- The gem lives in `ruby/VisualBDD_AI` of SketchLinux and is ready to move out (README:
  *Moving to its own repository*).
