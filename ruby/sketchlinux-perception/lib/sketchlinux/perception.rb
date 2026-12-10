# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "perception/version"
require_relative "perception/errors"
require_relative "perception/png"
require_relative "perception/backend"
require_relative "perception/mouse"
require_relative "perception/keyboard"
require_relative "perception/screen"
require_relative "perception/behaviours"
require_relative "perception/response_cache"
require_relative "perception/judge"
require_relative "perception/session"
require_relative "perception/scenario_text"

module SketchLinux
  # Perceptual tests: a scenario is driven with the mouse (and typed values only), and an AI
  # model looks at PNG screenshots the way a person would, against the scenario's text and
  # the list of preferred behaviours of the interface.
  module Perception
  end
end
