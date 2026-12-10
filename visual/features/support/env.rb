# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Visual scenarios of SketchLinux with the VisualBDD_AI gem (wiki: Visual tests). The window is
# driven with the mouse; after every operation a screenshot (@visual), a text snapshot (@text)
# or both are kept, and Claude reviews the sequence: in the Claude Code chat by default, through
# the API with VISUALBDD_AI_JUDGE=api.
load File.expand_path("../../visualbdd_ai.rb", __dir__)
require "visualbdd_ai/cucumber"
