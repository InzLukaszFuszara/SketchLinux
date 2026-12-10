# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::Mouse do
  let(:backend) { SketchLinux::Perception::RecordingBackend.new }
  let(:mouse) { described_class.new(backend, step_pause: 0) }

  it "clicks with the left, right and middle buttons" do
    mouse.click(10, 20)
    mouse.click(10, 20, button: :right)
    mouse.click(10, 20, button: :middle)
    expect(backend.events.select { |e| e[0] == :click }.map { |e| e[1] }).to eq([1, 3, 2])
  end

  it "selects a field's text with a triple click" do
    mouse.triple_click(5, 6)
    expect(backend.events).to eq([[:move, 5, 6], [:click, 1, 3, 80]])
  end

  it "holds the button still for a long press" do
    mouse.long_press(30, 40, button: :right, seconds: 1.2)
    expect(backend.events).to eq([[:move, 30, 40], [:down, 3], [:pause, 1.2], [:up, 3]])
  end

  it "holds the left button longer than the program's long-press time by default" do
    mouse.long_press(0, 0)
    expect(backend.events[2][1]).to be > 1.0
  end

  it "drags in steps with the button held, ending on the target" do
    mouse.drag([0, 0], [100, 50], button: :middle, steps: 4)
    moves = backend.events.select { |e| e[0] == :move }
    expect(moves).to eq([[:move, 0, 0], [:move, 25, 13], [:move, 50, 25], [:move, 75, 38], [:move, 100, 50]])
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
