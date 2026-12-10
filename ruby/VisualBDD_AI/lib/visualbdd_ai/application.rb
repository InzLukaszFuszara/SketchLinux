# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "tmpdir"

module VisualBDD_AI
  # Starts a desktop application on an X11 display (Xvfb in CI) and gives the mouse, the
  # keyboard and the screen of its window. Nothing here knows which application it is.
  class Application
    attr_reader :mouse, :keyboard, :screen, :backend, :pid, :home

    # @param command [Array<String>, String] the command that starts the application
    # @param env [Hash] its environment; "{home}" in a value becomes the start's own empty
    #   folder (removed when the application stops), e.g. for files a text probe reads
    # @param fresh_dirs [Array<String>] variables to point at a new empty folder for every start,
    #   e.g. XDG_CONFIG_HOME, so that no preferences are left from an earlier run
    # @param size [Array(Integer, Integer), nil] the window's size; nil reads it from the window
    def initialize(command:, env: {}, fresh_dirs: [], size: nil, backend: XdotoolBackend.new,
                   startup_wait: 2.0)
      @command = command.is_a?(String) ? command.split : command
      @env = env
      @fresh_dirs = fresh_dirs
      @backend = backend
      @startup_wait = startup_wait
      @size = size
      @mouse = Mouse.new(backend)
      @keyboard = Keyboard.new(backend)
      @screen = Screen.new(backend, size: size)
    end

    def start
      @home = Dir.mktmpdir("visualbdd_ai")
      @pid = Process.spawn(variables, *@command, out: File::NULL, err: File.join(@home, "stderr.log"),
                                                 pgroup: true)
      width, height = @backend.place(@backend.window_of(@pid))
      @screen.size = @size || [width, height]
      settle(@startup_wait)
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

    # Waits for the window to draw the result of the last operation.
    def settle(seconds = 1.0) = @backend.pause(seconds)

    def variables
      fresh = @fresh_dirs.to_h { |name| [name, @home] }
      env = @env.transform_values { |v| v.to_s.gsub("{home}", @home.to_s) }
      { "DISPLAY" => @backend.display }.merge(fresh).merge(env)
    end
  end
end
