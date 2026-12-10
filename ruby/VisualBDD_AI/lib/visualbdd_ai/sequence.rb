# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "json"

module VisualBDD_AI
  # What one scenario recorded: after every operation a screenshot, a text snapshot of the
  # window or both (by the scenario's mode), the operations themselves (to replay the run), the
  # expected results and the review. On disk it is a folder:
  #
  #   00-start.png, 00-start.txt, 01-….png …  the snapshots
  #   sequence.json                           the manifest, with the replayable steps
  #   prompt.md                               the review request (for the Claude Code chat)
  #   review.txt                              the review: [INFO], [WARNING] and [ERROR] lines
  class Sequence
    Frame = Data.define(:index, :file, :text_file, :action)
    Expectation = Data.define(:after, :text)

    FORMAT = "visualbdd_ai-sequence".freeze
    MANIFEST = "sequence.json".freeze
    PROMPT = "prompt.md".freeze
    REVIEW = "review.txt".freeze

    attr_reader :dir, :title, :scenario, :mode, :location, :frames, :expectations, :steps
    attr_accessor :behaviours, :check_behaviours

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
    def initialize(dir:, title:, scenario: nil, mode: Modes::VISUAL, location: nil, behaviours: nil)
      @dir = dir
      @title = title
      @scenario = scenario
      @mode = Modes.check(mode)
      @location = location
      @behaviours = behaviours
      @check_behaviours = false
      @frames = []
      @expectations = []
      @steps = []
      FileUtils.mkdir_p(dir)
      stale = Dir[File.join(dir, "*.{png,txt}")] + [MANIFEST, PROMPT].map { |f| File.join(dir, f) }
      FileUtils.rm_f(stale)
    end

    # Keeps what the window showed after `action`: a screenshot, a text snapshot or both.
    def add(action:, screenshot: nil, text: nil)
      raise Error, "a snapshot needs a screenshot or a text" unless screenshot || text

      index = frames.size
      base = format("%<i>02d-%<slug>s", i: index, slug: Sequence.slug(action)[0, 50])
      screenshot&.save(path("#{base}.png"))
      write_text(path("#{base}.txt"), text) if text
      frames << Frame.new(index: index, file: screenshot && "#{base}.png", text_file: text && "#{base}.txt",
                          action: action)
      frames.last
    end

    # An expected result, seen from the latest snapshot on.
    def expect(text)
      raise Error, "no snapshot yet to expect a result from" if frames.empty?

      expectations << Expectation.new(after: frames.last.index, text: text)
    end

    def path(file) = File.join(dir, file)
    def screenshot(frame) = Screenshot.load(path(frame.file))
    def text(frame) = File.read(path(frame.text_file), encoding: "UTF-8")
    def reviewed? = File.exist?(path(REVIEW))
    def report = Report.parse(File.read(path(REVIEW), encoding: "UTF-8"))

    def write_review(text) = write_text(path(REVIEW), text)

    # Writes the manifest and the review request; a review of an earlier run is removed.
    def save
      File.write(path(MANIFEST), JSON.pretty_generate(to_h))
      File.write(path(PROMPT), Prompt.markdown(self))
      self
    end

    def discard_review = FileUtils.rm_f(path(REVIEW))

    # The manifest. "steps" is a scenario of a plan: `visualbdd_ai replay` runs it again.
    def to_h
      {
        "format" => FORMAT, "version" => 1, "title" => title, "location" => location, "mode" => mode,
        "scenario" => scenario, "behaviours" => (behaviours if check_behaviours), "steps" => steps,
        "frames" => frames.map do |f|
          { "index" => f.index, "file" => f.file, "text_file" => f.text_file,
            "action" => f.action }
        end,
        "expectations" => expectations.map { |e| { "after" => e.after, "text" => e.text } }
      }
    end

    def self.slug(text) = text.to_s.downcase.gsub(/[^a-z0-9]+/, "-").gsub(/\A-|-\z/, "")

    private

    def write_text(file, text) = File.write(file, text.end_with?("\n") ? text : "#{text}\n")

    def restore(dir, data)
      @dir = dir
      @title = data.fetch("title")
      @scenario = data["scenario"]
      @mode = data.fetch("mode", Modes::VISUAL)
      @location = data["location"]
      @behaviours = data["behaviours"]
      @check_behaviours = !@behaviours.nil?
      @steps = data.fetch("steps", [])
      @frames = data.fetch("frames").map do |f|
        Frame.new(index: f["index"], file: f["file"], text_file: f["text_file"], action: f["action"])
      end
      @expectations = data.fetch("expectations").map { |e| Expectation.new(after: e["after"], text: e["text"]) }
    end
  end
end
