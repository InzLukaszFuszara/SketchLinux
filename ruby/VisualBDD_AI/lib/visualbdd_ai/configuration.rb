# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Settings of a visual test suite; see README.md. Keep them in one Ruby file (e.g.
  # visual/visualbdd_ai.rb) that both the Cucumber support file and the `visualbdd_ai` command
  # load. Most settings have a default from a VISUALBDD_AI_* variable.
  class Configuration
    attr_accessor :command, :env, :fresh_dirs, :size, :startup_wait, :settle, :output, :judge, :model,
                  :effort, :strict, :cache_dir, :replay, :text_probe, :default_mode
    attr_reader :targets, :behaviours, :start_steps

    def initialize
      @command = nil
      @env = {}
      @fresh_dirs = []
      @size = nil
      @startup_wait = 2.0
      @settle = 1.0
      @output = "artifacts/visual"
      @targets = Targets.new
      @behaviours = nil
      @text_probe = nil
      @default_mode = Modes::VISUAL
      @start_steps = []
      read_environment
    end

    # Loads a configuration file (Ruby that calls VisualBDD_AI.configure).
    def self.load(path)
      VisualBDD_AI.reset_config!
      Kernel.load(File.expand_path(path))
      VisualBDD_AI.config
    end

    # @param value [String, Hash] a YAML file or a Hash of name => [x, y]
    def targets=(value)
      @targets = value.is_a?(Hash) ? Targets.new(value) : Targets.load(value)
    end

    # @param path [String, nil] a Markdown list of preferred behaviours
    def behaviours=(path)
      @behaviours = path && Behaviours.load(path)
    end

    # A project's own step that starts the application in a state: the block takes the
    # pattern's captures and returns the extra environment variables.
    #
    #   c.start_step(/\Athe editor shows the file "([^"]*)"\z/) { |name| { "MY_APP_OPEN" => name } }
    def start_step(pattern, &env)
      @start_steps << Steps.entry(pattern) { |m, _table| [{ "op" => "start", "env" => env.call(*m.captures) }] }
    end

    # Every step the suite knows: the project's start steps, then the built-in ones.
    def steps = start_steps + Steps.builtin

    def build_judge
      case judge
      when :chat then ChatJudge.new
      when :api then ApiJudge.new(cache: cache, model: model, effort: effort)
      else raise Error, "unknown judge #{judge.inspect}: use :chat (the default) or :api"
      end
    end

    def cache = cache_dir && ResponseCache.new(dir: cache_dir, mode: replay ? :replay : :record)

    private

    def read_environment
      @judge = ENV.fetch("VISUALBDD_AI_JUDGE", "chat").to_sym
      @model = ENV.fetch("VISUALBDD_AI_MODEL", ApiJudge::DEFAULT_MODEL)
      @effort = ENV.fetch("VISUALBDD_AI_EFFORT", "medium")
      @strict = ENV["VISUALBDD_AI_STRICT"] == "1"
      @cache_dir = ENV.fetch("VISUALBDD_AI_CACHE", nil)
      @replay = ENV["VISUALBDD_AI_REPLAY"] == "1"
    end
  end

  class << self
    def config = @config ||= Configuration.new

    def configure
      yield config
      config
    end

    def reset_config! = @config = nil
  end
end
