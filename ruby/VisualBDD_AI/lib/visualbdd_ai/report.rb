# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # One line of a review.
  Message = Data.define(:level, :text) do
    def to_s = "[#{level.to_s.upcase}] #{text}"
  end

  # A review of a sequence: lines that start with [INFO], [WARNING] or [ERROR]. A line without a
  # tag continues the message before it; text before the first tag is kept as a warning.
  class Report
    LINE = /\A\s*\[(INFO|WARNING|ERROR)\]\s*(.*)\z/
    LEVELS = %i[info warning error].freeze

    attr_reader :messages

    def self.parse(text)
      messages = []
      tagged = false
      text.to_s.each_line(chomp: true) do |line|
        next if line.strip.empty?

        if (m = LINE.match(line))
          messages << { level: m[1].downcase.to_sym, text: m[2].strip }
          tagged = true
        elsif messages.any?
          messages.last[:text] = "#{messages.last[:text]} #{line.strip}".strip
        else
          messages << { level: :warning, text: "text outside the review format: #{line.strip}" }
        end
      end
      raise ReviewError, "the review has no [INFO], [WARNING] or [ERROR] lines" unless tagged

      new(messages.map { |m| Message.new(**m) })
    end

    def initialize(messages)
      @messages = messages
    end

    def errors = messages.select { |m| m.level == :error }
    def warnings = messages.select { |m| m.level == :warning }
    def infos = messages.select { |m| m.level == :info }

    # Passes without [ERROR] lines; with `strict`, also without [WARNING] lines.
    def passed?(strict: false) = errors.empty? && (!strict || warnings.empty?)

    def summary = "#{errors.size} error(s), #{warnings.size} warning(s), #{infos.size} info"

    def to_s = messages.join("\n")
  end
end
