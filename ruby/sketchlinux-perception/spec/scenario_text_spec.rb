# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::ScenarioText do
  let(:feature) do
    <<~FEATURE
      # SPDX header
      @perception
      Feature: Gizmo
        It is drawn over the model.

        Background:
          Given the program shows the sample "box" on the "plane" tab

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
    expect(text).not_to include("Scenario: Visible", "@slow", "SPDX")
  end
end
