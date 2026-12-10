# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Sequence, :tmpdir do
  let(:dir) { File.join(@tmp, "gizmo") }
  let(:app) { Helpers::FakeApp.new(png_of(8, 6)) }
  let(:sequence) { described_class.new(dir: dir, title: "Dragging a ring", scenario: "Scenario: Dragging a ring") }
  let(:recorder) do
    VisualBDD_AI::Recorder.new(app, sequence, targets: VisualBDD_AI::Targets.new("the ring" => [40, 50]), settle: 0.5)
  end

  it "takes a screenshot after every mouse and keyboard operation" do
    recorder.start
    recorder.drag("the ring", { dx: 30, dy: 0 }, button: :middle)
    recorder.click("10, 20", count: 3)
    recorder.type("25")
    recorder.press("Return")
    recorder.long_press("the ring", button: :right)
    recorder.scroll("the ring", notches: 2, direction: :up)
    expect(sequence.frames.map(&:action)).to eq([
                                                  "the application after it started",
                                                  "middle-button drag from \"the ring\" (40, 50) to (70, 50)",
                                                  "left-button triple-click on (10, 20)",
                                                  "typed \"25\"",
                                                  "pressed Return",
                                                  "right-button long press (1.5 s) on \"the ring\" (40, 50)",
                                                  "wheel turned up 2 notch(es) over \"the ring\" (40, 50)"
                                                ])
    expect(app.backend.events.count { |e| e[0] == :capture }).to eq(7)
    expect(app.settled).to eq([0.5] * 6)
    expect(Dir.children(dir).grep(/\.png\z/).min(2))
      .to eq(%w[00-the-application-after-it-started.png 01-middle-button-drag-from-the-ring-40-50-to-70-50.png])
  end

  it "keeps expected results with the image they start from" do
    recorder.start
    recorder.click("the ring")
    sequence.expect("the ring is amber")
    expect(sequence.expectations.first.after).to eq(1)
  end

  it "needs a screenshot before an expected result" do
    expect { sequence.expect("anything") }.to raise_error(VisualBDD_AI::Error)
  end

  it "writes a manifest and a review request that it can load again" do
    recorder.start
    recorder.click("the ring")
    sequence.expect("the ring is amber")
    sequence.behaviours = "- PB-11: the handle under the pointer turns amber"
    sequence.save
    loaded = described_class.load(dir)
    expect(loaded.frames).to eq(sequence.frames)
    expect(loaded.expectations).to eq(sequence.expectations)
    prompt = File.read(File.join(dir, "prompt.md"))
    expect(prompt).to include(VisualBDD_AI::Prompt::INITIAL.lines.first.strip, "Image #1: left-button click",
                              "01-left-button-click-on-the-ring-40-50.png", "from image #1: the ring is amber",
                              "PB-11", "review.txt")
  end

  it "starts empty, removing what an earlier run left" do
    recorder.start
    sequence.save
    sequence.write_review("[INFO] old")
    fresh = described_class.new(dir: dir, title: "again")
    expect(fresh).not_to be_reviewed
    expect(Dir.children(dir)).to be_empty
  end
end

RSpec.describe VisualBDD_AI::Prompt do
  it "defines the answer as [INFO], [WARNING] and [ERROR] lines, one message per line" do
    expect(described_class::INITIAL).to include("[INFO]", "[WARNING]", "[ERROR]", "one message per line",
                                                "No other text")
  end
end
