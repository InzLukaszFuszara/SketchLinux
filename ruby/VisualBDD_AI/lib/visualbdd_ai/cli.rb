# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require_relative "../visualbdd_ai"

module VisualBDD_AI
  # The `visualbdd_ai` command.
  class CLI
    USAGE = <<~TEXT.freeze
      Usage: visualbdd_ai COMMAND [FOLDER] [options]

        pending [FOLDER]           list the sequences that wait for a review
        verdict [FOLDER] [--strict] read the reviews: exit 0 passed, 1 failed, 2 reviews missing
        judge [FOLDER] [--all]     review the waiting sequences (or all) through the Claude API
        install-claude [PROJECT]   add the visual-review skill to PROJECT/.claude/skills

      FOLDER defaults to artifacts/visual. --strict also fails on [WARNING] lines.
    TEXT

    TEMPLATE = File.expand_path("../../templates/claude/skills/visual-review/SKILL.md", __dir__)

    def initialize(out: $stdout, err: $stderr, config: VisualBDD_AI.config)
      @out = out
      @err = err
      @config = config
    end

    # @return [Integer] the exit status
    def run(argv)
      flags = argv.select { |a| a.start_with?("--") }
      command, *args = argv - flags
      case command
      when "pending" then pending(folder(args))
      when "verdict" then verdict(folder(args), strict: strict?(flags))
      when "judge" then judge(folder(args), all: flags.include?("--all"))
      when "install-claude" then install_claude(args.first || ".")
      else usage(command)
      end
    end

    def pending(root)
      waiting = Sequence.all(root).reject(&:reviewed?)
      waiting.each { |s| @out.puts(File.join(s.dir, Sequence::PROMPT)) }
      @err.puts("#{waiting.size} sequence(s) wait for a review")
      0
    end

    def verdict(root, strict: false)
      sequences = Sequence.all(root)
      return missing(root) if sequences.empty?

      counts = Hash.new(0)
      sequences.each { |s| counts[show(s, strict)] += 1 }
      @out.puts("\n#{counts[:passed]} passed, #{counts[:failed]} failed, #{counts[:pending]} waiting for a review")
      return 1 if counts[:failed].positive?

      counts[:pending].positive? ? 2 : 0
    end

    def judge(root, all: false)
      judge = ApiJudge.new(cache: @config.cache, model: @config.model, effort: @config.effort)
      Sequence.all(root).each do |sequence|
        next if sequence.reviewed? && !all

        @err.puts("reviewing #{sequence.dir} …")
        judge.review(sequence)
      end
      verdict(root, strict: @config.strict)
    end

    def install_claude(project)
      target = File.join(project, ".claude", "skills", "visual-review", "SKILL.md")
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(TEMPLATE, target)
      @out.puts(target)
      0
    end

    private

    def folder(args) = args.first || @config.output
    def strict?(flags) = flags.include?("--strict") || @config.strict

    def usage(command)
      @err.puts(USAGE)
      command.nil? || %w[-h --help help].include?(command) ? 0 : 64
    end

    def missing(root)
      @err.puts("no sequences in #{root}: run the visual scenarios first")
      2
    end

    def show(sequence, strict)
      return status(sequence, :pending, "waiting for a review: #{File.join(sequence.dir, Sequence::PROMPT)}") \
        unless sequence.reviewed?

      report = sequence.report
      passed = report.passed?(strict: strict)
      status(sequence, passed ? :passed : :failed, report.summary)
      (passed ? report.warnings : report.errors + report.warnings).each { |m| @out.puts("    #{m}") }
      passed ? :passed : :failed
    rescue ReviewError => e
      status(sequence, :failed, e.message)
    end

    def status(sequence, state, detail)
      @out.puts("#{state.to_s.upcase.ljust(8)} #{sequence.title} — #{detail}")
      state
    end
  end
end
