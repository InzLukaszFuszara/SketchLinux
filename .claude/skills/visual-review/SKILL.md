---
name: visual-review
description: Review the screenshot sequences that VisualBDD_AI recorded (visual BDD scenarios) and write each review as [INFO], [WARNING] and [ERROR] lines. Use when the user asks to review visual tests, when a test run says sequences wait for a review, or after running the visual scenarios.
---

<!--
SPDX-FileCopyrightText: 2026 SketchLinux contributors
SPDX-License-Identifier: LGPL-3.0-or-later
-->

# Review visual BDD sequences

VisualBDD_AI ran BDD scenarios against a desktop window with the mouse and took a screenshot
after every operation. Each scenario left a folder (by default under `artifacts/visual/`) with
numbered PNG files, `sequence.json` and `prompt.md`. You are the reviewer.

1. List the folders that wait for a review:

   ```bash
   bundle exec visualbdd_ai pending
   ```

   (Give the folder as an argument if the suite writes somewhere else.) If the list is empty and
   the user wants a new run, run the visual scenarios first (the project's README or wiki says
   how, e.g. `bundle exec rake visual`).

2. For every `prompt.md` in the list, one at a time:
   - Read `prompt.md` in full. Its *Instructions* section is the initial prompt: follow it
     exactly.
   - Read every image file it names, in order from `#0`, with the Read tool, and look at each
     one. Compare each image with the one before it.
   - Write your answer to `review.txt` in the same folder. The file holds only lines that start
     with `[INFO]`, `[WARNING]` or `[ERROR]`, each beginning with the images it is about
     (`#2:` or `#3-#5:`). No other text.
   - Judge only what the images show. If an expected result cannot be seen, that is an
     `[ERROR]`; if it is unclear, a `[WARNING]`.

3. Give the result:

   ```bash
   bundle exec visualbdd_ai verdict
   ```

   It exits 0 when every review passed, 1 when a review has an `[ERROR]` line, and 2 when a
   review is still missing. Tell the user the outcome and quote the `[ERROR]` and `[WARNING]`
   lines.

Do not change the screenshots, `sequence.json` or `prompt.md`, and do not rerun a scenario
just to get a different picture. Review what was recorded.
