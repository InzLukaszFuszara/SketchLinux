# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Targets do
  let(:targets) { described_class.new("The Modify tab" => [986, 68]) }

  it "finds a named point, ignoring case and extra spaces" do
    expect(targets.resolve("the  modify tab")).to eq([986, 68])
  end

  it "takes literal pixels" do
    expect(targets.resolve(" 640, 400 ")).to eq([640, 400])
  end

  it "names the known targets when one is missing" do
    expect { targets.resolve("the gizmo") }.to raise_error(VisualBDD_AI::UnknownTarget, /the modify tab/)
  end

  it "refuses a point that is not two whole numbers" do
    expect { described_class.new("x" => [1.5, 2]) }.to raise_error(VisualBDD_AI::Error)
  end

  it "loads a YAML file", :tmpdir do
    path = File.join(@tmp, "targets.yml")
    File.write(path, "the box: [600, 470]\n")
    expect(described_class.load(path).resolve("the box")).to eq([600, 470])
  end
end

RSpec.describe VisualBDD_AI::Behaviours do
  let(:markdown) do
    <<~MD
      # Preferred behaviours

      Intro text that is not an item.

      ## The 3D view

      - **PB-10** The gizmo is drawn over the model,
        never hidden by it.
      - **PB-11** The handle under the pointer turns amber.

      ## Feedback

      - **PB-20** An action gives visible feedback.
    MD
  end

  it "reads the items with their IDs, sections and continuation lines" do
    list = described_class.parse(markdown)
    expect(list.ids).to eq(%w[PB-10 PB-11 PB-20])
    expect(list["PB-10"].text).to eq("The gizmo is drawn over the model, never hidden by it.")
    expect(list["PB-20"].section).to eq("Feedback")
    expect(list.to_prompt.lines.size).to eq(3)
  end

  it "refuses an ID listed twice" do
    expect { described_class.parse("- **PB-1** a\n- **PB-1** b\n") }.to raise_error(VisualBDD_AI::Error)
  end
end

RSpec.describe VisualBDD_AI::ScenarioText do
  let(:feature) do
    <<~FEATURE
      # a comment
      @visual
      Feature: Gizmo
        It is drawn over the model.

        Background:
          Given the application is started

        Scenario: Visible
          Then the screen should show "a gizmo"

        @slow
        Scenario: Drag
          When I drag from "a" to "b" with the left button
          Then the screen should show "moved"
    FEATURE
  end

  it "keeps the feature, the background and only the chosen scenario" do
    text = described_class.extract(feature, 13)
    expect(text).to include("Feature: Gizmo", "It is drawn over the model.", "Background:", "Scenario: Drag",
                            'When I drag from "a" to "b"')
    expect(text).not_to include("Scenario: Visible", "@slow", "a comment")
  end
end
