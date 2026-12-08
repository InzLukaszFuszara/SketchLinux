# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Pure Ruby vs SketchLinux::Native (ROADMAP §6.3). Targets: ≥ 20× for Bézier sampling,
# ≥ 10× for mesh analysis (section outline). Writes artifacts/benchmarks.json;
# BENCH_STRICT=1 fails when a target is missed.
require "benchmark/ips"
require "fileutils"
require "json"
require "sketchlinux"

abort "native extension not built (bundle exec rake native)" unless SketchLinux::Native.available?

rng = Random.new(20_261_205)
CURVES = Array.new(1000) { Array.new(4) { [rng.rand(-100.0..100.0), rng.rand(-100.0..100.0)] } }
EPS = 0.01

# Pure Ruby: the same chordal-bound sampling written idiomatically in Ruby.
def ruby_sample_many(curves, eps)
  out = []
  curves.each do |(a, b, c, d)|
    m = 6 * [Math.hypot(a[0] - 2 * b[0] + c[0], a[1] - 2 * b[1] + c[1]),
             Math.hypot(b[0] - 2 * c[0] + d[0], b[1] - 2 * c[1] + d[1])].max
    n = m.zero? ? 1 : [Math.sqrt(m / (8 * eps)).ceil, 1].max
    (0..n).each do |i|
      t = i.to_f / n
      u = 1 - t
      w = [u * u * u, 3 * t * u * u, 3 * t * t * u, t * t * t]
      out << [w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0],
              w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]
    end
  end
  out
end

# Cylinder: 63 columns × 51 rows, as in the BDD scenarios.
COLS = 63
ROWS = 51
POS = (0...ROWS).flat_map do |i|
  (0...COLS).map do |j|
    a = 2 * Math::PI * j / COLS
    [20 * Math.cos(a), 20 * Math.sin(a), 2.0 * i]
  end
end
TRIS = (0...(ROWS - 1)).flat_map do |i|
  (0...COLS).flat_map do |j|
    a = i * COLS + j
    b = i * COLS + (j + 1) % COLS
    [[a, b, b + COLS], [a, b + COLS, a + COLS]]
  end
end
POS_PACKED = POS.flatten.pack("E*")
TRIS_PACKED = TRIS.flatten.pack("L<*")

def ruby_section_length(pos, tris, z)
  tris.sum do |t|
    cut = [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].reject { |a, b| (pos[a][2] >= z) == (pos[b][2] >= z) }
    next 0.0 unless cut.size == 2

    p, q = cut.map do |a, b|
      f = (pos[a][2] - z) / (pos[a][2] - pos[b][2])
      [0, 1].map { |k| pos[a][k] + (pos[b][k] - pos[a][k]) * f }
    end
    Math.hypot(p[0] - q[0], p[1] - q[1])
  end
end

# Same results first (benchmarks are meaningless otherwise).
ruby_points = ruby_sample_many(CURVES, EPS).flatten
native_points = SketchLinux::Native::Bezier.sample_many_packed(CURVES, EPS).unpack("E*")
raise "sampling differs" unless ruby_points.size == native_points.size &&
                                ruby_points.zip(native_points).all? { |a, b| (a - b).abs < 1e-9 }

ruby_len = ruby_section_length(POS, TRIS, 51.0)
native_len = SketchLinux::Native::Section.total_length_packed(POS_PACKED, TRIS_PACKED, [0.0, 0.0, 1.0], 51.0)
raise "section differs: #{ruby_len} vs #{native_len}" unless (ruby_len - native_len).abs < 1e-9

time = ENV.fetch("BENCH_TIME", "2").to_f
report = {}
[
  ["bezier_sampling", 20.0, -> { ruby_sample_many(CURVES, EPS) },
   -> { SketchLinux::Native::Bezier.sample_many_packed(CURVES, EPS) }],
  ["section_outline", 10.0, -> { ruby_section_length(POS, TRIS, 51.0) },
   -> { SketchLinux::Native::Section.total_length_packed(POS_PACKED, TRIS_PACKED, [0.0, 0.0, 1.0], 51.0) }]
].each do |name, target, ruby, native|
  results = Benchmark.ips(quiet: true) do |x|
    x.config(time: time, warmup: 0.5)
    x.report("ruby") { ruby.call }
    x.report("native") { native.call }
  end
  ips = results.entries.to_h { [_1.label, _1.ips] }
  ratio = ips["native"] / ips["ruby"]
  report[name] = { ruby_ips: ips["ruby"].round(2), native_ips: ips["native"].round(2),
                   speed_up: ratio.round(1), target: target, met: ratio >= target }
  puts format("%-16s ruby %9.1f/s  native %9.1f/s  ×%6.1f  (target ×%d) %s",
              name, ips["ruby"], ips["native"], ratio, target, ratio >= target ? "OK" : "MISSED")
end

FileUtils.mkdir_p("artifacts")
File.write("artifacts/benchmarks.json", JSON.pretty_generate(report))
abort "benchmark targets missed" if ENV["BENCH_STRICT"] == "1" && report.values.any? { !_1[:met] }
