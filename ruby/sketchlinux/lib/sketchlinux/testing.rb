# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "json"
require "tmpdir"
require_relative "../sketchlinux"

module SketchLinux
  # Helpers for BDD step definitions and other tests that drive the real program.
  module Testing
    module_function

    # Starts the program once for the whole test run.
    # @param binary [String] path or command, e.g. `target/debug/sketchlinux` or an AppImage
    def launch(binary:, vulkan: "lavapipe")
      ENV["VK_ICD_FILENAMES"] ||= lavapipe_icd if vulkan == "lavapipe"
      @binary = binary
      SketchLinux.connect(command: binary.split)
      at_exit { SketchLinux.disconnect }
    end

    # Writes the RPC log of a failed scenario to `artifacts/`.
    def collect_artifacts(name)
      FileUtils.mkdir_p("artifacts")
      file = File.join("artifacts", "#{name.gsub(/[^\w.-]+/, "_")}.rpc.json")
      File.write(file, JSON.pretty_generate(SketchLinux.client.log.last(200)))
      file
    end

    # Opens the real window and reports every control it shows (ROADMAP §5.5): Hash with
    # "controls", each with "type", "role", "name_source" ("label", "labelled-by", "content",
    # "placeholder", "tooltip" or "none"), "text", "value" (what an entry holds or a drop-down
    # shows), "tooltip", "keyboard" (reachable with Tab), "active" (whether a toggle is on; nil
    # for other controls) and "bounds" ([x, y, width, height] in window pixels; nil when not
    # shown), and "texts", every text the window shows.
    # Needs a display; without one it runs under `xvfb-run`.
    # @param env [Hash] start-up state, e.g. "SKETCHLINUX_ACTION" => "win.preferences"
    # @param settings [Hash] preferences saved by an earlier run, e.g. "unit" => "cm"
    def a11y_report(locale: "en", size: [1280, 860], env: {}, args: [], settings: {}, binary: @binary)
      Dir.mktmpdir("sketchlinux-a11y") do |dir|
        report = File.join(dir, "report.json")
        write_settings(dir, settings) unless settings.empty?
        vars = {
          "GTK_A11Y" => "test", "SKETCHLINUX_A11Y_REPORT" => report, "SKETCHLINUX_NO_WELCOME" => "1",
          "SKETCHLINUX_SIZE" => size.join("x"), "XDG_CONFIG_HOME" => dir, "GSK_RENDERER" => "cairo",
          "XDG_STATE_HOME" => dir, "XDG_DATA_HOME" => dir
        }.merge(env)
        command = [*binary.split, "--locale=#{locale}", *args]
        command = ["xvfb-run", "-a", *command] unless ENV["DISPLAY"] || ENV["WAYLAND_DISPLAY"]
        system(vars, *command, out: File::NULL, err: File::NULL, exception: false)
        unless File.exist?(report)
          raise Error, "the window wrote no accessibility report (is a display or xvfb-run available?)"
        end

        JSON.parse(File.read(report))
      end
    end

    # Writes the preferences file the program reads from `XDG_CONFIG_HOME`.
    def write_settings(config_home, settings)
      folder = File.join(config_home, "sketchlinux")
      FileUtils.mkdir_p(folder)
      lines = settings.map { |key, value| "#{key}=#{value}" }
      File.write(File.join(folder, "settings.ini"), ["[sketchlinux]", *lines, ""].join("\n"))
    end

    def lavapipe_icd
      Dir["/usr/share/vulkan/icd.d/lvp_icd*.json"].first
    end
  end
end
