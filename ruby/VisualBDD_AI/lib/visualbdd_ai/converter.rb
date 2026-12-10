# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "json"
require "gherkin"
require_relative "converter/checks"

module VisualBDD_AI
  # Converts Gherkin feature files written for VisualBDD_AI into JSON plans: for every scenario
  # (backgrounds, outlines and tags expanded as Cucumber does) its review mode and the sequence of
  # mouse and keyboard operations, with the window pixels of every target, which
  # `visualbdd_ai replay` runs again without Cucumber. Problems are collected for the log.
  class Converter
    FORMAT = "visualbdd_ai-plan".freeze
    SHORTCUT = /\b(press|ctrl|alt|shift|super|shortcut|key)\b/i
    SHORTCUT_HINT = " (no keyboard shortcuts: only typed values, Enter and Backspace)".freeze

    Problem = Data.define(:level, :location, :scenario, :message) do
      def to_s = "#{level.to_s.upcase.ljust(7)} #{location}#{" [#{scenario}]" if scenario} #{message}"
    end

    include Checks

    attr_reader :problems

    def initialize(config: VisualBDD_AI.config)
      @config = config
      @problems = []
    end

    # Writes one plan per feature file into `out` and the log to `log`.
    # @return [Array<Hash>] the plans
    def convert(paths, out:, log:)
      FileUtils.mkdir_p(out)
      plans = paths.map do |path|
        plan = convert_file(path)
        File.write(File.join(out, "#{File.basename(path, ".feature")}.json"), "#{JSON.pretty_generate(plan)}\n")
        plan
      end
      write_log(log, plans)
      plans
    end

    # @return [Hash] the plan of one feature file
    def convert_file(path)
      source = File.read(path, encoding: "UTF-8")
      feature, pickles = parse(path, source)
      lines = feature ? node_lines(feature) : {}
      scenarios = pickles.map { |pickle| scenario(path, source, pickle, lines) }
      note(:warning, path, nil, "the file has no scenarios") if scenarios.empty? && feature
      { "format" => FORMAT, "version" => 1, "generator" => "VisualBDD_AI #{VERSION}", "source" => path,
        "feature" => feature&.name, "scenarios" => scenarios }
    end

    def errors = problems.select { |p| p.level == :error }

    private

    # @return [Array] the feature (nil when the file cannot be parsed) and the pickles
    def parse(path, source)
      messages = Gherkin.from_source(path, source, include_source: false, include_gherkin_document: true,
                                                   include_pickles: true).to_a
      messages.filter_map(&:parse_error).each do |e|
        note(:error, "#{path}:#{e.source.location.line}", nil, e.message)
      end
      [messages.filter_map(&:gherkin_document).first&.feature, messages.filter_map(&:pickle)]
    end

    # The line of every scenario and example row, by AST node id.
    def node_lines(feature)
      lines = {}
      children = feature.children.flat_map { |c| c.rule ? c.rule.children : [c] }
      children.filter_map(&:scenario).each do |s|
        lines[s.id] = s.location.line
        s.examples.each { |e| e.table_body.each { |row| lines[row.id] = row.location.line } }
      end
      lines
    end

    def scenario(path, source, pickle, lines)
      line = lines.fetch(pickle.ast_node_ids.last, lines[pickle.ast_node_ids.first])
      at = "#{path}:#{line}"
      name = pickle.name
      tags = pickle.tags.map(&:name)
      mode = mode_of(tags, at, name)
      before = problems.size
      steps = pickle.steps.flat_map { |step| ops(step, at, name) }
      check(steps, mode, at, name)
      fine = problems.drop(before).none? { |p| p.level == :error }
      outcome(fine, steps, mode, at, name)
      { "name" => name, "location" => at, "tags" => tags, "mode" => mode, "replayable" => fine,
        "text" => ScenarioText.extract(source, lines[pickle.ast_node_ids.first] || line), "steps" => steps }
    end

    def ops(step, at, name)
      text = step.text
      entry = step_entry(step)
      entry.builder.call(entry.match(text), table_of(step)).map do |op|
        Ops.resolve(op, @config.targets).merge("step" => text)
      end
    rescue Error, KeyError => e
      note(:error, at, name, "\"#{text}\": #{e.message}")
      []
    end

    def step_entry(step)
      text = step.text
      raise Error, "doc strings are not supported" if step.argument&.doc_string

      @config.steps.find { |e| e.match(text) } or
        raise Error, "no VisualBDD_AI step matches it#{SHORTCUT_HINT if text.match?(SHORTCUT)}"
    end

    def table_of(step)
      table = step.argument&.data_table
      table&.rows&.map { |r| r.cells.map(&:value) }
    end

    def note(level, location, scenario, message)
      problems << Problem.new(level: level, location: location, scenario: scenario, message: message)
    end

    def write_log(log, plans)
      FileUtils.mkdir_p(File.dirname(log))
      counts = %i[error warning].to_h { |l| [l, problems.count { |p| p.level == l }] }
      scenarios = plans.sum { |p| p["scenarios"].size }
      modes = plans.flat_map { |p| p["scenarios"].map { |s| s["mode"] } }.tally
      summary = "#{plans.size} feature file(s), #{scenarios} scenario(s) " \
                "(#{Modes::ALL.map { |m| "#{m}: #{modes.fetch(m, 0)}" }.join(", ")}); " \
                "#{counts[:error]} error(s), #{counts[:warning]} warning(s)"
      File.write(log, "# VisualBDD_AI conversion log\n#{problems.join("\n")}\n#{summary}\n")
    end
  end
end
