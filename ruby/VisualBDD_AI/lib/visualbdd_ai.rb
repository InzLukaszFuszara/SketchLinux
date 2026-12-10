# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "visualbdd_ai/version"
require_relative "visualbdd_ai/errors"
require_relative "visualbdd_ai/png"
require_relative "visualbdd_ai/backend"
require_relative "visualbdd_ai/mouse"
require_relative "visualbdd_ai/keyboard"
require_relative "visualbdd_ai/screen"
require_relative "visualbdd_ai/targets"
require_relative "visualbdd_ai/behaviours"
require_relative "visualbdd_ai/scenario_text"
require_relative "visualbdd_ai/modes"
require_relative "visualbdd_ai/steps"
require_relative "visualbdd_ai/report"
require_relative "visualbdd_ai/diff"
require_relative "visualbdd_ai/prompt"
require_relative "visualbdd_ai/sequence"
require_relative "visualbdd_ai/recorder"
require_relative "visualbdd_ai/response_cache"
require_relative "visualbdd_ai/judges"
require_relative "visualbdd_ai/application"
require_relative "visualbdd_ai/configuration"
require_relative "visualbdd_ai/converter"
require_relative "visualbdd_ai/runner"

# Visual BDD with an AI reviewer. A scenario drives a desktop window with the mouse (and types
# values only where the window asks for them); a screenshot is taken after every operation; the
# sequence of screenshots is reviewed against the scenario and the preferred behaviours of the
# interface, as [INFO], [WARNING] and [ERROR] lines — by Claude in the Claude Code chat by
# default, or through the Claude API.
module VisualBDD_AI
end
