# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  class Converter
    # What the converter checks in a scenario: its review mode, how it starts and what there
    # is to review. Every finding becomes a Problem through `note`.
    module Checks
      private

      def outcome(fine, steps, mode, at, name)
        actions = steps.count { |s| Ops.action?(s) }
        note(:info, at, name, "#{fine ? "converted" : "not replayable"}: mode #{mode}, " \
                              "#{actions} mouse and keyboard operation(s)")
      end

      def mode_of(tags, at, name)
        mode = Modes.from_tags(tags)
        return mode if mode

        note(:warning, at, name, "no @visual or @text tag: reviewed as #{@config.default_mode} (the default)")
        @config.default_mode
      end

      def check(steps, mode, at, name)
        check_starts(steps, at, name)
        unless steps.any? { |s| %w[expect behaviours].include?(s["op"]) }
          note(:warning, at, name, "nothing to review: no expected result and no preferred behaviours")
        end
        return unless Modes.texts?(mode) && @config.text_probe.nil?

        note(:warning, at, name, "the #{mode} mode needs a text probe, and none is configured")
      end

      def check_starts(steps, at, name)
        starts = steps.each_index.select { |i| steps[i]["op"] == "start" }
        note(:error, at, name, "the scenario does not start the application first") unless starts.first&.zero?
        note(:error, at, name, "the application is started more than once") if starts.size > 1
      end
    end
  end
end
