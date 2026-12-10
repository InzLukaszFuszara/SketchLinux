# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "digest"
require "fileutils"
require "json"

module VisualBDD_AI
  # Keeps the API judge's answers on disk, keyed by a SHA-256 of the request, so a run can be
  # repeated without new API calls. Modes: `:record` (use a kept answer, otherwise ask and keep
  # it) and `:replay` (never ask: a missing answer raises CacheMiss).
  class ResponseCache
    MODES = %i[record replay].freeze

    attr_reader :dir, :mode

    def initialize(dir:, mode: :record)
      raise ArgumentError, "unknown cache mode #{mode.inspect}" unless MODES.include?(mode.to_sym)

      @dir = dir
      @mode = mode.to_sym
    end

    def self.key(request) = Digest::SHA256.hexdigest(JSON.generate(request))

    def fetch(request)
      path = File.join(dir, "#{self.class.key(request)}.json")
      return JSON.parse(File.read(path, encoding: "UTF-8")) if File.exist?(path)
      raise CacheMiss, "no kept answer in #{dir} for this request" if mode == :replay

      answer = yield
      FileUtils.mkdir_p(dir)
      File.write(path, JSON.pretty_generate(answer))
      answer
    end
  end
end
