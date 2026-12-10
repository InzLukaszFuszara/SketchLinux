# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "json"

module VisualBDD_AI
  # The screenshots of one scenario, one after every operation, with what each operation was,
  # the expected results and where the review is kept. On disk it is a folder:
  #
  #   00-start.png, 01-….png …  the screenshots
  #   sequence.json             the manifest
  #   prompt.md                 the review request (for the Claude Code chat)
  #   review.txt                the review: [INFO], [WARNING] and [ERROR] lines
  class Sequence
    Frame = Data.define(:index, :file, :action)
    Expectation = Data.define(:after, :text)

    MANIFEST = "sequence.json".freeze
    PROMPT = "prompt.md".freeze
    REVIEW = "review.txt".freeze

    attr_reader :dir, :title, :scenario, :frames, :expectations
    attr_accessor :behaviours

    # Every sequence folder under `root` (folders with a manifest), sorted.
    def self.all(root)
      Dir[File.join(root, "**", MANIFEST)].map { |path| load(File.dirname(path)) }.sort_by(&:dir)
    end

    def self.load(dir)
      data = JSON.parse(File.read(File.join(dir, MANIFEST), encoding: "UTF-8"))
      sequence = allocate
      sequence.send(:restore, dir, data)
      sequence
    end

    # Starts an empty sequence in `dir`, removing what an earlier run left there.
    def initialize(dir:, title:, scenario: nil, behaviours: nil)
      @dir = dir
      @title = title
      @scenario = scenario
      @behaviours = behaviours
      @frames = []
      @expectations = []
      FileUtils.mkdir_p(dir)
      FileUtils.rm_f(Dir[File.join(dir, "*.png")] + [MANIFEST, PROMPT, REVIEW].map { |f| File.join(dir, f) })
    end

    # Keeps a screenshot taken after `action`.
    def add(screenshot, action:)
      index = frames.size
      file = format("%<i>02d-%<slug>s.png", i: index, slug: Sequence.slug(action)[0, 50])
      screenshot.save(File.join(dir, file))
      frames << Frame.new(index: index, file: file, action: action)
      frames.last
    end

    # An expected result, seen from the latest screenshot on.
    def expect(text)
      raise Error, "no screenshot yet to expect a result from" if frames.empty?

      expectations << Expectation.new(after: frames.last.index, text: text)
    end

    def path(file) = File.join(dir, file)
    def screenshot(frame) = Screenshot.load(path(frame.file))
    def reviewed? = File.exist?(path(REVIEW))
    def report = Report.parse(File.read(path(REVIEW), encoding: "UTF-8"))

    def write_review(text) = File.write(path(REVIEW), text.end_with?("\n") ? text : "#{text}\n")

    # Writes the manifest and the review request.
    def save
      File.write(path(MANIFEST), JSON.pretty_generate(to_h))
      File.write(path(PROMPT), Prompt.markdown(self))
      self
    end

    def to_h
      { "title" => title, "scenario" => scenario, "behaviours" => behaviours,
        "frames" => frames.map { |f| { "index" => f.index, "file" => f.file, "action" => f.action } },
        "expectations" => expectations.map { |e| { "after" => e.after, "text" => e.text } } }
    end

    def self.slug(text) = text.to_s.downcase.gsub(/[^a-z0-9]+/, "-").gsub(/\A-|-\z/, "")

    private

    def restore(dir, data)
      @dir = dir
      @title = data.fetch("title")
      @scenario = data["scenario"]
      @behaviours = data["behaviours"]
      @frames = data.fetch("frames").map { |f| Frame.new(index: f["index"], file: f["file"], action: f["action"]) }
      @expectations = data.fetch("expectations").map { |e| Expectation.new(after: e["after"], text: e["text"]) }
    end
  end
end
