# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # The text of a scenario as the judge reads it: the feature's title and description, its
    # Background and the scenario's own steps, cut from the feature file.
    module ScenarioText
      START = /\A\s*(Scenario|Scenario Outline|Example|Rule):/
      BACKGROUND = /\A\s*Background:/

      module_function

      # @param source [String] the feature file
      # @param line [Integer] the scenario's line (1-based), as Cucumber reports it
      def extract(source, line)
        lines = source.lines(chomp: true)
        header = lines.take_while { |l| !l.match?(START) && !l.match?(BACKGROUND) }
        background = block(lines, lines.index { |l| l.match?(BACKGROUND) })
        scenario = block(lines, line - 1)
        [header, background, scenario].map { |part| strip(part) }.reject(&:empty?).join("\n\n")
      end

      def block(lines, first)
        return [] unless first

        rest = lines[(first + 1)..].take_while { |l| !boundary?(l) }
        [lines[first], *rest]
      end

      def boundary?(line) = line.match?(START) || line.match?(BACKGROUND) || line.strip.start_with?("@")

      def strip(lines)
        lines.reject { |l| l.strip.start_with?("#", "@") }.map(&:rstrip).join("\n").strip
      end
    end
  end
end
