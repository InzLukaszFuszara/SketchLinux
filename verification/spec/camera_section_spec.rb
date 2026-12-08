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
