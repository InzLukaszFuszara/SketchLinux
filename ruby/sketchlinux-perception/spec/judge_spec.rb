# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Perception::Judge do
  let(:shot) { SketchLinux::Perception::Screenshot.new(png_of(40, 30)) }

  it "asks for structured JSON with the cached system prompt, the default model and effort" do
    transport = FakeTransport.new({ "found" => true, "x" => 3, "y" => 4, "explanation" => "" })
    judge = described_class.new(transport: transport, model: "claude-opus-5-5", effort: "medium")
    judge.locate(shot, "the red arrow")
    request = transport.requests.first
    expect(request[:model]).to eq("claude-opus-5-5")
    expect(request[:system_].first[:cache_control]).to eq(type: "ephemeral")
    expect(request[:output_config][:effort]).to eq("medium")
    expect(request[:output_config][:format][:type]).to eq("json_schema")
    expect(request[:messages].first[:content].first[:type]).to eq("image")
    expect(request).not_to have_key(:thinking)
  end

  it "returns window pixels of a found element" do
    judge = described_class.new(transport: FakeTransport.new({ "found" => true, "x" => 12, "y" => 7,
                                                               "explanation" => "" }))
    expect(judge.locate(shot, "the X field")).to eq([12, 7])
  end

  it "keeps a point inside the screenshot" do
    judge = described_class.new(transport: FakeTransport.new({ "found" => true, "x" => 99, "y" => -5,
                                                               "explanation" => "" }))
    expect(judge.locate(shot, "the corner")).to eq([39, 0])
  end

  it "raises NotFound with the model's explanation" do
    judge = described_class.new(transport: FakeTransport.new({ "found" => false, "x" => 0, "y" => 0,
                                                               "explanation" => "no gizmo" }))
    expect { judge.locate(shot, "the gizmo") }.to raise_error(SketchLinux::Perception::NotFound, /no gizmo/)
  end

  it "raises JudgeError when the model declines" do
    judge = described_class.new(transport: FakeTransport.new({ "stop_reason" => "refusal", "text" => "" }))
    expect { judge.locate(shot, "x") }.to raise_error(SketchLinux::Perception::JudgeError, /declined/)
  end

  it "raises JudgeError on an answer that is not JSON" do
    judge = described_class.new(transport: FakeTransport.new({ "stop_reason" => "end_turn", "text" => "Sure!" }))
    expect { judge.locate(shot, "x") }.to raise_error(SketchLinux::Perception::JudgeError, /JSON/)
  end

  it "compares the screen before and after and returns a verdict" do
    transport = FakeTransport.new({ "verdict" => "fail", "observations" => "the gizmo is behind the box",
                                    "violated" => ["PB-10"], "reason" => "hidden" })
    behaviours = SketchLinux::Perception::Behaviours.parse("- **PB-10** The gizmo is drawn over the model.\n")
    verdict = described_class.new(transport: transport)
                             .assess(before: shot, after: shot, expectation: "the gizmo", scenario: "Scenario: X",
                                     behaviours: behaviours)
    expect(verdict).not_to be_pass
    expect(verdict.violated).to eq(["PB-10"])
    content = transport.requests.first[:messages].first[:content]
    expect(content.count { |c| c[:type] == "image" }).to eq(2)
    expect(content.last[:text]).to include("Scenario: X", "the gizmo", "PB-10")
  end

  it "passes only a pass verdict" do
    transport = FakeTransport.new({ "verdict" => "unsure", "observations" => "", "violated" => [], "reason" => "" })
    expect(described_class.new(transport: transport).assess(after: shot)).not_to be_pass
  end

  it "uses the response cache" do
    Dir.mktmpdir do |dir|
      cache = SketchLinux::Perception::ResponseCache.new(dir: dir)
      transport = FakeTransport.new({ "found" => true, "x" => 1, "y" => 1, "explanation" => "" })
      judge = described_class.new(transport: transport, cache: cache)
      2.times { judge.locate(shot, "a") }
      expect(transport.requests.size).to eq(1)
    end
  end
end
