# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Compares cargo-mutants survivors with .cargo/mutants-baseline.txt (ROADMAP §6.2).
# Fails on any survivor that is not listed; reports listed mutants that are now caught so the
# baseline can shrink. Line and column numbers are ignored so that edits do not break the list.
# A shard of the run (some files only) is checked against the baseline entries of its files:
# the files mutated are those named in the outcome lists next to missed.txt.
# Usage: ruby scripts/check-mutants.rb [mutants.out/missed.txt] [baseline]
require "set"
Encoding.default_external = Encoding::UTF_8
missed_file = ARGV[0] || "mutants.out/missed.txt"
baseline_file = ARGV[1] || File.expand_path("../.cargo/mutants-baseline.txt", __dir__)

normalise = ->(line) { line.sub(/ in \d+(\.\d+)?m?s build.*$/, "").sub(/:\d+:\d+:/, ":").strip }
count = ->(lines) { lines.each_with_object(Hash.new(0)) { |l, h| h[l] += 1 } }

missed = count.call(File.readlines(missed_file, chomp: true).reject(&:empty?).map(&normalise))
baseline = count.call(File.readlines(baseline_file, chomp: true)
                          .map { normalise.call(_1.sub(/\s+#.*$/, "")) }
                          .reject { _1.empty? || _1.start_with?("#") })

new = missed.filter_map { |m, n| [m, n - baseline[m]] if n > baseline[m] }
outcomes = %w[missed caught timeout unviable].map { File.join(File.dirname(missed_file), "#{_1}.txt") }
tested = outcomes.select { File.exist?(_1) }.flat_map { File.readlines(_1, chomp: true) }
                 .filter_map { _1[/\A[^:]+/] unless _1.empty? }.to_set
baseline.select! { |m, _| tested.include?(m[/\A[^:]+/]) } unless tested.empty?

gone = baseline.filter_map { |m, n| [m, n - missed[m]] if n > missed[m] }

gone.each { |m, n| puts "now caught (remove from baseline): #{m}#{n > 1 ? " ×#{n}" : ''}" }
if new.empty?
  puts "mutants: no new survivors (#{missed.values.sum} known, baseline #{baseline.values.sum})"
else
  new.each { |m, n| puts "NEW SURVIVOR: #{m}#{n > 1 ? " ×#{n}" : ''}" }
  abort "#{new.sum { _2 }} new surviving mutant(s): add tests (or justify them in the baseline)"
end
