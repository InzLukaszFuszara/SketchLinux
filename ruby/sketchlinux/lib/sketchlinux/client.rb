# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "json"
require "open3"
require_relative "errors"

module SketchLinux
  # JSON-RPC 2.0 client talking to `sketchlinux --headless --rpc=stdio` (one JSON object per line).
  class Client
    # @return [Array<Hash>] every request and response, kept for diagnostics
    attr_reader :log

    # @param command [Array<String>] program and arguments, e.g. `["sketchlinux"]`
    # @param env [Hash] extra environment variables of the program
    def initialize(command, env: {})
      @stdin, @stdout, @stderr, @thread = Open3.popen3(env, *command, "--headless", "--rpc=stdio")
      @next_id = 0
      @log = []
    end

    # Calls a method and returns its result or raises {ApiError}.
    def call(method, params = nil)
      @next_id += 1
      request = { jsonrpc: "2.0", id: @next_id, method: method }
      request[:params] = params if params
      @log << request
      @stdin.puts(JSON.generate(request))
      @stdin.flush
      line = @stdout.gets or raise ConnectionError, "SketchLinux exited: #{@stderr.read}"
      response = JSON.parse(line)
      @log << response
      if (error = response["error"])
        raise ApiError.new(code: error["code"], message: error["message"],
                           message_id: error.dig("data", "message_id"), data: error["data"])
      end
      response["result"]
    end

    # Process id of the program.
    def pid = @thread.pid

    # Stops the program.
    def close
      call("rpc.shutdown")
    rescue Error, IOError, Errno::EPIPE
      nil
    ensure
      [@stdin, @stdout, @stderr].each { |io| io.close unless io.closed? }
      @thread.value
    end
  end
end
