# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
$LOAD_PATH.unshift(File.expand_path("../lib", __dir__))
require "sketchlinux/perception"
require "zlib"

# A minimal valid PNG of the given size (one grey pixel row repeated), for tests.
def png_of(width, height)
  chunk = lambda do |type, data|
    [data.bytesize].pack("N") + type + data + [Zlib.crc32(type + data)].pack("N")
  end
  rows = ("\x00".b + ("\x80".b * width)) * height
  SketchLinux::Perception::Png::SIGNATURE +
    chunk.call("IHDR", [width, height, 8, 0, 0, 0, 0].pack("NNCCCCC")) +
    chunk.call("IDAT", Zlib::Deflate.deflate(rows)) + chunk.call("IEND", "")
end

# Stands in for Claude: records the requests and answers with prepared replies.
class FakeTransport
  attr_reader :requests

  def initialize(*replies)
    @replies = replies
    @requests = []
  end

  def call(params)
    @requests << params
    reply = @replies.shift or raise "no reply prepared"
    return reply if reply.key?("stop_reason")

    { "stop_reason" => "end_turn", "text" => JSON.generate(reply) }
  end
end
