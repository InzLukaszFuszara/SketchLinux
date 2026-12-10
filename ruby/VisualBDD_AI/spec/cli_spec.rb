# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::CLI, :tmpdir do
  let(:out) { StringIO.new }
  let(:err) { StringIO.new }
  let(:cli) { described_class.new(out: out, err: err, config: VisualBDD_AI::Configuration.new) }

  def record(name, review: nil)
    app = Helpers::FakeApp.new(png_of(8, 6))
    sequence = VisualBDD_AI::Sequence.new(dir: File.join(@tmp, name), title: name)
    VisualBDD_AI::Recorder.new(app, sequence, settle: 0).start
    sequence.save
    sequence.write_review(review) if review
    sequence
  end

  it "lists the sequences that wait for a review" do
    record("a")
    record("b", review: "[INFO] #0: ok")
    expect(cli.run(["pending", @tmp])).to eq(0)
    expect(out.string.lines.map(&:strip)).to eq([File.join(@tmp, "a", "prompt.md")])
  end

  it "passes when every review is free of errors" do
    record("a", review: "[INFO] #0: ok\n[WARNING] #0: small text")
    expect(cli.run(["verdict", @tmp])).to eq(0)
    expect(out.string).to include("PASSED", "[WARNING] #0: small text", "1 passed, 0 failed")
  end

  it "fails on an [ERROR] line, and with --strict on a [WARNING] line" do
    record("a", review: "[WARNING] #0: small text")
    expect(cli.run(["verdict", @tmp, "--strict"])).to eq(1)
    record("b", review: "[ERROR] #0: the gizmo is hidden")
    expect(described_class.new(out: out, err: err).run(["verdict", @tmp])).to eq(1)
    expect(out.string).to include("FAILED", "[ERROR] #0: the gizmo is hidden")
  end

  it "fails on a review that is not in the format" do
    record("a", review: "Looks fine")
    expect(cli.run(["verdict", @tmp])).to eq(1)
  end

  it "says when reviews are missing" do
    record("a")
    expect(cli.run(["verdict", @tmp])).to eq(2)
    expect(out.string).to include("PENDING", "prompt.md")
    expect(described_class.new(out: out, err: err).run(["verdict", File.join(@tmp, "none")])).to eq(2)
  end

  it "installs the Claude Code skill" do
    expect(cli.run(["install-claude", @tmp])).to eq(0)
    skill = File.read(File.join(@tmp, ".claude", "skills", "visual-review", "SKILL.md"))
    expect(skill).to start_with("---\nname: visual-review")
    expect(skill).to include("visualbdd_ai pending", "review.txt", "visualbdd_ai verdict")
  end

  it "prints the usage for an unknown command" do
    expect(cli.run(["frobnicate"])).to eq(64)
    expect(err.string).to include("Usage: visualbdd_ai")
  end
end
