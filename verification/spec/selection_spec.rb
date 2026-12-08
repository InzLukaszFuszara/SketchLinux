# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Selection operators and region picks (ROADMAP §3.4), checked against the program through the
# Ruby API (the selection lives in the GPL document crate, so there is no native binding).
require "spec_helper"
require "sketchlinux"

PROGRAM = File.expand_path("../../target/debug/sketchlinux", __dir__)

module ProgramHelpers
  def program!
    skip "program not built (cargo build -p sketch-app)" unless File.executable?(PROGRAM)
    SketchLinux.connect(command: [PROGRAM]) unless SketchLinux.client
    SketchLinux.reset!
    SketchLinux.active_document
  end
end

RSpec.configure { |c| c.include ProgramHelpers }

# Independent window/crossing test of screen polygons — written from [MATH-4.3].
module RegionOracle
  module_function

  def inside?(pt, poly)
    x, y = pt
    inside = false
    poly.each_with_index do |(x1, y1), i|
      x2, y2 = poly[i - 1]
      inside = !inside if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1
    end
    inside
  end

  def orient(a, b, c) = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])

  def cross?(a, b, c, d)
    (orient(a, b, c) * orient(a, b, d)).negative? && (orient(c, d, a) * orient(c, d, b)).negative?
  end

  def edges(poly) = poly.each_index.map { |i| [poly[i], poly[(i + 1) % poly.size]] }

  # Window: every vertex inside the rectangle.
  def window?(faces, rect) = faces.flatten(1).all? { |p| inside?(p, rect) }

  # Crossing: a vertex inside, an edge crossing the rectangle's boundary, or the rectangle
  # inside a face.
  def crossing?(faces, rect)
    faces.any? do |f|
      f.any? { |p| inside?(p, rect) } ||
        edges(f).any? { |a, b| edges(rect).any? { |c, d| cross?(a, b, c, d) } } ||
        inside?(rect[0], f)
    end
  end
end

RSpec.describe "[MATH-4.4] selection operators" do
  it "agree with set algebra for random selections and picks of bodies" do
    doc = program!
    bodies = (0...12).map { |i| doc.add_box(min: [i * 10, 0, 0], size: [5, 5, 5]).ref }
    ops = { replace: ->(_s, p) { p }, add: ->(s, p) { s | p }, subtract: ->(s, p) { s - p },
            toggle: ->(s, p) { s ^ p }, intersect: ->(s, p) { s & p } }
    rng = Random.new(Integer(ENV.fetch("RANTLY_SEED", "20261205")))
    40.times do
      s = bodies.select { rng.rand < 0.5 }.to_set
      p = bodies.select { rng.rand < 0.5 }.to_set
      op = ops.keys.sample(random: rng)
      doc.selection.pick(s.to_a, operator: :replace)
      doc.selection.pick(p.to_a, operator: op)
      expect(doc.selection.items.to_set).to eq(ops[op].call(s, p)), "#{op}: #{s.size} / #{p.size}"
    end
  end
end

RSpec.describe "[MATH-4.3] window and crossing regions" do
  it "agree with the oracle for random rubber bands over boxes" do
    doc = program!
    boxes = [[[0, 0, 0], [20, 10, 8]], [[30, 5, 0], [10, 25, 12]], [[-25, -20, 0], [15, 15, 15]]]
    refs = boxes.map { |min, size| doc.add_box(min: min, size: size).ref }
    doc.camera.set_view("Iso")
    doc.camera.zoom(0.4)
    doc.selection.filter = [:body]
    screen = boxes.map do |(min, size)|
      c = ->(i, j, k) { doc.camera.project([min[0] + i * size[0], min[1] + j * size[1], min[2] + k * size[2]]) }
      [[[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
       [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]], [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]],
       [[0, 0, 0], [0, 1, 0], [0, 1, 1], [0, 0, 1]], [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]]
        .map { |face| face.map { |ijk| c.call(*ijk) } }
    end
    rng = Random.new(Integer(ENV.fetch("RANTLY_SEED", "20261205")))
    60.times do
      a = [rng.rand(800.0), rng.rand(600.0)]
      b = [rng.rand(800.0), rng.rand(600.0)]
      rect = [a, [b[0], a[1]], b, [a[0], b[1]]]
      left_to_right = b[0] >= a[0]
      expected = refs.zip(screen).select do |_, faces|
        left_to_right ? RegionOracle.window?(faces, rect) : RegionOracle.crossing?(faces, rect)
      end.map(&:first)
      doc.selection.region(rect: [a, b])
      expect(doc.selection.items).to match_array(expected), "rect #{a} → #{b}"
    end
  end
end
