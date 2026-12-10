# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # One preferred behaviour of the interface.
  Behaviour = Data.define(:id, :text, :section) do
    def to_s = section ? "#{id} (#{section}): #{text}" : "#{id}: #{text}"
  end

  # The preferred behaviours of an interface, read from a Markdown file whose items look like
  # `- **PB-01** The main view takes most of the window …` (continuation lines are indented;
  # `##` headings name sections).
  class Behaviours
    include Enumerable

    ITEM = /\A- \*\*([A-Za-z]+-\d+)\*\*\s+(.*)\z/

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

    # The list as the reviewer reads it.
    def to_prompt = @items.map { |item| "- #{item}" }.join("\n")
  end
end
