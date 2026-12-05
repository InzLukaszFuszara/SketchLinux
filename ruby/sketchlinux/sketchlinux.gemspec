# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require_relative "lib/sketchlinux/version"

Gem::Specification.new do |spec|
  spec.name = "sketchlinux"
  spec.version = SketchLinux::VERSION
  spec.authors = ["SketchLinux contributors"]
  spec.summary = "Ruby API for SketchLinux, the Bézier-curve 3D sketching program"
  spec.description = "Drives SketchLinux over JSON-RPC and ships a native Rust extension " \
                     "with the same geometry kernel as the program."
  spec.homepage = "https://github.com/InzLukaszFuszara/SketchLinux"
  spec.license = "LGPL-3.0-or-later"
  spec.required_ruby_version = ">= 3.3"
  spec.files = Dir["lib/**/*.rb", "ext/sketchlinux_native/{extconf.rb,Cargo.toml,Cargo.lock}",
                   "ext/sketchlinux_native/src/**/*.rs", "ext/sketchlinux_native/vendor/**/*.{rs,toml}",
                   "LICENSE"]
  spec.require_paths = ["lib"]
  spec.extensions = ["ext/sketchlinux_native/extconf.rb"]
  spec.add_dependency "rb_sys", "~> 0.9"
  spec.metadata["rubygems_mfa_required"] = "true"
end
