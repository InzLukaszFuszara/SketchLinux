# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Screenshot do
  it "reads the size from the PNG header" do
    shot = described_class.new(png_of(37, 21))
    expect([shot.width, shot.height]).to eq([37, 21])
  end

  it "refuses data that is not a PNG" do
    expect { described_class.new("GIF89a....") }.to raise_error(VisualBDD_AI::Error)
  end

  it "gives an image block with base64 PNG data" do
    block = described_class.new(png_of(4, 3)).to_content
    expect(block[:source]).to include(type: "base64", media_type: "image/png")
    expect(Base64.strict_decode64(block[:source][:data])).to start_with(VisualBDD_AI::Png::SIGNATURE)
  end

  it "captures the window through the backend" do
    backend = VisualBDD_AI::RecordingBackend.new(screenshot: png_of(8, 6))
    expect(VisualBDD_AI::Screen.new(backend, size: [8, 6]).capture.width).to eq(8)
    expect(backend.events).to eq([[:capture, 0, 0, 8, 6]])
  end
end

RSpec.describe VisualBDD_AI::Scaling do
  it "counts one token per 28 x 28 tile" do
    expect(described_class.tokens(1440, 860)).to eq(52 * 31)
  end

  it "sends a 1440 x 860 window as it is" do
    expect(described_class.resized_size(1440, 860)).to eq([1440, 860])
  end

  it "limits the visual tokens of a large screen and keeps the aspect ratio" do
    w, h = described_class.resized_size(2560, 1600)
    expect(described_class.tokens(w, h)).to be <= described_class::MAX_TOKENS
    expect(w.fdiv(h)).to be_within(0.01).of(1.6)
  end

  it "limits the long edge more when a request has many images" do
    w, = described_class.resized_size(2400, 600, images: 25)
    expect(w).to be <= described_class::MANY_IMAGES_EDGE
  end
end
