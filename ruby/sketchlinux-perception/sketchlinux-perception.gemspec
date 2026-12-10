# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "lib/sketchlinux/perception/version"

Gem::Specification.new do |spec|
  spec.name = "sketchlinux-perception"
  spec.version = SketchLinux::Perception::VERSION
  spec.authors = ["SketchLinux contributors"]
  spec.summary = "Perceptual tests of SketchLinux: mouse-driven BDD scenarios judged by AI from screenshots"
  spec.description = "Drives the SketchLinux window as a person does, with mouse clicks, long presses, " \
                     "drags with any button and the wheel, types values only where the window asks " \
                     "for them, and has Claude judge PNG screenshots against the BDD scenario and " \
                     "the preferred behaviours of the interface."
  spec.homepage = "https://github.com/InzLukaszFuszara/SketchLinux"
  spec.license = "LGPL-3.0-or-later"
  spec.required_ruby_version = ">= 3.3"
  spec.files = Dir["lib/**/*.rb", "README.md"]
  spec.require_paths = ["lib"]
  spec.add_dependency "anthropic", "~> 2.19"
  spec.metadata["rubygems_mfa_required"] = "true"
end
