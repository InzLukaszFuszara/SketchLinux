# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Sequence, :tmpdir do
  let(:dir) { File.join(@tmp, "gizmo") }
  let(:app) { Helpers::FakeApp.new(png_of(8, 6)) }
  let(:targets) { VisualBDD_AI::Targets.new("the ring" => [40, 50]) }

  def sequence(mode = "visual")
    @sequence ||= described_class.new(dir: dir, title: "Dragging a ring", scenario: "Scenario: Dragging a ring",
                                      mode: mode, behaviours: "- PB-11: the handle turns amber")
  end

  def recorder(mode = "visual", probe: nil)
    VisualBDD_AI::Recorder.new(app, sequence(mode), targets: targets, settle: 0.5, text_probe: probe)
  end

  it "takes a screenshot after every mouse and keyboard operation" do
    r = recorder
    r.start(env: { "A" => "1" })
    r.perform({ "op" => "drag", "from" => "the ring", "offset" => [30, 0], "button" => "middle" })
    r.perform({ "op" => "click", "target" => "10, 20", "button" => "left", "count" => 3 })
    r.perform({ "op" => "type", "text" => "25" })
    r.perform({ "op" => "press", "key" => "Return" })
    r.perform({ "op" => "long_press", "target" => "the ring", "button" => "right", "seconds" => 1.5 })
    r.perform({ "op" => "scroll", "target" => "the ring", "direction" => "up", "notches" => 2 })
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
    expect(sequence.frames.map(&:text_file)).to all(be_nil)
    expect(Dir.children(dir).grep(/\.png\z/).min(2))
      .to eq(%w[00-the-application-after-it-started.png 01-middle-button-drag-from-the-ring-40-50-to-70-50.png])
  end

  it "keeps the operations with their pixels so that the run can be replayed" do
    r = recorder
    r.start(env: { "A" => "1" }, step: "the application is started")
    r.perform({ "op" => "click", "target" => "the ring", "button" => "left", "count" => 1 }, step: 'I click "the ring"')
    r.perform({ "op" => "expect", "text" => "the ring is amber" })
    expect(sequence.steps).to eq([
                                   { "op" => "start", "env" => { "A" => "1" }, "step" => "the application is started" },
                                   { "op" => "click", "target" => "the ring", "button" => "left", "count" => 1,
                                     "at" => [40, 50], "step" => 'I click "the ring"' },
                                   { "op" => "expect", "text" => "the ring is amber" }
                                 ])
  end

  it "keeps only a text snapshot in text mode, and both in visual+text mode" do
    texts = ["window: start", "window: clicked"]
    r = recorder("text", probe: ->(_app) { texts.shift })
    r.start
    r.perform({ "op" => "click", "target" => "the ring", "button" => "left", "count" => 1 })
    expect(sequence.frames.map(&:file)).to all(be_nil)
    expect(sequence.text(sequence.frames.last)).to eq("window: clicked\n")
    expect(app.backend.events.none? { |e| e[0] == :capture }).to be(true)

    @sequence = nil
    both = recorder("visual+text", probe: ->(_app) { "window" })
    both.start
    expect(sequence.frames.first.file).to end_with(".png")
    expect(sequence.frames.first.text_file).to end_with(".txt")
  end

  it "needs a text probe for the text modes" do
    expect { recorder("text") }.to raise_error(VisualBDD_AI::Error, /text probe/)
  end

  it "keeps expected results with the snapshot they start from, and the behaviours flag" do
    r = recorder
    r.start
    r.perform({ "op" => "click", "target" => "the ring", "button" => "left", "count" => 1 })
    r.perform({ "op" => "expect", "text" => "the ring is amber" })
    r.perform({ "op" => "behaviours" })
    expect(sequence.expectations.first.after).to eq(1)
    expect(sequence.check_behaviours).to be(true)
  end

  it "needs a snapshot before an expected result" do
    expect { sequence.expect("anything") }.to raise_error(VisualBDD_AI::Error)
  end

  it "writes a manifest and a review request that it can load again" do
    r = recorder("visual+text", probe: ->(_app) { "Position X = 0 mm" })
    r.start
    r.perform({ "op" => "click", "target" => "the ring", "button" => "left", "count" => 1 })
    r.perform({ "op" => "expect", "text" => "the ring is amber" })
    r.perform({ "op" => "behaviours" })
    sequence.save
    loaded = described_class.load(dir)
    expect(loaded.frames).to eq(sequence.frames)
    expect(loaded.expectations).to eq(sequence.expectations)
    expect(loaded.steps).to eq(sequence.steps)
    expect(loaded.mode).to eq("visual+text")
    prompt = File.read(File.join(dir, "prompt.md"))
    expect(prompt).to include(VisualBDD_AI::Prompt::INITIAL.lines.first.strip, "Snapshot #1: left-button click",
                              "01-left-button-click-on-the-ring-40-50.png", "from snapshot #1: the ring is amber",
                              "PB-11", "review.txt", "Position X = 0 mm", "(no change in the text)")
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
                                                "No other text", "text snapshot", "test tool")
  end

  it "shows the lines of a text snapshot that changed, in order, each after the line before it" do
    expect(described_class.diff("a\nb\nc", "a\nB\nc\nd")).to eq("  a\n- b\n+ B\n  c\n+ d")
    expect(described_class.diff("a", "a")).to eq("(no change in the text)")
  end

  it "keeps a changed line that is the same as another line of the window" do
    before = "Front\nRight\nDirection\nTop Front Right\nPivot"
    after = "Front\nRight\nDirection\nFront\nPivot"
    expect(described_class.diff(before, after)).to eq("  Direction\n- Top Front Right\n+ Front")
  end

  it "marks the unchanged lines it leaves out between two changes" do
    expect(described_class.diff("a\nb\nc\nd\ne", "A\nb\nc\nd\nE")).to eq("- a\n+ A\n  …\n  d\n- e\n+ E")
  end
end

RSpec.describe VisualBDD_AI::Modes do
  it "reads the mode from the tags" do
    expect(described_class.from_tags(%w[@visual])).to eq("visual")
    expect(described_class.from_tags(%w[@text @slow])).to eq("text")
    expect(described_class.from_tags(%w[@text @visual])).to eq("visual+text")
    expect(described_class.from_tags(%w[@slow])).to be_nil
  end

  it "refuses an unknown mode" do
    expect { described_class.check("audio") }.to raise_error(VisualBDD_AI::Error)
  end
end
