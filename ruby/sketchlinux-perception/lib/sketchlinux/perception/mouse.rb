# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # Mouse gestures of a person: clicks, long presses, drags with any button and the wheel.
    class Mouse
      # X11 button numbers.
      BUTTONS = { left: 1, middle: 2, right: 3 }.freeze
      # The wheel is a button press per notch.
      WHEEL = { up: 4, down: 5, left: 6, right: 7 }.freeze
      # GTK's long press in the 3D view takes one second; hold a little longer.
      LONG_PRESS_SECONDS = 1.5

      def initialize(backend, step_pause: 0.02)
        @backend = backend
        @step_pause = step_pause
      end

      def click(x, y, button: :left, count: 1)
        @backend.move(x, y)
        @backend.click(number(button), repeat: count)
      end

      def double_click(x, y, button: :left) = click(x, y, button: button, count: 2)

      # Selects all the text of a field the way a person does without Ctrl+A.
      def triple_click(x, y) = click(x, y, count: 3)

      # Presses, holds still and releases.
      def long_press(x, y, button: :left, seconds: LONG_PRESS_SECONDS)
        @backend.move(x, y)
        @backend.down(number(button))
        @backend.pause(seconds)
        @backend.up(number(button))
      end

      # Presses at `from`, moves in small steps to `to` (so the program sees a drag, not a
      # jump), optionally holds there, and releases.
      def drag(from, to, button: :left, steps: 20, hold: 0)
        b = number(button)
        @backend.move(*from)
        @backend.down(b)
        (1..steps).each do |i|
          t = i.to_f / steps
          @backend.move(from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t)
          @backend.pause(@step_pause)
        end
        @backend.pause(hold) if hold.positive?
        @backend.up(b)
      end

      # Turns the wheel over a point: `:up` (towards the screen), `:down`, `:left` or `:right`.
      def scroll(x, y, notches: 1, direction: :down)
        code = WHEEL.fetch(direction) { raise ArgumentError, "unknown wheel direction #{direction.inspect}" }
        @backend.move(x, y)
        @backend.click(code, repeat: notches, delay_ms: 120)
      end

      private

      def number(button)
        BUTTONS.fetch(button.to_sym) { raise ArgumentError, "unknown mouse button #{button.inspect}" }
      end
    end
  end
end
