# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::Screenshot do
  it "reads the size from the PNG header" do
    shot = described_class.new(png_of(37, 21))
    expect([shot.width, shot.height]).to eq([37, 21])
  end

  it "refuses data that is not a PNG" do
    expect { described_class.new("GIF89a....") }.to raise_error(SketchLinux::Perception::Error)
  end

  it "sends an image block with base64 PNG data" do
    block = described_class.new(png_of(4, 3)).to_content
    expect(block[:type]).to eq("image")
    expect(block[:source]).to include(type: "base64", media_type: "image/png")
    expect(Base64.strict_decode64(block[:source][:data])).to start_with(SketchLinux::Perception::Png::SIGNATURE)
  end

  it "keeps the window size when the model sees the image unscaled" do
    shot = described_class.new(png_of(1440, 860))
    expect(shot).not_to be_resized
    expect(shot.from_model(700, 400)).to eq([700, 400])
  end

  it "captures the window through the backend" do
    backend = SketchLinux::Perception::RecordingBackend.new(screenshot: png_of(8, 6))
    shot = SketchLinux::Perception::Screen.new(backend, size: [8, 6]).capture
    expect(shot.width).to eq(8)
    expect(backend.events).to eq([[:capture, 0, 0, 8, 6]])
  end
end

RSpec.describe SketchLinux::Perception::Scaling do
  it "counts one token per 28 x 28 tile" do
    expect(described_class.tokens(1440, 860)).to eq(52 * 31)
  end

  it "leaves a 1440 x 860 window as it is" do
    expect(described_class.resized_size(1440, 860)).to eq([1440, 860])
  end

  it "limits the long edge" do
    w, h = described_class.resized_size(5000, 400)
    expect(w).to be <= described_class::MAX_EDGE
    expect(w.fdiv(h)).to be_within(0.05).of(12.5)
  end

  it "limits the visual tokens of a large screen and keeps the aspect ratio" do
    w, h = described_class.resized_size(2560, 1600)
    expect(described_class.tokens(w, h)).to be <= described_class::MAX_TOKENS
    expect(w.fdiv(h)).to be_within(0.01).of(1.6)
    expect(w).to be > 1500
  end

  it "maps a point on the scaled image back to window pixels" do
    shot = SketchLinux::Perception::Screenshot.allocate
    shot.instance_variable_set(:@width, 2560)
    shot.instance_variable_set(:@height, 1600)
    mw, mh = shot.model_size
    x, y = shot.from_model(mw / 2, mh / 2)
    expect(x).to be_within(2).of(1280)
    expect(y).to be_within(2).of(800)
  end
end
