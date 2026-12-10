# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Settings of a visual test suite; see README.md. Every setting has a default, most of them
  # from VISUALBDD_AI_* variables.
  class Configuration
    attr_accessor :command, :env, :fresh_dirs, :size, :startup_wait, :settle, :output, :judge, :model,
                  :effort, :strict, :cache_dir, :replay
    attr_reader :targets, :behaviours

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
      read_environment
    end

    # @param value [String, Hash] a YAML file or a Hash of name => [x, y]
    def targets=(value)
      @targets = value.is_a?(Hash) ? Targets.new(value) : Targets.load(value)
    end

    # @param path [String, nil] a Markdown list of preferred behaviours
    def behaviours=(path)
      @behaviours = path && Behaviours.load(path)
    end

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
