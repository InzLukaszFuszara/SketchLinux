# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
RSpec.describe "the judges", :tmpdir do
  let(:app) { Helpers::FakeApp.new(png_of(8, 6)) }
  let(:sequence) do
    VisualBDD_AI::Sequence.new(dir: File.join(@tmp, "s"), title: "Orbit", scenario: "Scenario: Orbit").tap do |s|
      recorder = VisualBDD_AI::Recorder.new(app, s, settle: 0)
      recorder.start
      recorder.perform({ "op" => "drag", "from" => "10, 10", "to" => "50, 10", "button" => "left" })
      recorder.perform({ "op" => "expect", "text" => "the box seen from another side" })
    end
  end

  describe VisualBDD_AI::ChatJudge do
    it "is the default and leaves the review to the Claude Code chat" do
      expect(VisualBDD_AI::Configuration.new.build_judge).to be_a(described_class)
      expect(described_class.new.review(sequence)).to be_nil
      expect(File).to exist(File.join(sequence.dir, "prompt.md"))
      expect(sequence).not_to be_reviewed
    end
  end

  describe VisualBDD_AI::ApiJudge do
    let(:answer) { "[INFO] #0: the box.\n[ERROR] #1: the view did not turn.\n" }

    it "sends the whole sequence in one request, every image after its operation" do
      transport = FakeTransport.new(answer)
      described_class.new(transport: transport).review(sequence)
      content = transport.requests.first[:messages].first[:content]
      expect(content.map { |c| c[:type] }).to eq(%w[text text image text image text])
      expect(content[1][:text]).to eq("Snapshot #0: the application after it started")
      expect(content[3][:text]).to start_with("Snapshot #1: left-button drag")
      expect(content.last[:text]).to include("from snapshot #1: the box seen from another side")
    end

    it "uses the initial prompt as the cached system prompt, the default model and effort, and no JSON format" do
      transport = FakeTransport.new(answer)
      described_class.new(transport: transport).review(sequence)
      request = transport.requests.first
      expect(request[:model]).to eq("claude-opus-5-5")
      expect(request[:system_]).to eq([{ type: "text", text: VisualBDD_AI::Prompt::INITIAL,
                                         cache_control: { type: "ephemeral" } }])
      expect(request[:output_config]).to eq(effort: "medium")
      expect(request).not_to have_key(:thinking)
    end

    it "writes the review next to the screenshots and returns the report" do
      report = described_class.new(transport: FakeTransport.new(answer)).review(sequence)
      expect(report).not_to be_passed
      expect(sequence.report.errors.size).to eq(1)
    end

    it "sends text snapshots as text, without images, in text mode" do
      texts = ["Position X = 0 mm", "Position X = 25 mm"]
      seq = VisualBDD_AI::Sequence.new(dir: File.join(@tmp, "t"), title: "Typed", mode: "text")
      recorder = VisualBDD_AI::Recorder.new(app, seq, settle: 0, text_probe: ->(_a) { texts.shift })
      recorder.start
      recorder.perform({ "op" => "type", "text" => "25" })
      transport = FakeTransport.new(answer)
      described_class.new(transport: transport).review(seq)
      content = transport.requests.first[:messages].first[:content]
      expect(content.map { |c| c[:type] }.uniq).to eq(["text"])
      expect(content.map { |c| c[:text] }).to include("Text snapshot:\nPosition X = 0 mm",
                                                      "Text snapshot:\n- Position X = 0 mm\n+ Position X = 25 mm")
    end

    it "raises when the model declines or the answer is cut off" do
      declined = described_class.new(transport: FakeTransport.new({ "stop_reason" => "refusal", "text" => "" }))
      expect { declined.review(sequence) }.to raise_error(VisualBDD_AI::ReviewError, /declined/)
      cut = described_class.new(transport: FakeTransport.new({ "stop_reason" => "max_tokens", "text" => "[INFO]" }))
      expect { cut.review(sequence) }.to raise_error(VisualBDD_AI::ReviewError, /cut off/)
    end

    it "raises on an answer that is not in the review format" do
      judge = described_class.new(transport: FakeTransport.new("Everything looks fine."))
      expect { judge.review(sequence) }.to raise_error(VisualBDD_AI::ReviewError)
      expect(sequence).not_to be_reviewed
    end

    it "asks once and then replays the kept answer" do
      cache = VisualBDD_AI::ResponseCache.new(dir: File.join(@tmp, "cache"))
      transport = FakeTransport.new(answer)
      2.times { described_class.new(transport: transport, cache: cache).review(sequence) }
      expect(transport.requests.size).to eq(1)
      replay = VisualBDD_AI::ResponseCache.new(dir: File.join(@tmp, "cache"), mode: :replay)
      expect(described_class.new(transport: FakeTransport.new, cache: replay).review(sequence)).not_to be_passed
    end

    it "fails in replay mode without a kept answer" do
      replay = VisualBDD_AI::ResponseCache.new(dir: File.join(@tmp, "none"), mode: :replay)
      expect { described_class.new(transport: FakeTransport.new, cache: replay).review(sequence) }
        .to raise_error(VisualBDD_AI::CacheMiss)
    end
  end
end

RSpec.describe VisualBDD_AI::Configuration do
  around do |example|
    saved = ENV.to_h.slice(*%w[VISUALBDD_AI_JUDGE VISUALBDD_AI_MODEL VISUALBDD_AI_STRICT])
    example.run
  ensure
    %w[VISUALBDD_AI_JUDGE VISUALBDD_AI_MODEL VISUALBDD_AI_STRICT].each { |k| ENV[k] = saved[k] }
  end

  it "switches to the API judge as an option" do
    ENV["VISUALBDD_AI_JUDGE"] = "api"
    ENV["VISUALBDD_AI_MODEL"] = "claude-sonnet-5-5"
    judge = described_class.new.build_judge
    expect(judge).to be_a(VisualBDD_AI::ApiJudge)
    expect(judge.model).to eq("claude-sonnet-5-5")
  end

  it "refuses an unknown judge" do
    config = described_class.new
    config.judge = :oracle
    expect { config.build_judge }.to raise_error(VisualBDD_AI::Error)
  end

  it "takes targets as a Hash" do
    config = described_class.new
    config.targets = { "a" => [1, 2] }
    expect(config.targets.resolve("a")).to eq([1, 2])
  end
end
