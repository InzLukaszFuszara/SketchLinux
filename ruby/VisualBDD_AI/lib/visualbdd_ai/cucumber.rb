# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
#
# Cucumber steps and hooks of VisualBDD_AI. In a support file:
#
#   require "visualbdd_ai/cucumber"
#   VisualBDD_AI.configure do |c|
#     c.command = ["my-app", "--some-option"]
#     c.targets = "visual/targets.yml"
#     c.behaviours = "visual/preferred-behaviours.md"
#   end
require_relative "../visualbdd_ai"

module VisualBDD_AI
  module Cucumber
    # Helpers the steps share; mixed into the Cucumber world.
    module World
      # Starts the application (again) and begins the scenario's sequence with a screenshot.
      # @param env [Hash] variables added to the configured environment for this start
      def start_application(env: {})
        config = VisualBDD_AI.config
        raise Error, "configure the command first: VisualBDD_AI.configure { |c| c.command = … }" unless config.command

        @visual_app&.stop
        @visual_app = Application.new(command: config.command, env: config.env.merge(env),
                                      fresh_dirs: config.fresh_dirs, size: config.size,
                                      startup_wait: config.startup_wait).start
        @visual_sequence = Sequence.new(dir: File.join(config.output, @visual_slug), title: @visual_title,
                                        scenario: @visual_scenario)
        @visual = Recorder.new(@visual_app, @visual_sequence, targets: config.targets, settle: config.settle)
        @visual.start
      end

      def visual = @visual || raise(Error, "start the application first (Given the application is started)")
    end

    class << self
      attr_accessor :waiting

      def slug(text) = Sequence.slug(text)[0, 80]
    end
    self.waiting = 0
  end
end

World(VisualBDD_AI::Cucumber::World)

ParameterType(name: "button", regexp: /left|right|middle/, type: Symbol, transformer: ->(b) { b.downcase.to_sym })
ParameterType(name: "direction", regexp: /to the right|to the left|up|down/, type: Array,
              transformer: lambda { |d|
                { "to the right" => [1, 0], "to the left" => [-1, 0], "up" => [0, -1], "down" => [0, 1] }.fetch(d)
              })
ParameterType(name: "wheel", regexp: /up|down/, type: Symbol, transformer: ->(d) { d.downcase.to_sym })

Before do |scenario|
  file, line = scenario.location.to_s.split(":")
  @visual_scenario = VisualBDD_AI::ScenarioText.extract(File.read(file, encoding: "UTF-8"), line.to_i)
  @visual_title = scenario.name
  @visual_slug = VisualBDD_AI::Cucumber.slug("#{File.basename(file, ".feature")}-#{scenario.name}")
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

Given("the application is started") do
  start_application
end

Given("the application is started with:") do |table|
  start_application(env: table.rows_hash)
end

When("I click {string}") do |target|
  visual.click(target)
end

When("I double-click {string}") do |target|
  visual.click(target, count: 2)
end

When("I right-click {string}") do |target|
  visual.click(target, button: :right)
end

When("I middle-click {string}") do |target|
  visual.click(target, button: :middle)
end

When("I long-press {string} with the {button} button") do |target, button|
  visual.long_press(target, button: button)
end

When("I long-press {string} with the {button} button for {float} seconds") do |target, button, seconds|
  visual.long_press(target, button: button, seconds: seconds)
end

When("I drag from {string} to {string} with the {button} button") do |from, to, button|
  visual.drag(from, to, button: button)
end

When("I drag {string} {int} pixels {direction} with the {button} button") do |target, pixels, direction, button|
  dx, dy = direction
  visual.drag(target, { dx: dx * pixels, dy: dy * pixels }, button: button)
end

When("I turn the wheel {wheel} {int} time(s) over {string}") do |direction, notches, target|
  visual.scroll(target, notches: notches, direction: direction)
end

# Replaces the text of a field: a triple click selects it (no Ctrl+A), then the value is typed
# and confirmed with Enter. Every operation adds a screenshot.
When("I type {string} into {string}") do |value, field|
  visual.click(field, count: 3)
  visual.type(value)
  visual.press("Return")
end

# Types into the field that has the focus, e.g. one the window opened to ask for a value.
When("I type {string} and press Enter") do |value|
  visual.type(value)
  visual.press("Return")
end

Then("the screen should show {string}") do |expectation|
  visual.sequence.expect(expectation)
end

Then("the sequence should follow the preferred behaviours") do
  behaviours = VisualBDD_AI.config.behaviours or raise VisualBDD_AI::Error, "no preferred behaviours configured"
  visual.sequence.behaviours = behaviours.to_prompt
end
