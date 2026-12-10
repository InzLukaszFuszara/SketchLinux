# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "lib/visualbdd_ai/version"

Gem::Specification.new do |spec|
  spec.name = "VisualBDD_AI"
  spec.version = VisualBDD_AI::VERSION
  spec.authors = ["SketchLinux contributors"]
  spec.summary = "Visual BDD: drive a desktop window with the mouse, record a screenshot after every " \
                 "operation and have an AI review the sequence"
  spec.description = "Runs Cucumber scenarios against any X11 desktop application with mouse clicks, long " \
                     "presses, drags with the left, right and middle button and the wheel, types values " \
                     "only where the window asks for them, and takes a screenshot after every operation. " \
                     "The sequence is reviewed against the scenario and the preferred behaviours of the " \
                     "interface by Claude: in the Claude Code chat by default, or through the Claude API " \
                     "as an option. The review is a series of [INFO], [WARNING] and [ERROR] lines."
  spec.homepage = "https://github.com/InzLukaszFuszara/SketchLinux/tree/main/ruby/VisualBDD_AI"
  spec.license = "LGPL-3.0-or-later"
  spec.required_ruby_version = ">= 3.3"
  spec.files = Dir["lib/**/*.rb", "exe/*", "templates/**/*", "README.md"]
  spec.bindir = "exe"
  spec.executables = ["visualbdd_ai"]
  spec.require_paths = ["lib"]
  # Reads feature files for the converter (the parser Cucumber uses).
  spec.add_dependency "cucumber-gherkin", ">= 26", "< 40"
  # The Claude API is optional: add `gem "anthropic"` to your Gemfile to judge with --api.
  spec.metadata["rubygems_mfa_required"] = "true"
end
