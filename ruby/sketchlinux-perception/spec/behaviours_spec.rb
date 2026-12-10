# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::Behaviours do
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
  end

  it "refuses an ID listed twice" do
    expect { described_class.parse("- **PB-1** a\n- **PB-1** b\n") }.to raise_error(SketchLinux::Perception::Error)
  end

  it "gives the judge one line per behaviour" do
    expect(described_class.parse(markdown).to_prompt.lines.size).to eq(3)
  end

  it "reads the project's list" do
    path = File.expand_path("../../../perception/preferred-behaviours.md", __dir__)
    list = described_class.load(path)
    expect(list.count).to be >= 10
    expect(list.ids).to all(match(/\APB-\d{2}\z/))
  end
end
