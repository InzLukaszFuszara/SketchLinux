# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # How a scenario is reviewed. After every operation the recorder keeps a screenshot
  # ("visual"), a text snapshot of the window ("text") or both ("visual+text"); the reviewer
  # gets only those. A scenario chooses with the tags @visual and @text (both tags: both).
  module Modes
    VISUAL = "visual".freeze
    TEXT = "text".freeze
    BOTH = "visual+text".freeze
    ALL = [TEXT, VISUAL, BOTH].freeze

    module_function

    # @param tags [Array<String>] e.g. ["@visual", "@text"]
    # @return [String, nil] nil when neither tag is there
    def from_tags(tags)
      visual = tags.include?("@visual")
      text = tags.include?("@text")
      return BOTH if visual && text
      return VISUAL if visual

      TEXT if text
    end

    def check(mode)
      raise Error, "unknown review mode #{mode.inspect} (use #{ALL.join(", ")})" unless ALL.include?(mode)

      mode
    end

    def images?(mode) = mode != TEXT
    def texts?(mode) = mode != VISUAL
  end
end
