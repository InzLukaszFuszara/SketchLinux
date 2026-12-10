# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Mouse do
  let(:backend) { VisualBDD_AI::RecordingBackend.new }
  let(:mouse) { described_class.new(backend, step_pause: 0) }

  it "clicks with the left, right and middle buttons" do
    %i[left right middle].each { |b| mouse.click(10, 20, button: b) }
    expect(backend.events.select { |e| e[0] == :click }.map { |e| e[1] }).to eq([1, 3, 2])
  end

  it "selects a field's text with a triple click" do
    mouse.triple_click(5, 6)
    expect(backend.events).to eq([[:move, 5, 6], [:click, 1, 3, 80]])
  end

  it "holds the button still for a long press, longer than a toolkit's long-press time" do
    mouse.long_press(30, 40, button: :right)
    expect(backend.events).to eq([[:move, 30, 40], [:down, 3], [:pause, 1.5], [:up, 3]])
  end

  it "drags in steps with the button held and ends on the target" do
    mouse.drag([0, 0], [100, 50], button: :middle, steps: 4)
    expect(backend.events.select { |e| e[0] == :move }.map { |e| e[1, 2] })
      .to eq([[0, 0], [25, 13], [50, 25], [75, 38], [100, 50]])
    expect(backend.events[1]).to eq([:down, 2])
    expect(backend.events.last).to eq([:up, 2])
  end

  it "turns the wheel with one button press per notch" do
    mouse.scroll(1, 2, notches: 5, direction: :up)
    mouse.scroll(1, 2, notches: 2, direction: :down)
    expect(backend.events.select { |e| e[0] == :click }).to eq([[:click, 4, 5, 120], [:click, 5, 2, 120]])
  end

  it "rejects unknown buttons and wheel directions" do
    expect { mouse.click(0, 0, button: :fourth) }.to raise_error(ArgumentError)
    expect { mouse.scroll(0, 0, direction: :sideways) }.to raise_error(ArgumentError)
  end
end

RSpec.describe VisualBDD_AI::Keyboard do
  let(:backend) { VisualBDD_AI::RecordingBackend.new }
  let(:keyboard) { described_class.new(backend) }

  it "types printable text, Polish letters and the degree sign" do
    keyboard.type("12,5 cm 45° łuk")
    expect(backend.events).to eq([[:type, "12,5 cm 45° łuk"]])
  end

  it "presses Return and BackSpace" do
    keyboard.press("Return")
    keyboard.press("BackSpace")
    expect(backend.events).to eq([[:key, "Return"], [:key, "BackSpace"]])
  end

  %w[ctrl+a ctrl+z Escape Tab Delete F1 alt+F4 Home Up].each do |key|
    it "refuses the key #{key}" do
      expect { keyboard.press(key) }.to raise_error(VisualBDD_AI::ForbiddenKey)
      expect(backend.events).to be_empty
    end
  end

  it "refuses control characters in typed text" do
    expect { keyboard.type("1\t2") }.to raise_error(VisualBDD_AI::ForbiddenKey)
    expect { keyboard.type("\e") }.to raise_error(VisualBDD_AI::ForbiddenKey)
  end
end
