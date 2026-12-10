# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Converter, :tmpdir do
  let(:config) do
    VisualBDD_AI::Configuration.new.tap do |c|
      c.targets = { "the Modify tab" => [986, 68], "the field" => [100, 120] }
      c.text_probe = ->(_app) { "" }
      c.start_step(/\Athe editor shows "([^"]*)"\z/) { |name| { "APP_OPEN" => name } }
    end
  end
  let(:converter) { described_class.new(config: config) }

  def feature(name, text)
    path = File.join(@tmp, "features", "#{name}.feature")
    FileUtils.mkdir_p(File.dirname(path))
    File.write(path, text)
    path
  end

  def convert(*paths)
    converter.convert(paths, out: File.join(@tmp, "plans"), log: File.join(@tmp, "plans", "log.txt"))
  end

  def log = File.read(File.join(@tmp, "plans", "log.txt"))

  it "writes a plan with the mode and the replayable operations of every scenario" do
    path = feature("tabs", <<~FEATURE)
      Feature: Tabs
        Background:
          Given the editor shows "box"

        @visual @text
        Scenario: Clicking a tab
          When I click "the Modify tab"
          Then the screen should show "the Modify tab selected"

        @text
        Scenario: Typing a value
          When I type "25" into "the field"
          Then the screen should show "25 mm"
    FEATURE
    plan = convert(path).first
    expect(plan).to include("format" => "visualbdd_ai-plan", "version" => 1, "feature" => "Tabs")
    first, second = plan["scenarios"]
    expect(first).to include("name" => "Clicking a tab", "mode" => "visual+text", "replayable" => true,
                             "location" => "#{path}:6", "tags" => %w[@visual @text])
    expect(first["steps"]).to eq([
                                   { "op" => "start", "env" => { "APP_OPEN" => "box" },
                                     "step" => 'the editor shows "box"' },
                                   { "op" => "click", "target" => "the Modify tab", "button" => "left", "count" => 1,
                                     "at" => [986, 68], "step" => 'I click "the Modify tab"' },
                                   { "op" => "expect", "text" => "the Modify tab selected",
                                     "step" => 'the screen should show "the Modify tab selected"' }
                                 ])
    expect(first["text"]).to include("Background:", "Scenario: Clicking a tab")
    expect(second["mode"]).to eq("text")
    expect(second["steps"].map { |s| s["op"] }).to eq(%w[start click type press expect])
    expect(JSON.parse(File.read(File.join(@tmp, "plans", "tabs.json")))).to eq(plan)
    expect(log).to include("converted: mode visual+text, 1 mouse and keyboard operation(s)",
                           "1 feature file(s), 2 scenario(s) (text: 1, visual: 0, visual+text: 1); " \
                           "0 error(s), 0 warning(s)")
  end

  it "expands scenario outlines and gives each example its line" do
    path = feature("outline", <<~FEATURE)
      Feature: Outline
        @visual
        Scenario Outline: Clicking <what>
          Given the application is started
          When I click "<what>"
          Then the screen should show "a change"
          Examples:
            | what           |
            | the Modify tab |
            | 5, 6           |
    FEATURE
    scenarios = convert(path).first["scenarios"]
    expect(scenarios.map { |s| s["location"] }).to eq(["#{path}:9", "#{path}:10"])
    expect(scenarios.map { |s| s["steps"][1]["at"] }).to eq([[986, 68], [5, 6]])
  end

  it "logs every problem, marks the scenario as not replayable and still writes the plan" do
    path = feature("bad", <<~FEATURE)
      Feature: Bad
        Scenario: Problems
          When I click "the moon"
          And I press Ctrl+A
          And I type "\e" and press Enter

        @text
        Scenario: Started twice
          Given the application is started
          Given the application is started
    FEATURE
    no_probe = VisualBDD_AI::Configuration.new
    plan = described_class.new(config: no_probe).convert([path], out: File.join(@tmp, "plans"),
                                                                 log: File.join(@tmp, "plans", "log.txt")).first
    expect(plan["scenarios"].map { |s| s["replayable"] }).to eq([false, false])
    expect(log).to include(
      "WARNING #{path}:2 [Problems] no @visual or @text tag: reviewed as visual (the default)",
      "ERROR   #{path}:2 [Problems] \"I click \"the moon\"\": no target named \"the moon\"",
      "\"I press Ctrl+A\": no VisualBDD_AI step matches it (no keyboard shortcuts",
      "only printable text can be typed",
      "[Problems] the scenario does not start the application first",
      "[Problems] nothing to review",
      "[Started twice] the application is started more than once",
      "[Started twice] the text mode needs a text probe, and none is configured",
      "5 error(s)"
    )
  end

  it "logs a file that Gherkin cannot parse" do
    path = feature("broken", "nonsense\nFeature: Broken\n")
    convert(path)
    expect(log).to include("ERROR   #{path}:1 (1:1): expected:")
  end

  it "logs a file without scenarios" do
    convert(feature("empty", "Feature: Empty\n"))
    expect(log).to include("the file has no scenarios")
  end
end
