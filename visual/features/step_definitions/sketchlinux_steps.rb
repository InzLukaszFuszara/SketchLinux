# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The only SketchLinux-specific step; every other step comes from VisualBDD_AI.
Given("SketchLinux shows the sample {string} on the {string} tab") do |sample, tab|
  start_application(env: { "SKETCHLINUX_SAMPLE" => sample, "SKETCHLINUX_TAB" => tab })
end
