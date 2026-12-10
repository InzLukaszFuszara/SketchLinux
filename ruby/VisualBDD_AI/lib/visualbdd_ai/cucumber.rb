# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
#
# Cucumber steps and hooks of VisualBDD_AI. Load the suite's settings first, then this file;
# in a support file:
#
#   load "visual/visualbdd_ai.rb"   # calls VisualBDD_AI.configure
#   require "visualbdd_ai/cucumber"
#
# The steps are the ones the converter knows (VisualBDD_AI::Steps and the configured start
# steps), so a scenario runs the same way under Cucumber and from its JSON plan.
require_relative "../visualbdd_ai"

module VisualBDD_AI
  module Cucumber
    # The captures of a step, as a step's builder reads them (m[1], m.captures).
    Captures = Struct.new(:captures) do
      def [](index) = index.zero? ? nil : captures[index - 1]
    end

    class << self
      attr_accessor :waiting, :current_step
    end
    self.waiting = 0

    # Helpers the steps share; mixed into the Cucumber world.
    module World
      # Starts the application (again) and begins the scenario's sequence with a snapshot.
      # @param env [Hash] variables added to the configured environment for this start
      def start_application(env: {})
        config = VisualBDD_AI.config
        raise Error, "configure the command first: VisualBDD_AI.configure { |c| c.command = … }" unless config.command

        @visual_app&.stop
        @visual_app = Application.new(command: config.command, env: config.env.merge(env),
                                      fresh_dirs: config.fresh_dirs, size: config.size,
                                      startup_wait: config.startup_wait).start
        @visual_sequence = Sequence.new(dir: File.join(config.output, @visual_slug), title: @visual_title,
                                        scenario: @visual_scenario, mode: @visual_mode, location: @visual_location,
                                        behaviours: config.behaviours&.to_prompt)
        @visual = Recorder.new(@visual_app, @visual_sequence, targets: config.targets, settle: config.settle,
                                                              text_probe: config.text_probe)
        @visual.start(env: env, step: Cucumber.current_step)
      end

      def visual = @visual || raise(Error, "start the application first (Given the application is started)")

      # Runs the operations of one step.
      def visual_step(ops)
        ops.each do |op|
          if op["op"] == "start"
            start_application(env: op["env"])
          else
            visual.perform(op, step: Cucumber.current_step)
          end
        end
      end
    end
  end
end

World(VisualBDD_AI::Cucumber::World)

InstallPlugin do |config, _registry|
  config.on_event(:test_step_started) do |event|
    step = event.test_step
    VisualBDD_AI::Cucumber.current_step = step.respond_to?(:text) ? step.text : nil
  end
end

VisualBDD_AI.config.steps.each do |entry|
  Given(entry.pattern) do |*args|
    table = args.last.respond_to?(:raw) ? args.pop.raw : nil
    visual_step(entry.builder.call(VisualBDD_AI::Cucumber::Captures.new(args), table))
  end
end

Before do |scenario|
  file, line = scenario.location.to_s.split(":")
  config = VisualBDD_AI.config
  @visual_scenario = VisualBDD_AI::ScenarioText.extract(File.read(file, encoding: "UTF-8"), line.to_i)
  @visual_title = scenario.name
  @visual_location = "#{file}:#{line}"
  @visual_slug = VisualBDD_AI::Sequence.slug("#{File.basename(file, ".feature")}-#{scenario.name}")[0, 80]
  @visual_mode = VisualBDD_AI::Modes.from_tags(scenario.source_tag_names) || config.default_mode
end

After do |scenario|
  @visual_app&.stop
  sequence = @visual_sequence
  next unless sequence && !sequence.frames.empty?

  if scenario.failed?
    sequence.save # kept for diagnosis; a broken run is not sent for review
    next
  end
  report = VisualBDD_AI.config.build_judge.review(sequence)
  if report.nil?
    VisualBDD_AI::Cucumber.waiting += 1
    log("Waiting for a review in the Claude Code chat: #{File.join(sequence.dir, VisualBDD_AI::Sequence::PROMPT)}")
  else
    log(report.to_s)
    unless report.passed?(strict: VisualBDD_AI.config.strict)
      raise VisualBDD_AI::Error, "the visual review found problems:\n#{report}"
    end
  end
end

at_exit do
  waiting = VisualBDD_AI::Cucumber.waiting
  if waiting.positive?
    warn "\nVisualBDD_AI: #{waiting} sequence(s) in #{VisualBDD_AI.config.output} wait for a review. In Claude " \
         "Code, ask Claude to review them (skill visual-review), then run: visualbdd_ai verdict"
  end
end
