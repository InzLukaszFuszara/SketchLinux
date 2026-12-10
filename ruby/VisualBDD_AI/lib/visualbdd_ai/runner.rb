# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "json"

module VisualBDD_AI
  # Runs a scenario of a JSON plan (or a recorded sequence.json) again, without Cucumber: starts
  # the application, performs the operations, keeps the snapshots and hands the sequence to the
  # judge.
  class Runner
    def initialize(config: VisualBDD_AI.config, judge: nil, application: nil)
      @config = config
      @judge = judge || config.build_judge
      @application = application
    end

    # The scenarios of a plan file or of a sequence.json.
    def self.scenarios(path)
      data = JSON.parse(File.read(path, encoding: "UTF-8"))
      case data["format"]
      when Converter::FORMAT then data.fetch("scenarios")
      when Sequence::FORMAT
        [{ "name" => data["title"], "location" => data["location"], "mode" => data["mode"],
           "text" => data["scenario"], "replayable" => true, "steps" => data.fetch("steps") }]
      else raise Error, "#{path} is neither a VisualBDD_AI plan nor a sequence.json"
      end
    end

    # @return [Sequence, Report, nil] the sequence and the report (nil while the chat reviews)
    def run(scenario)
      raise Error, "#{scenario["name"]} is not replayable: see the conversion log" unless scenario["replayable"]

      steps = scenario.fetch("steps")
      start = steps.first
      raise Error, "#{scenario["name"]} does not start the application" unless start && start["op"] == "start"

      app = start_app(start.fetch("env", {}))
      sequence = new_sequence(scenario)
      recorder = Recorder.new(app, sequence, targets: @config.targets, settle: @config.settle,
                                             text_probe: @config.text_probe)
      recorder.start(env: start.fetch("env", {}), step: start["step"])
      steps.drop(1).each { |op| recorder.perform(op.except("step"), step: op["step"]) }
      [sequence, @judge.review(sequence)]
    ensure
      app&.stop
    end

    private

    def start_app(env)
      app = @application || Application.new(command: @config.command, env: @config.env.merge(env),
                                            fresh_dirs: @config.fresh_dirs, size: @config.size,
                                            startup_wait: @config.startup_wait)
      app.start
    end

    def new_sequence(scenario)
      name = scenario.fetch("name")
      slug = Sequence.slug("#{File.basename(scenario["location"].to_s.split(":").first.to_s, ".feature")}-#{name}")
      Sequence.new(dir: File.join(@config.output, slug[0, 80]), title: name, scenario: scenario["text"],
                   mode: scenario.fetch("mode", Modes::VISUAL), location: scenario["location"],
                   behaviours: @config.behaviours&.to_prompt)
    end
  end
end
