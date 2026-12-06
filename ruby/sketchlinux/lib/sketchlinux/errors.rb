# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # Base class of all errors raised by the gem.
  class Error < StandardError; end

  # The program refused an operation (e.g. a zero-length vector).
  class ApiError < Error
    # @return [Integer] JSON-RPC error code
    attr_reader :code
    # @return [String] English message id, stable across languages
    attr_reader :message_id
    # @return [String] message in the program's current language
    attr_reader :localized_message
    # @return [Hash] extra details, e.g. "column" of a query error
    attr_reader :data

    def initialize(code:, message:, message_id: nil, data: nil)
      @code = code
      @data = data || {}
      @localized_message = message
      @message_id = message_id || message
      super(message)
    end
  end

  # The program process is not running or the transport broke.
  class ConnectionError < Error; end
end
