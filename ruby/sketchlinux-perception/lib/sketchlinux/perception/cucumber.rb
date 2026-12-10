# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
#
# Step definitions and hooks for perceptual scenarios. Require it from a Cucumber support file:
#
#   require "sketchlinux/perception/cucumber"
#   SketchLinux::Perception::Cucumber.configure(binary: "target/debug/sketchlinux",
#                                               behaviours: "perception/preferred-behaviours.md")
require_relative "../perception"

module SketchLinux
  module Perception
    module Cucumber
      Config = Data.define(:binary, :behaviours, :judge, :artifacts, :locale, :size, :settle)

      class << self
        attr_reader :config

        def configure(binary:, behaviours:, judge: nil, artifacts: "artifacts/perception",
                      locale: ENV.fetch("SKETCHLINUX_LOCALE", "en"), size: Session::DEFAULT_SIZE, settle: 1.0)
          judge ||= Judge.new(cache: cache_from_env)
          @config = Config.new(binary: binary, behaviours: Behaviours.load(behaviours), judge: judge,
                               artifacts: artifacts, locale: locale, size: size, settle: settle)
        end

        # SKETCHLINUX_PERCEPTION_CACHE=dir keeps the answers; SKETCHLINUX_PERCEPTION_REPLAY=1
        # never calls the API and fails on an answer that was not recorded.
        def cache_from_env
          dir = ENV.fetch("SKETCHLINUX_PERCEPTION_CACHE", nil)
          return nil unless dir

          ResponseCache.new(dir: dir, mode: ENV["SKETCHLINUX_PERCEPTION_REPLAY"] == "1" ? :replay : :record)
        end
      end

      # Helpers the steps share; mixed into the Cucumber world.
      module World
        def perception = Cucumber.config

        def open_program(sample:, tab:, size: perception.size)
          @session&.stop
          env = { "SKETCHLINUX_SAMPLE" => sample, "SKETCHLINUX_TAB" => tab }
          @session = Session.new(binary: perception.binary, size: size, locale: perception.locale, env: env).start
          @before = nil
          @shot = 0
        end

        def session = @session || raise(Error, "no program is open: start the scenario with \"the program shows …\"")

        # Takes a screenshot, keeps it in the artifacts and returns it.
        def look(label)
          shot = session.screen.capture
          @shot += 1
          shot.save(File.join(perception.artifacts, @scenario_slug, format("%02d-%s.png", @shot, slug(label))))
          shot
        end

        # The window point a description names: "640, 400" literally, otherwise found by the judge.
        def point(description, screenshot)
          if (m = description.match(/\A\s*(\d+)\s*,\s*(\d+)\s*\z/))
            return [m[1].to_i, m[2].to_i]
          end

          perception.judge.locate(screenshot, description, scenario: @scenario_text)
        end

        # Runs a mouse action that starts from what the screen shows now.
        def act(label)
          @before = look("before #{label}")
          yield @before
          session.settle(perception.settle)
        end

        def judge_screen(expectation: nil, behaviours: nil)
          now = look(expectation || "behaviours")
          verdict = perception.judge.assess(after: now, before: @before, expectation: expectation,
                                            scenario: @scenario_text, behaviours: behaviours)
          log(verdict.to_s) if respond_to?(:log)
          raise Error, "the screen does not pass:\n#{verdict}" unless verdict.pass?
        end

        def slug(text) = text.downcase.gsub(/[^a-z0-9]+/, "-").gsub(/\A-|-\z/, "")[0, 60]
      end
    end
  end
end

World(SketchLinux::Perception::Cucumber::World)

ParameterType(name: "button", regexp: /left|right|middle/, type: Symbol, transformer: ->(b) { b.downcase.to_sym })
ParameterType(name: "direction", regexp: /to the right|to the left|up|down/, type: Symbol,
              transformer: ->(d) { d.delete_prefix("to the ").to_sym })
ParameterType(name: "wheel", regexp: /up|down/, type: Symbol, transformer: ->(d) { d.downcase.to_sym })

Before do |scenario|
  file, line = scenario.location.to_s.split(":")
  @scenario_text = SketchLinux::Perception::ScenarioText.extract(File.read(file, encoding: "UTF-8"), line.to_i)
  @scenario_slug = slug("#{File.basename(file, ".feature")}-#{scenario.name}")
end

After do
  @session&.stop
  @session = nil
end

Given("the program shows the sample {string} on the {string} tab") do |sample, tab|
  open_program(sample: sample, tab: tab)
end

Given("the program shows the sample {string} on the {string} tab in a window of {int}x{int} pixels") do |sample, tab, w, h|
  open_program(sample: sample, tab: tab, size: [w, h])
end

When("I click {string}") do |target|
  act("click #{target}") { |shot| session.mouse.click(*point(target, shot)) }
end

When("I double-click {string}") do |target|
  act("double-click #{target}") { |shot| session.mouse.double_click(*point(target, shot)) }
end

When("I right-click {string}") do |target|
  act("right-click #{target}") { |shot| session.mouse.click(*point(target, shot), button: :right) }
end

When("I middle-click {string}") do |target|
  act("middle-click #{target}") { |shot| session.mouse.click(*point(target, shot), button: :middle) }
end

When("I long-press {string} with the {button} button") do |target, button|
  act("long-press #{target}") { |shot| session.mouse.long_press(*point(target, shot), button: button) }
end

When("I drag from {string} to {string} with the {button} button") do |from, to, button|
  act("drag #{from}") do |shot|
    session.mouse.drag(point(from, shot), point(to, shot), button: button)
  end
end

When("I drag {string} {int} pixels {direction} with the {button} button") do |target, pixels, direction, button|
  act("drag #{target}") do |shot|
    x, y = point(target, shot)
    dx, dy = { right: [pixels, 0], left: [-pixels, 0], up: [0, -pixels], down: [0, pixels] }.fetch(direction)
    session.mouse.drag([x, y], [x + dx, y + dy], button: button)
  end
end

When("I turn the wheel {wheel} {int} time(s) over {string}") do |direction, notches, target|
  act("wheel #{target}") do |shot|
    session.mouse.scroll(*point(target, shot), notches: notches, direction: direction)
  end
end

# The only keyboard step: a value typed into a field the window shows. The field's text is
# selected with a triple click (no Ctrl+A) and the value is confirmed with Return.
When("I type {string} into {string}") do |value, field|
  act("type into #{field}") do |shot|
    session.mouse.triple_click(*point(field, shot))
    session.settle(0.3)
    session.keyboard.enter(value)
  end
end

Then("the screen should show {string}") do |expectation|
  judge_screen(expectation: expectation)
end

Then("the screen should follow the preferred behaviours") do
  judge_screen(behaviours: perception.behaviours)
end
