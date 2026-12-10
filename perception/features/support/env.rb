# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Perceptual scenarios (wiki: Perceptual tests): the real window is driven with the mouse and
# Claude judges the screenshots. Opt-in: `bundle exec rake perception` (needs a display and
# API credentials; see the wiki for the replay cache).
require "sketchlinux/perception/cucumber"

root = File.expand_path("../../..", __dir__)
SketchLinux::Perception::Cucumber.configure(
  binary: ENV.fetch("SKETCHLINUX_BIN", File.join(root, "target/debug/sketchlinux")),
  behaviours: File.join(root, "perception/preferred-behaviours.md")
)
