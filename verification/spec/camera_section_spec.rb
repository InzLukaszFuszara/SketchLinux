# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

def same_rotation?(a, b, tol)
  (Oracle::Quaternion.dot(a.map { Oracle::Vec.big(_1) }, b.map { Oracle::Vec.big(_1) }).abs - 1).abs <= tol
end

RSpec.describe "[MATH-14.1] arcball sphere point" do
  it "is the centre of the sphere at the viewport centre and 45° at the sheet boundary" do
    expect(Oracle::Camera.sphere_point(400, 300, 800, 600, Rational(9, 10))).to eq([0, 0, 1])
    r = Rational(9, 10)
    p = Oracle::Camera.sphere_point(400 + 300 * r / Oracle::Vec.big(Oracle::Vec.sqrt(2)), 300, 800, 600, r)
    expect((p[0] - p[2]).abs).to be <= BigDecimal("1e-40")
  end

  it "matches native everywhere, including the hyperbolic sheet" do
    native!
    property_of { [range(0, 1200), range(0, 900)] }.check(2_000) do |x, y|
      expect_close(SketchLinux::Native::Camera.sphere_point(x.to_f, y.to_f, 1200.0, 900.0, 0.9),
                   Oracle::Camera.sphere_point(x, y, 1200, 900, Rational(9, 10)), BigDecimal("1e-12"))
    end
  end
end

RSpec.describe "[MATH-14.2] [MATH-14.3] drag quaternion and orientation update" do
  it "rotates p0 onto p1 by exactly their angle" do
    p0 = [0, 0, 1]
    p1 = Oracle::Vec.normalize([1, 0, 1])
    q = Oracle::Camera.drag_quaternion(p0, p1)
    angle = 2 * BigMath.atan(Oracle::Vec.length(q[1..]) / q[0], 50)
    expect((angle - BigMath.PI(50) / 4).abs).to be <= BigDecimal("1e-40")
  end

  it "matches native for random drags" do
    native!
    q_press = Oracle::Camera.standard("Iso")
    property_of { Array.new(4) { range(0, 800) } }.check(1_000) do |a, b, c, d|
      p0 = Oracle::Camera.sphere_point(a, b % 600, 800, 600, Rational(9, 10))
      p1 = Oracle::Camera.sphere_point(c, d % 600, 800, 600, Rational(9, 10))
      expected = Oracle::Camera.orientation_after_drag(q_press, p0, p1)
      actual = SketchLinux::Native::Camera.orientation_after_drag(q_press.map(&:to_f), p0.map(&:to_f), p1.map(&:to_f))
      expect(same_rotation?(actual, expected, BigDecimal("1e-12"))).to be(true)
      expect(same_rotation?(SketchLinux::Native::Camera.drag_quaternion(p0.map(&:to_f), p1.map(&:to_f)),
                            Oracle::Camera.drag_quaternion(p0, p1), BigDecimal("1e-12"))).to be(true)
    end
  end
end

RSpec.describe "[MATH-14.4] slerp" do
  it "is halfway in angle between Front and Top" do
    f = Oracle::Camera.standard("Front")
    t = Oracle::Camera.standard("Top")
    m = Oracle::Camera.slerp(f, t, Rational(1, 2))
    expect((Oracle::Quaternion.dot(f, m) - Oracle::Quaternion.dot(m, t)).abs).to be <= BigDecimal("1e-40")
  end

  it "matches native for random pairs of standard views and t" do
    native!
    names = Oracle::Camera::STANDARD.keys
    property_of { [choose(*names), choose(*names), range(0, 1000)] }.check(500) do |a, b, ti|
      qa = Oracle::Camera.standard(a)
      qb = Oracle::Camera.standard(b)
      expected = Oracle::Camera.slerp(qa, qb, Rational(ti, 1000))
      actual = SketchLinux::Native::Camera.slerp(qa.map(&:to_f), qb.map(&:to_f), ti / 1000.0)
      expect(same_rotation?(actual, expected, BigDecimal("1e-10"))).to be(true)
    end
  end
end

RSpec.describe "[MATH-15.1] [MATH-15.2] section outline and clip distances" do
  # A 63-sided prism, radius 20: every horizontal cut is a regular 63-gon.
  let(:prism) do
    n = 63
    pts = (0..1).flat_map do |ring|
      (0...n).map do |j|
        a = 2 * Math::PI * j / n
        [20 * Math.cos(a), 20 * Math.sin(a), 10.0 * ring]
      end
    end
    tris = (0...n).flat_map do |j|
      a = j
      b = (j + 1) % n
      [[a, b, b + n], [a, b + n, a + n]]
    end
    [pts, tris]
  end

  it "has the perimeter of a regular 63-gon (closed form) and matches native" do
    native!
    pts, tris = prism
    exact = 2 * 63 * 20 * Math.sin(Math::PI / 63)
    oracle = Oracle::Section.total_length(pts, tris, [0, 0, 1], 4.25)
    expect((oracle - exact).abs).to be <= 1e-9
    native = SketchLinux::Native::Section.plane_section(pts, tris, [0.0, 0.0, 1.0], 4.25)
    expect(native.size).to eq(1)
    length = native.first.each_cons(2).sum { |a, b| Math.sqrt(a.zip(b).sum { |x, y| (x - y)**2 }) }
    expect((length - oracle).abs).to be <= 1e-9
  end

  it "clip distances match native and are negative exactly outside the slab" do
    native!
    property_of { [Array.new(3) { range(-50, 50) }, range(1, 20), boolean] }.check(1_000) do |point, depth, centred|
      expected = Oracle::Section.clip_distances([0, 0, 0], [0, 0, 100], depth, centred, point)
      actual = SketchLinux::Native::Section.clip_distances(
        [0.0, 0, 0], [0.0, 0, 100], depth.to_f, centred, point.map(&:to_f)
      )
      expect_close(actual, expected, BigDecimal("1e-9"))
      inside = Oracle::Slab.contains?([0, 0, 0], [0, 0, 100], depth, centred, point)
      expect(expected.min >= 0).to eq(inside)
    end
  end
end

RSpec.describe "[MATH-15.3] a series of section planes through the model" do
  it "keeps step with the plane and its slabs span the model, the ends included" do
    t = Oracle::Section.series_offsets(-50, 50, 4)
    expect(t.size).to eq(25)
    expect([t.first, t.last]).to eq([-48, 48])
    expect(Oracle::Section.series_offsets(-8, 8, 4)).to eq([-8, -4, 0, 4, 8])
    expect(Oracle::Section.series_offsets(1, 3, 4)).to eq([0, 4])
    expect(Oracle::Section.series_offsets(-6, 2, 4)).to eq([-4, 0])
    expect(Oracle::Section.series_offsets(2, 2, 4)).to eq([4])
  end

  it "covers the span with slabs one depth apart, each of them reaching into it (metamorphic)" do
    property_of { [range(-300, 300), range(0, 300), range(1, 40)] }.check(300) do |lo, span, d|
      hi = lo + span
      t = Oracle::Section.series_offsets(lo, hi, d)
      expect(t).not_to be_empty
      t.each_cons(2) { |a, b| expect(b - a).to eq(d) }
      expect(t).to all(satisfy { |x| (x / d).denominator == 1 })
      expect(t.first - Rational(d, 2)).to be <= lo
      expect(t.last + Rational(d, 2)).to be >= hi
      next if span.zero?

      expect(t).to all(satisfy { |x| x - Rational(d, 2) < hi && x + Rational(d, 2) > lo })
    end
  end

  it "matches native" do
    native!
    property_of { [range(-300, 300), range(0, 300), Rational(range(5, 400), 10)] }.check(300) do |lo, span, d|
      oracle = Oracle::Section.series_offsets(lo, lo + span, d)
      native = SketchLinux::Native::Section.series_offsets(lo.to_f, (lo + span).to_f, d.to_f)
      expect(native.size).to eq(oracle.size)
      native.zip(oracle) { |a, b| expect((a - b).abs).to be <= 1e-9 }
    end
    expect(SketchLinux::Native::Section.series_offsets(0.0, 1e6, 1.0)).to be_nil
  end
end

RSpec.describe "[MATH-15.4] where an edge crosses a cutting plane" do
  it "lies on the level, on the edge, the same from either end" do
    property_of { [Array.new(3) { range(-50, 50) }, Array.new(3) { range(-50, 50) }] + Array.new(3) { range(-20, 20) } }
      .check(500) do |a, b, fa, fb, level|
      x = Oracle::Section.level_crossing(a, b, fa, fb, level)
      lo, hi = [fa, fb].minmax
      next expect(lo < level && level < hi).to be(false) if x.nil?

      # f is linear along the edge: at x it takes the level exactly.
      t = (level - fa).to_r / (fb - fa)
      expect(fa + (t * (fb - fa))).to eq(level)
      expect(x).to eq(a.zip(b).map { |p, q| p + (t * (q - p)) })
      expect(Oracle::Section.level_crossing(b, a, fb, fa, level)).to eq(x)
    end
  end

  it "matches native" do
    native!
    property_of { [Array.new(3) { range(-50, 50) }, Array.new(3) { range(-50, 50) }] + Array.new(3) { range(-19, 19) } }
      .check(500) do |a, b, fa, fb, level|
      oracle = Oracle::Section.level_crossing(a, b, fa, fb, level + Rational(1, 2))
      native = SketchLinux::Native::Section.level_crossing(a.map(&:to_f), b.map(&:to_f), fa.to_f, fb.to_f, level + 0.5)
      next expect(native).to be_nil if oracle.nil?

      native.zip(oracle) { |n, o| expect((n - o).abs).to be <= 1e-9 }
    end
  end
end

RSpec.describe "[MATH-4.2] an element crosses a slab when some part of it lies inside" do
  it "counts a box that spans a thin slab though none of its corners lie in it" do
    corners = [[0, 0, 0], [10, 0, 0], [0, 10, 10], [10, 10, 10]]
    expect(Oracle::Slab.reached_by?([0, 0, 5], [0, 0, 0], 4, true, corners)).to be(true)
    expect(corners.map { Oracle::Slab.contains?([0, 0, 5], [0, 0, 0], 4, true, _1) }).to all(be(false))
    expect(Oracle::Slab.reached_by?([0, 0, 50], [0, 0, 0], 4, true, corners)).to be(false)
  end

  it "matches native away from the slab's faces" do
    native!
    property_of { [Array.new(rand(1..4)) { Array.new(3) { range(-50, 50) } }, range(1, 20), boolean] }
      .check(1_000) do |points, depth, centred|
      faces = centred ? [Rational(-depth, 2), Rational(depth, 2)] : [0, depth]
      next if points.any? { |p| faces.any? { |f| (p[2] - f).abs < BigDecimal("1e-6") } }

      native = SketchLinux::Native::Slab.reached_by?([0.0, 0, 0], [0.0, 0, 0], depth.to_f, centred,
                                                     points.map { _1.map(&:to_f) })
      expect(native).to eq(Oracle::Slab.reached_by?([0, 0, 0], [0, 0, 0], depth, centred, points))
    end
  end
end
