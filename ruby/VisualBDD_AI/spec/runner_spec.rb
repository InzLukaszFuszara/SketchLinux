# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Runner, :tmpdir do
  let(:app) { Helpers::StartableApp.new(png_of(8, 6)) }
  let(:config) do
    VisualBDD_AI::Configuration.new.tap do |c|
      c.output = @tmp
      c.settle = 0
      c.text_probe = ->(_a) { "window" }
    end
  end
  let(:scenario) do
    { "name" => "Typing", "location" => "f/x.feature:3", "mode" => "visual+text", "replayable" => true,
      "text" => "Scenario: Typing",
      "steps" => [{ "op" => "start", "env" => { "A" => "1" } },
                  { "op" => "click", "target" => "the field", "button" => "left", "count" => 3, "at" => [7, 8] },
                  { "op" => "type", "text" => "25", "step" => 'I type "25" into "the field"' },
                  { "op" => "expect", "text" => "25 mm" }] }
  end

  it "replays the operations at their pixels and hands the sequence to the judge" do
    sequence, report = described_class.new(config: config, application: app).run(scenario)
    expect(report).to be_nil
    expect(app.backend.events).to include([:move, 7, 8], [:click, 1, 3, 80], [:type, "25"])
    expect(sequence.frames.size).to eq(3)
    expect(sequence.mode).to eq("visual+text")
    expect(sequence.dir).to eq(File.join(@tmp, "x-typing"))
    expect(File).to exist(File.join(sequence.dir, "prompt.md"))
    expect(app.stopped).to be(true)
  end

  it "replays a recorded sequence.json" do
    sequence, = described_class.new(config: config, application: app).run(scenario)
    again = described_class.scenarios(File.join(sequence.dir, "sequence.json"))
    expect(again.first["steps"].map { |s| s["op"] }).to eq(%w[start click type expect])
  end

  it "refuses a scenario that is not replayable or does not start the application" do
    runner = described_class.new(config: config, application: app)
    expect { runner.run(scenario.merge("replayable" => false)) }.to raise_error(VisualBDD_AI::Error, /conversion log/)
    expect { runner.run(scenario.merge("steps" => scenario["steps"].drop(1))) }
      .to raise_error(VisualBDD_AI::Error, /does not start/)
  end

  it "refuses a file that is neither a plan nor a sequence" do
    path = File.join(@tmp, "other.json")
    File.write(path, "{}")
    expect { described_class.scenarios(path) }.to raise_error(VisualBDD_AI::Error)
  end
end
