# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Visual scenarios of SketchLinux with the VisualBDD_AI gem (wiki: Visual tests). The window is
# driven with the mouse, a screenshot is taken after every operation and the sequence is
# reviewed by Claude: in the Claude Code chat by default, through the API with
# VISUALBDD_AI_JUDGE=api.
require "visualbdd_ai/cucumber"

root = File.expand_path("../../..", __dir__)
locale = ENV.fetch("SKETCHLINUX_LOCALE", "en")

VisualBDD_AI.configure do |c|
  c.command = [ENV.fetch("SKETCHLINUX_BIN", File.join(root, "target/debug/sketchlinux")), "--locale=#{locale}"]
  c.size = [1440, 860]
  c.env = {
    "SKETCHLINUX_SIZE" => "1440x860", "SKETCHLINUX_NO_WELCOME" => "1", "SKETCHLINUX_NO_RECOVERY" => "1",
    "SKETCHLINUX_LOCALE" => locale, "LANGUAGE" => locale,
    "VK_ICD_FILENAMES" => ENV.fetch("VK_ICD_FILENAMES") { Dir["/usr/share/vulkan/icd.d/lvp_icd*.json"].first }
  }.compact
  c.fresh_dirs = %w[XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME]
  c.startup_wait = 4.0
  c.targets = File.join(root, "visual/targets.yml")
  c.behaviours = File.join(root, "visual/preferred-behaviours.md")
  c.output = File.join(root, "artifacts/visual")
end
