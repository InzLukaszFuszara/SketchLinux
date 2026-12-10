# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe VisualBDD_AI::Report do
  it "reads [INFO], [WARNING] and [ERROR] lines" do
    report = described_class.parse(<<~TEXT)
      [INFO] #0: the box and the gizmo at the origin.
      [WARNING] #1: the pointer hides part of the arrow.
      [ERROR] #2: the plane did not move.
    TEXT
    expect(report.messages.map(&:level)).to eq(%i[info warning error])
    expect(report.errors.first.text).to eq("#2: the plane did not move.")
    expect(report).not_to be_passed
    expect(report.summary).to eq("1 error(s), 1 warning(s), 1 info")
  end

  it "passes without errors, and with strict also without warnings" do
    report = described_class.parse("[INFO] #0: fine\n[WARNING] #1: small text\n")
    expect(report).to be_passed
    expect(report.passed?(strict: true)).to be(false)
  end

  it "joins an untagged line to the message before it" do
    report = described_class.parse("[INFO] #0: the box\n  seen from the front\n")
    expect(report.messages.map(&:text)).to eq(["#0: the box seen from the front"])
  end

  it "keeps text before the first tag as a warning" do
    report = described_class.parse("Here is my review:\n[INFO] #0: ok\n")
    expect(report.warnings.first.text).to include("Here is my review:")
  end

  it "refuses an answer without any tagged line" do
    expect { described_class.parse("Looks good to me.") }.to raise_error(VisualBDD_AI::ReviewError)
    expect { described_class.parse("") }.to raise_error(VisualBDD_AI::ReviewError)
  end

  it "prints the messages as tagged lines" do
    expect(described_class.parse("[error]x\n[ERROR] #1: y").to_s)
      .to eq("[WARNING] text outside the review format: [error]x\n[ERROR] #1: y")
  end
end
