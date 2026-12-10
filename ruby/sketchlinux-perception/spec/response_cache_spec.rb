# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"
require "tmpdir"

RSpec.describe SketchLinux::Perception::ResponseCache do
  around do |example|
    Dir.mktmpdir do |dir|
      @dir = dir
      example.run
    end
  end

  it "asks once and then answers from disk" do
    cache = described_class.new(dir: @dir)
    calls = 0
    2.times do
      cache.fetch({ a: 1 }) do
        calls += 1
        { "text" => "x" }
      end
    end
    expect(calls).to eq(1)
  end

  it "never asks in replay mode" do
    cache = described_class.new(dir: @dir, mode: :replay)
    expect { cache.fetch({ a: 2 }) { raise "asked" } }.to raise_error(SketchLinux::Perception::CacheMiss)
  end

  it "replays what was recorded" do
    described_class.new(dir: @dir).fetch({ a: 3 }) { { "text" => "saved" } }
    expect(described_class.new(dir: @dir, mode: :replay).fetch({ a: 3 }) { raise "asked" }).to eq("text" => "saved")
  end
end
