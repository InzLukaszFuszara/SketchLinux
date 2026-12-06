# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Checks criterion results against the performance targets of the roadmap (ROADMAP §6.3).
# Reads target/criterion/<group>/<function>/new/estimates.json and compares the mean.
# A missing result fails too, so a renamed benchmark cannot silently drop its target.
# Usage: ruby scripts/check-criterion.rb [criterion directory]
require "json"

# "group/function" => [maximum mean in milliseconds, where the target comes from]
TARGETS = {
  "rubber band over 1 M faces/window" => [100.0, "M2.9: rubber band over 1 M faces"],
  "rubber band over 1 M faces/crossing" => [100.0, "M2.9: rubber band over 1 M faces"],
  "slab over 1 M vertices/window" => [100.0, "M3.5: section slab over 1 M vertices"],
  "slab over 1 M vertices/crossing" => [100.0, "M3.5: section slab over 1 M vertices"]
}.freeze

dir = ARGV[0] || File.expand_path("../target/criterion", __dir__)
failed = TARGETS.map do |name, (max_ms, source)|
  file = File.join(dir, name, "new", "estimates.json")
  unless File.exist?(file)
    puts format("%-40s MISSING (no %s)", name, file)
    next true
  end
  mean_ms = JSON.parse(File.read(file)).dig("mean", "point_estimate") / 1e6
  ok = mean_ms <= max_ms
  puts format("%-40s %8.1f ms  (target ≤ %.0f ms, %s) %s", name, mean_ms, max_ms, source, ok ? "OK" : "MISSED")
  !ok
end
abort "criterion targets missed" if failed.any?
