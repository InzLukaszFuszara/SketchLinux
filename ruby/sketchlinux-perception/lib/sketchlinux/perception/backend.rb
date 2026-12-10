# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "open3"

module SketchLinux
  module Perception
    # Sends pointer and key events to an X display with xdotool and captures it with
    # ImageMagick's import. Coordinates are relative to the window's top-left corner.
    class XdotoolBackend
      attr_accessor :origin
      attr_reader :display

      # @param display [String] X display, e.g. ":99"
      # @param origin [Array(Integer, Integer)] screen position of the window's top-left corner
      def initialize(display: ENV.fetch("DISPLAY", ":99"), origin: [0, 0])
        @display = display
        @origin = origin
      end

      def move(x, y) = xdotool("mousemove", "--sync", *screen(x, y))
      def down(button) = xdotool("mousedown", button.to_s)
      def up(button) = xdotool("mouseup", button.to_s)

      def click(button, repeat: 1, delay_ms: 80)
        xdotool("click", "--repeat", repeat.to_s, "--delay", delay_ms.to_s, button.to_s)
      end

      def type(text) = xdotool("type", "--delay", "40", "--", text)
      def key(name) = xdotool("key", name)
      def pause(seconds) = sleep(seconds)

      # @return [String] PNG bytes of the rectangle x, y, width, height of the window
      def capture(x, y, width, height)
        sx, sy = screen(x, y)
        run("import", "-display", display, "-window", "root", "-crop", "#{width}x#{height}+#{sx}+#{sy}",
            "+repage", "png:-")
      end

      # Waits for a window of the process and returns its id.
      def window_of(pid, timeout: 30)
        run("timeout", timeout.to_s, "xdotool", "search", "--sync", "--onlyvisible", "--pid", pid.to_s).split.last
      end

      # Moves the window to the top-left corner of the screen and remembers where it is.
      def place(window, x: 0, y: 0)
        xdotool("windowmove", "--sync", window, x.to_s, y.to_s)
        geometry = run("xdotool", "getwindowgeometry", "--shell", window)
        values = geometry.scan(/^(\w+)=(-?\d+)/).to_h { |k, v| [k, v.to_i] }
        @origin = [values.fetch("X", x), values.fetch("Y", y)]
        [values.fetch("WIDTH", 0), values.fetch("HEIGHT", 0)]
      end

      private

      def screen(x, y) = [(origin[0] + x).round.to_s, (origin[1] + y).round.to_s]

      def xdotool(*) = run("xdotool", *)

      def run(*command)
        out, err, status = Open3.capture3({ "DISPLAY" => display }, *command, binmode: true)
        raise Error, "#{command.first(2).join(" ")} failed: #{err.strip}" unless status.success?

        out
      end
    end

    # Records the events instead of sending them; for unit tests and dry runs.
    class RecordingBackend
      attr_reader :events
      attr_accessor :screenshot

      def initialize(screenshot: nil)
        @events = []
        @screenshot = screenshot
      end

      def move(x, y) = events << [:move, x.round, y.round]
      def down(button) = events << [:down, button]
      def up(button) = events << [:up, button]
      def click(button, repeat: 1, delay_ms: 80) = events << [:click, button, repeat, delay_ms]
      def type(text) = events << [:type, text]
      def key(name) = events << [:key, name]
      def pause(seconds) = events << [:pause, seconds]

      def capture(x, y, width, height)
        events << [:capture, x, y, width, height]
        screenshot or raise Error, "the recording backend has no screenshot"
      end
    end
  end
end
