# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # One preferred behaviour of the interface.
    Behaviour = Data.define(:id, :text, :section) do
      def to_s = "#{id} (#{section}): #{text}"
    end

    # The list of preferred behaviours, read from a Markdown file whose items look like
    # `- **PB-01** The 3D view takes most of the window …` (continuation lines are indented).
    class Behaviours
      include Enumerable

      ITEM = /\A- \*\*([A-Z]+-\d+)\*\*\s+(.*)\z/

      def self.load(path) = parse(File.read(path, encoding: "UTF-8"))

      def self.parse(markdown)
        items = []
        section = nil
        markdown.each_line(chomp: true) do |line|
          if (heading = line[/\A##+\s+(.*)\z/, 1])
            section = heading.strip
          elsif (match = ITEM.match(line))
            items << { id: match[1], text: match[2].strip, section: section }
          elsif items.any? && line.match?(/\A\s{2,}\S/)
            items.last[:text] = "#{items.last[:text]} #{line.strip}"
          end
        end
        new(items.map { |item| Behaviour.new(**item) })
      end

      def initialize(items)
        ids = items.map(&:id)
        duplicate = ids.find { |id| ids.count(id) > 1 }
        raise Error, "behaviour #{duplicate} is listed twice" if duplicate

        @items = items
      end

      def each(&) = @items.each(&)

      def [](id) = @items.find { |item| item.id == id }

      def ids = @items.map(&:id)

      # The list as the judge reads it.
      def to_prompt = @items.map { |item| "- #{item}" }.join("\n")
    end
  end
end
