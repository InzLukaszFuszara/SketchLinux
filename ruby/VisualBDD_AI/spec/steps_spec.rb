# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Steps do
  def ops(text, table = nil)
    entry = described_class.builtin.find { |e| e.match(text) } or return nil
    entry.builder.call(entry.match(text), table)
  end

  it "turns clicks with every button into operations" do
    expect(ops('I click "the Modify tab"')).to eq([{ "op" => "click", "target" => "the Modify tab",
                                                     "button" => "left", "count" => 1 }])
    expect(ops('I double-click "a"').first["count"]).to eq(2)
    expect(ops('I right-click "a"').first["button"]).to eq("right")
    expect(ops('I middle-click "a"').first["button"]).to eq("middle")
  end

  it "turns long presses, drags and the wheel into operations" do
    expect(ops('I long-press "a" with the right button').first).to include("button" => "right", "seconds" => 1.5)
    expect(ops('I long-press "a" with the left button for 2.5 seconds').first["seconds"]).to eq(2.5)
    expect(ops('I drag from "a" to "b" with the middle button'))
      .to eq([{ "op" => "drag", "from" => "a", "to" => "b", "button" => "middle" }])
    expect(ops('I drag "a" 150 pixels up with the left button').first["offset"]).to eq([0, -150])
    expect(ops('I drag "a" 20 pixels to the left with the right button').first["offset"]).to eq([-20, 0])
    expect(ops('I turn the wheel down 1 time over "a"'))
      .to eq([{ "op" => "scroll", "target" => "a", "direction" => "down", "notches" => 1 }])
  end

  it "types a value into a field with a triple click, the text and Enter" do
    expect(ops('I type "25" into "the X field"').map { |o| o["op"] }).to eq(%w[click type press])
    expect(ops('I type "10" and press Enter')).to eq([{ "op" => "type", "text" => "10" },
                                                      { "op" => "press", "key" => "Return" }])
  end

  it "starts the application, with a table of variables" do
    expect(ops("the application is started with:", [%w[A 1], %w[B 2]]))
      .to eq([{ "op" => "start", "env" => { "A" => "1", "B" => "2" } }])
  end

  it "knows no keyboard shortcuts" do
    expect(ops("I press Ctrl+A")).to be_nil
    expect(ops("I press Escape")).to be_nil
  end
end

RSpec.describe VisualBDD_AI::Ops do
  let(:targets) { VisualBDD_AI::Targets.new("a" => [10, 20], "b" => [30, 40]) }

  it "adds the pixels of the targets" do
    expect(described_class.resolve({ "op" => "click", "target" => "a" }, targets)["at"]).to eq([10, 20])
    drag = described_class.resolve({ "op" => "drag", "from" => "a", "offset" => [5, -5] }, targets)
    expect(drag.values_at("from_at", "to_at")).to eq([[10, 20], [15, 15]])
    expect(described_class.resolve({ "op" => "drag", "from" => "a", "to" => "b" }, targets)["to_at"]).to eq([30, 40])
  end

  it "refuses unknown targets, keys, text and operations" do
    expect { described_class.resolve({ "op" => "click", "target" => "c" }, targets) }
      .to raise_error(VisualBDD_AI::UnknownTarget)
    expect { described_class.resolve({ "op" => "press", "key" => "ctrl+z" }, targets) }
      .to raise_error(VisualBDD_AI::ForbiddenKey)
    expect { described_class.resolve({ "op" => "type", "text" => "\e" }, targets) }
      .to raise_error(VisualBDD_AI::ForbiddenKey)
    expect { described_class.resolve({ "op" => "teleport" }, targets) }.to raise_error(VisualBDD_AI::Error)
  end
end
