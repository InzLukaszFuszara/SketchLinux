# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require_relative "../visualbdd_ai"
require_relative "cli/plans"
require_relative "cli/reviews"

module VisualBDD_AI
  # The `visualbdd_ai` command.
  class CLI
    include Plans
    include Reviews

    USAGE = <<~TEXT.freeze
      Usage: visualbdd_ai COMMAND [arguments] [--config FILE]

        convert FEATURE... --out DIR [--log FILE]
                                   convert feature files to JSON plans; problems go to the log
                                   (default DIR/conversion.log); exit 1 when one has errors
        replay PLAN.json [--scenario TEXT]
                                   run the scenarios of a plan (or a sequence.json) again
        pending [FOLDER]           list the sequences that wait for a review
        verdict [FOLDER] [--strict] read the reviews: exit 0 passed, 1 failed, 2 reviews missing
        judge [FOLDER] [--all]     review the waiting sequences (or all) through the Claude API
        install-claude [PROJECT]   add the visual-review skill to PROJECT/.claude/skills

      --config FILE loads the suite's settings (default: $VISUALBDD_AI_CONFIG, or visualbdd_ai.rb
      if it exists). FOLDER defaults to the configured output, artifacts/visual.
      --strict also fails on [WARNING] lines.
    TEXT

    OPTIONS = %w[--config --out --log --scenario].freeze

    # Each command runs with the arguments, the options and the flags.
    COMMANDS = {
      "convert" => proc { |args, o| convert(args, out: o["--out"], log: o["--log"]) },
      "replay" => proc { |args, o| replay(args.first, only: o["--scenario"]) },
      "pending" => proc { |args| pending(folder(args)) },
      "verdict" => proc { |args, _o, flags| verdict(folder(args), strict: strict?(flags)) },
      "judge" => proc { |args, _o, flags| judge(folder(args), all: flags.include?("--all")) },
      "install-claude" => proc { |args| install_claude(args.first || ".") }
    }.freeze

    TEMPLATE = File.expand_path("../../templates/claude/skills/visual-review/SKILL.md", __dir__)

    def initialize(out: $stdout, err: $stderr, config: nil)
      @out = out
      @err = err
      @config = config
    end

    # @return [Integer] the exit status
    def run(argv)
      options, flags, args = parse(argv)
      @config ||= load_config(options["--config"])
      command = args.shift
      handler = COMMANDS[command]
      handler ? instance_exec(args, options, flags, &handler) : usage(command)
    rescue Error => e
      @err.puts("visualbdd_ai: #{e.message}")
      1
    end

    def install_claude(project)
      target = File.join(project, ".claude", "skills", "visual-review", "SKILL.md")
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(TEMPLATE, target)
      @out.puts(target)
      0
    end

    private

    def parse(argv)
      options = {}
      rest = []
      args = argv.dup
      while (arg = args.shift)
        next rest << arg unless OPTIONS.include?(arg)

        options[arg] = args.shift or raise Error, "#{arg} needs a value"
      end
      flags = rest.select { |a| a.start_with?("--") }
      [options, flags, rest - flags]
    end

    def load_config(path)
      path ||= ENV.fetch("VISUALBDD_AI_CONFIG", nil)
      path ||= "visualbdd_ai.rb" if File.exist?("visualbdd_ai.rb")
      path ? Configuration.load(path) : VisualBDD_AI.config
    end

    def folder(args) = args.first || @config.output
    def strict?(flags) = flags.include?("--strict") || @config.strict

    def usage(command)
      @err.puts(USAGE)
      command.nil? || %w[-h --help help].include?(command) ? 0 : 64
    end
  end
end
