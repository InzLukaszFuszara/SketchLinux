# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Every formula ID implemented in Rust (`[MATH-x.y]` in crates/**/*.rs) must be covered by an
# oracle spec. IDs that exist only in ROADMAP.md are reported as planned.
root = File.expand_path("..", __dir__)
ids = lambda do |glob|
  Dir[File.join(root, glob)].flat_map { File.read(_1, encoding: "UTF-8").scan(/\[MATH-[\d.]+\]/) }.uniq.sort
end

implemented = ids.call("crates/**/*.rs")
covered = ids.call("verification/spec/**/*_spec.rb")
planned = ids.call("ROADMAP.md").select { _1.include?(".") } - implemented

missing = implemented - covered
puts "Formula coverage: #{(implemented & covered).size}/#{implemented.size} implemented formulas verified"
puts "Planned (not implemented yet): #{planned.join(" ")}" unless planned.empty?
abort "Implemented but not verified: #{missing.join(" ")}" unless missing.empty?
