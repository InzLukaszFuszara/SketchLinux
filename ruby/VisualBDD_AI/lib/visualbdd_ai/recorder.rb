# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Performs mouse and keyboard operations on an application and adds a screenshot to the
  # sequence after every one of them, named after the operation.
  class Recorder
    attr_reader :sequence

    # @param application [Application] a started application
    # @param targets [Targets] named points of the window
    # @param settle [Float] seconds to let the window redraw before the screenshot
    def initialize(application, sequence, targets: Targets.new, settle: 1.0)
      @app = application
      @sequence = sequence
      @targets = targets
      @settle = settle
    end

    # The first screenshot: the application as it started.
    def start(action = "the application after it started")
      @sequence.add(@app.screen.capture, action: action)
    end

    def click(target, button: :left, count: 1)
      x, y = point(target)
      name = { 1 => "click", 2 => "double-click", 3 => "triple-click" }.fetch(count, "#{count} clicks")
      perform("#{button}-button #{name} on #{describe(target, x, y)}") do
        @app.mouse.click(x, y, button: button, count: count)
      end
    end

    def long_press(target, button: :left, seconds: Mouse::LONG_PRESS_SECONDS)
      x, y = point(target)
      perform("#{button}-button long press (#{seconds} s) on #{describe(target, x, y)}") do
        @app.mouse.long_press(x, y, button: button, seconds: seconds)
      end
    end

    # @param to [String, Array(Integer, Integer)] a target, or an offset { dx:, dy: }
    def drag(from, to, button: :left)
      fx, fy = point(from)
      tx, ty = to.is_a?(Hash) ? [fx + to.fetch(:dx, 0), fy + to.fetch(:dy, 0)] : point(to)
      goal = to.is_a?(Hash) ? "(#{tx}, #{ty})" : describe(to, tx, ty)
      perform("#{button}-button drag from #{describe(from, fx, fy)} to #{goal}") do
        @app.mouse.drag([fx, fy], [tx, ty], button: button)
      end
    end

    def scroll(target, notches: 1, direction: :down)
      x, y = point(target)
      perform("wheel turned #{direction} #{notches} notch(es) over #{describe(target, x, y)}") do
        @app.mouse.scroll(x, y, notches: notches, direction: direction)
      end
    end

    def type(text) = perform("typed #{text.inspect}") { @app.keyboard.type(text) }
    def press(key) = perform("pressed #{key}") { @app.keyboard.press(key) }

    private

    def perform(action)
      yield
      @app.settle(@settle)
      @sequence.add(@app.screen.capture, action: action)
    end

    def point(target) = target.is_a?(Array) ? target : @targets.resolve(target)

    def describe(target, x, y)
      literal = target.is_a?(Array) || Targets::POINT.match?(target)
      literal ? "(#{x}, #{y})" : "\"#{target}\" (#{x}, #{y})"
    end
  end
end
