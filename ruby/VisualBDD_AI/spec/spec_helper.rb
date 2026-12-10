# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
$LOAD_PATH.unshift(File.expand_path("../lib", __dir__))
require "visualbdd_ai"
require "visualbdd_ai/cli"
require "json"
require "stringio"
require "tmpdir"
require "zlib"

module Helpers
  # A minimal valid grey PNG of the given size.
  def png_of(width, height)
    chunk = ->(type, data) { [data.bytesize].pack("N") + type + data + [Zlib.crc32(type + data)].pack("N") }
    rows = ("\x00".b + ("\x80".b * width)) * height
    VisualBDD_AI::Png::SIGNATURE + chunk.call("IHDR", [width, height, 8, 0, 0, 0, 0].pack("NNCCCCC")) +
      chunk.call("IDAT", Zlib::Deflate.deflate(rows)) + chunk.call("IEND", "")
  end

  # An application double whose screenshots are small PNGs.
  class FakeApp
    attr_reader :backend, :mouse, :keyboard, :screen, :settled

    def initialize(png)
      @backend = VisualBDD_AI::RecordingBackend.new(screenshot: png)
      @mouse = VisualBDD_AI::Mouse.new(@backend, step_pause: 0)
      @keyboard = VisualBDD_AI::Keyboard.new(@backend)
      @screen = VisualBDD_AI::Screen.new(@backend, size: [8, 6])
      @settled = []
    end

    def settle(seconds) = @settled << seconds
  end

  # An application double that can be started and stopped.
  class StartableApp < FakeApp
    attr_reader :started, :stopped

    def start
      @started = true
      self
    end

    def stop = @stopped = true
  end
end

# Stands in for Claude: records the requests and answers with prepared texts.
class FakeTransport
  attr_reader :requests

  def initialize(*replies)
    @replies = replies
    @requests = []
  end

  def call(params)
    @requests << params
    reply = @replies.shift or raise "no reply prepared"
    reply.is_a?(Hash) ? reply : { "stop_reason" => "end_turn", "text" => reply }
  end
end

RSpec.configure do |config|
  config.include Helpers
  config.around(:each, :tmpdir) do |example|
    Dir.mktmpdir("visualbdd_ai-spec") do |dir|
      @tmp = dir
      example.run
    end
  end
end
