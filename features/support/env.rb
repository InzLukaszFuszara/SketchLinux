# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Starts the real program once and gives every scenario a fresh document (ROADMAP §6.1).
# Steps must use only the public `sketchlinux` gem — no back doors.
$LOAD_PATH.unshift(File.expand_path("../../verification", __dir__))
require "rspec/expectations"
require "sketchlinux/testing"

SKETCHLINUX_BIN = ENV.fetch("SKETCHLINUX_BIN", File.expand_path("../../target/debug/sketchlinux", __dir__))
SketchLinux::Testing.launch(
  binary: SKETCHLINUX_BIN,
  vulkan: ENV.fetch("SKETCHLINUX_VULKAN", "lavapipe")
)

# API coverage report (ROADMAP §6.1): public RPC methods no scenario called.
at_exit do
  next unless SketchLinux.client

  uncalled = SketchLinux.client.call("rpc.coverage")["uncalled"]
  warn "API coverage: not exercised by any scenario: #{uncalled.join(", ")}" unless uncalled.empty?
  abort "API coverage gaps" if ENV["SKETCHLINUX_STRICT_API_COVERAGE"] && !uncalled.empty?
rescue SketchLinux::Error
  nil
end

# UI language of this run; CI runs `@i18n` scenarios again with SKETCHLINUX_LOCALE=pl.
LOCALE = ENV.fetch("SKETCHLINUX_LOCALE", "en")

Before do
  SketchLinux.reset!(locale: LOCALE)
end

After do |scenario|
  if scenario.failed?
    file = SketchLinux::Testing.collect_artifacts(scenario.name)
    log("RPC log saved to #{file}")
  end
end

# Shortcut used by step definitions.
module DocumentHelpers
  def doc = SketchLinux.active_document

  # Runs the block and returns the SketchLinux::ApiError it raised (or nil).
  def capture_api_error
    yield
    nil
  rescue SketchLinux::ApiError => e
    e
  end
end
World(DocumentHelpers)
