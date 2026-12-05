# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "fileutils"
require "json"
require_relative "../sketchlinux"

module SketchLinux
  # Helpers for BDD step definitions and other tests that drive the real program.
  module Testing
    module_function

    # Starts the program once for the whole test run.
    # @param binary [String] path or command, e.g. `target/debug/sketchlinux` or an AppImage
    def launch(binary:, vulkan: "lavapipe")
      ENV["VK_ICD_FILENAMES"] ||= lavapipe_icd if vulkan == "lavapipe"
      SketchLinux.connect(command: binary.split)
      at_exit { SketchLinux.disconnect }
    end

    # Writes the RPC log of a failed scenario to `artifacts/`.
    def collect_artifacts(name)
      FileUtils.mkdir_p("artifacts")
      file = File.join("artifacts", "#{name.gsub(/[^\w.-]+/, '_')}.rpc.json")
      File.write(file, JSON.pretty_generate(SketchLinux.client.log.last(200)))
      file
    end

    def lavapipe_icd
      Dir["/usr/share/vulkan/icd.d/lvp_icd*.json"].first
    end
  end
end
