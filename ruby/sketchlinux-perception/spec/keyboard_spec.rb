# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::Keyboard do
  let(:backend) { SketchLinux::Perception::RecordingBackend.new }
  let(:keyboard) { described_class.new(backend) }

  it "types a value and confirms it with Return" do
    keyboard.enter("12,5 cm")
    expect(backend.events).to eq([[:type, "12,5 cm"], [:key, "Return"]])
  end

  it "allows BackSpace to correct a value" do
    keyboard.press("BackSpace")
    expect(backend.events).to eq([[:key, "BackSpace"]])
  end

  %w[ctrl+a ctrl+z Escape Tab Delete F1 alt+F4 Home].each do |key|
    it "refuses the shortcut #{key}" do
      expect { keyboard.press(key) }.to raise_error(SketchLinux::Perception::ForbiddenKey)
      expect(backend.events).to be_empty
    end
  end

  it "refuses control characters in typed text" do
    expect { keyboard.type("1\t2") }.to raise_error(SketchLinux::Perception::ForbiddenKey)
    expect { keyboard.type("\e") }.to raise_error(SketchLinux::Perception::ForbiddenKey)
  end

  it "types Polish letters and the degree sign" do
    keyboard.type("45° łuk")
    expect(backend.events).to eq([[:type, "45° łuk"]])
  end
end
