# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # Types values into the program's fields. Perceptual tests use the mouse for everything
    # else, so only the keys needed to enter a value are allowed: printable text, Return to
    # confirm and BackSpace to correct. A shortcut raises ForbiddenKey.
    class Keyboard
      ALLOWED_KEYS = %w[Return KP_Enter BackSpace].freeze

      def self.allowed_text?(text) = text.match?(/\A[[:print:]]*\z/)

      def initialize(backend)
        @backend = backend
      end

      def type(text)
        text = text.to_s
        unless self.class.allowed_text?(text)
          raise ForbiddenKey, "only printable text can be typed, not #{text.inspect}"
        end

        @backend.type(text) unless text.empty?
      end

      def press(key)
        unless ALLOWED_KEYS.include?(key)
          raise ForbiddenKey, "#{key} is not needed to enter a value; use the mouse " \
                              "(allowed: #{ALLOWED_KEYS.join(", ")})"
        end

        @backend.key(key)
      end

      # Types a value and confirms it with Return.
      def enter(text)
        type(text)
        press("Return")
      end
    end
  end
end
