# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Checks criterion results against the performance targets of the roadmap (ROADMAP §6.3).
# Reads target/criterion/<group>/<function>/new/estimates.json and compares the mean.
# A missing result fails too, so a renamed benchmark cannot silently drop its target.
# Usage: ruby scripts/check-criterion.rb [criterion directory]
#
# CRITERION_CI_FACTOR (default 1) widens the CPU targets on shared CI runners, whose timings
# vary by tens of per cent from run to run: a mean above the roadmap target but within
# target × factor is reported as "OVER TARGET (within the CI limit)" and does not fail.
require "json"

# "group/function" => [maximum mean in milliseconds, where the target comes from]
TARGETS = {
  "rubber band over 1 M faces/window" => [100.0, "M2.9: rubber band over 1 M faces"],
  "rubber band over 1 M faces/crossing" => [100.0, "M2.9: rubber band over 1 M faces"],
  "slab over 1 M vertices/window" => [100.0, "M3.5: section slab over 1 M vertices"],
  "slab over 1 M vertices/crossing" => [100.0, "M3.5: section slab over 1 M vertices"]
}.freeze

# 60 fps in every section mode on 1 M triangles (M3.6). Frame times are measured on whatever
# Vulkan device the bench found; on a software renderer (lavapipe, kind "CPU") they are only
# reported, because the target is about GPUs.
FRAME_TARGETS = %w[off highlight x-ray cut slab].to_h do |mode|
  ["frame on 1 M triangles/#{mode}", [1000.0 / 60, "M3.6: 60 fps on 1 M triangles"]]
end.freeze

dir = ARGV[0] || File.expand_path("../target/criterion", __dir__)
ci_factor = Float(ENV.fetch("CRITERION_CI_FACTOR", "1"))
abort "CRITERION_CI_FACTOR must be at least 1" if ci_factor < 1
puts format("CPU targets on this runner: roadmap target × %.2f", ci_factor) if ci_factor > 1
device_file = File.join(dir, "frame-device.json")
device = File.exist?(device_file) ? JSON.parse(File.read(device_file)) : nil
software = device.nil? || device["kind"] == "CPU"
measured_on = device ? device["device"] : "no Vulkan device"
measured_on += " (software: reported, not held to the GPU target)" if software
puts "frame times measured on #{measured_on}"
failed = TARGETS.merge(FRAME_TARGETS).map do |name, (max_ms, source)|
  frame = FRAME_TARGETS.key?(name)
  file = File.join(dir, name, "new", "estimates.json")
  unless File.exist?(file)
    puts format("%-40s MISSING (no %s)", name, file)
    next !(frame && software)
  end
  mean_ms = JSON.parse(File.read(file)).dig("mean", "point_estimate") / 1e6
  limit_ms = frame ? max_ms : max_ms * ci_factor
  ok = mean_ms <= limit_ms
  verdict = if mean_ms <= max_ms then "OK"
            elsif ok then format("OVER TARGET (within the CI limit of %.1f ms)", limit_ms)
            elsif frame && software then "REPORTED (software renderer)"
            else "MISSED"
            end
  puts format("%-40s %8.1f ms  (target ≤ %.1f ms, %s) %s", name, mean_ms, max_ms, source, verdict)
  !ok && !(frame && software)
end
abort "criterion targets missed" if failed.any?
