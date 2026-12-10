# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "tmpdir"

module SketchLinux
  module Perception
    # Starts the program's window on an X display (Xvfb in CI), with fresh preferences, and
    # gives the mouse, the keyboard and the screen of that window.
    class Session
      DEFAULT_SIZE = [1440, 860].freeze

      attr_reader :mouse, :keyboard, :screen, :backend, :size, :pid

      # @param binary [String] the program, e.g. target/debug/sketchlinux
      # @param env [Hash] start-up state, e.g. "SKETCHLINUX_SAMPLE" => "box", "SKETCHLINUX_TAB" => "plane"
      def initialize(binary:, size: DEFAULT_SIZE, locale: "en", env: {}, args: [],
                     backend: XdotoolBackend.new, settle: 3.0)
        @binary = binary
        @size = size
        @locale = locale
        @env = env
        @args = args
        @backend = backend
        @settle = settle
        @mouse = Mouse.new(backend)
        @keyboard = Keyboard.new(backend)
        @screen = Screen.new(backend, size: size)
      end

      def start
        @home = Dir.mktmpdir("sketchlinux-perception")
        @pid = Process.spawn(variables, *@binary.split, "--locale=#{@locale}", *@args,
                             out: File::NULL, err: File.join(@home, "stderr.log"), pgroup: true)
        window = @backend.window_of(@pid)
        width, height = @backend.place(window)
        @screen.size = [width, height] if width.positive? && height.positive?
        @backend.pause(@settle)
        self
      rescue StandardError
        stop
        raise
      end

      def stop
        if @pid
          begin
            Process.kill("TERM", -@pid)
            Process.wait(@pid)
          rescue Errno::ESRCH, Errno::ECHILD
            nil
          end
          @pid = nil
        end
        FileUtils.rm_rf(@home) if @home
        @home = nil
      end

      # Waits for the window to draw the result of the last action.
      def settle(seconds = 1.0) = @backend.pause(seconds)

      private

      def variables
        icd = Dir["/usr/share/vulkan/icd.d/lvp_icd*.json"].first
        {
          "SKETCHLINUX_SIZE" => size.join("x"), "SKETCHLINUX_NO_WELCOME" => "1",
          "SKETCHLINUX_NO_RECOVERY" => "1", "SKETCHLINUX_LOCALE" => @locale, "LANGUAGE" => @locale,
          "XDG_CONFIG_HOME" => @home, "XDG_STATE_HOME" => @home, "XDG_DATA_HOME" => @home,
          "DISPLAY" => @backend.respond_to?(:display) ? @backend.display : ENV.fetch("DISPLAY", nil),
          "VK_ICD_FILENAMES" => ENV.fetch("VK_ICD_FILENAMES", icd)
        }.compact.merge(@env)
      end
    end
  end
end
