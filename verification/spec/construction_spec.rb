# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Construction planes (ROADMAP §7 M3.4) and the plane gizmo (§7 M3.3): every construction gives
# the hand-derived normal, matches the native kernel on random inputs, and its canonical POV
# ([MATH-13.1]) gives the same normal back.
require "spec_helper"

CONSTRUCTION_TOL = BigDecimal("1e-12")
HALF_SQRT2 = BigMath.sqrt(BigDecimal(2), 50) / 2

# Normal of the canonical POV of a constructed plane: the round trip of [MATH-13.1].
def construction_round_trip(normal) = Oracle::Plane.normal(Oracle::Pov.canonical(normal))

RSpec.describe "[MATH-2.4] plane through three points" do
  it "gives the hand-derived normal" do
    r = Oracle::Construction.three_points([0, 0, 0], [1000, 0, 0], [1000, 1000, 1000])
    expect_close(r["normal"], [0, -HALF_SQRT2, HALF_SQRT2], BigDecimal("1e-40"))
    expect(r["origin"]).to eq([0, 0, 0])
  end

  it "refuses collinear points" do
    expect { Oracle::Construction.three_points([0, 0, 0], [1, 0, 0], [2, 0, 0]) }.to raise_error(ArgumentError)
    native!
    expect { SketchLinux::Native::Construction.three_points([0, 0, 0], [1, 0, 0], [2, 0, 0]) }
      .to raise_error(ArgumentError, /one line/)
  end

  it "matches native and round-trips the canonical POV" do
    native!
    property_of { Array.new(9) { range(-1000, 1000) + rand.round(2) } }.check(500) do |v|
      a, b, c = v.each_slice(3).to_a
      n = Oracle::Vec.cross(Oracle::Vec.sub(b, a), Oracle::Vec.sub(c, a))
      next if Oracle::Vec.dot(n, n) < 1e-3

      expected = Oracle::Construction.three_points(a, b, c)
      actual = SketchLinux::Native::Construction.three_points(a, b, c)
      expect_close(actual["normal"], expected["normal"], CONSTRUCTION_TOL)
      expect_close(actual["origin"], expected["origin"], CONSTRUCTION_TOL)
      expect_close(construction_round_trip(expected["normal"]), expected["normal"], BigDecimal("1e-30"))
      expect_close(Oracle::Plane.normal(actual["pov"]), expected["normal"], BigDecimal("1e-9"))
    end
  end
end

RSpec.describe "[MATH-2.5] plane tangent to a face" do
  it "takes the face normal and passes through the point" do
    r = Oracle::Construction.tangent([0, 0, 3], [200, 300, 1000])
    expect(r["normal"]).to eq([0, 0, 1])
    expect(r["origin"]).to eq([200, 300, 1000])
  end

  it "matches native" do
    native!
    property_of { Array.new(6) { range(-1000, 1000) + rand.round(2) } }.check(300) do |v|
      n, p = v.each_slice(3).to_a
      next if Oracle::Vec.dot(n, n) < 1e-3

      expected = Oracle::Construction.tangent(n, p)
      actual = SketchLinux::Native::Construction.tangent(n, p)
      expect_close(actual["normal"], expected["normal"], CONSTRUCTION_TOL)
      expect_close(construction_round_trip(expected["normal"]), expected["normal"], BigDecimal("1e-30"))
    end
  end
end

RSpec.describe "[MATH-2.6] plane at an angle to an edge" do
  it "turns the face normal about the edge (right hand)" do
    m = ->(deg) { Oracle::Construction.angle_to_edge([0, 0, 0], [1000, 0, 0], [0, 0, -1], deg)["normal"] }
    expect_close(m.call(0), [0, 0, -1], BigDecimal("1e-40"))
    expect_close(m.call(90), [0, 1, 0], BigDecimal("1e-40"))
    expect_close(m.call(30), [0, BigDecimal("0.5"), -BigMath.sqrt(BigDecimal(3), 50) / 2], BigDecimal("1e-40"))
  end

  it "matches native" do
    native!
    property_of { Array.new(9) { range(-1000, 1000) + rand.round(2) } + [range(-360, 360) + rand.round(3)] }
      .check(500) do |v|
      a = v[0, 3]
      b = v[3, 3]
      m0 = v[6, 3]
      d = Oracle::Vec.sub(b, a)
      next if Oracle::Vec.dot(d, d) < 1e-3 || Oracle::Vec.dot(m0, m0) < 1e-3

      expected = Oracle::Construction.angle_to_edge(a, b, m0, v[9])
      actual = SketchLinux::Native::Construction.angle_to_edge(a, b, m0, v[9])
      expect_close(actual["normal"], expected["normal"], BigDecimal("1e-10"))
      expect_close(construction_round_trip(expected["normal"]), expected["normal"], BigDecimal("1e-30"))
    end
  end
end

RSpec.describe "[MATH-2.7] mid-plane" do
  it "lies halfway between two points" do
    r = Oracle::Construction.mid_points([0, 0, 0], [0, 0, 3000])
    expect(r["origin"]).to eq([0, 0, 1500])
    expect(r["normal"]).to eq([0, 0, 1])
  end

  it "lies halfway between two parallel faces" do
    r = Oracle::Construction.mid_faces([0, 500, 500], [-1, 0, 0], [1000, 500, 500], [1, 0, 0])
    expect(r["origin"]).to eq([500, 500, 500])
    expect(r["normal"]).to eq([-1, 0, 0])
    expect { Oracle::Construction.mid_faces([0, 0, 0], [0, 0, 1], [0, 0, 1], [1, 0, 0]) }.to raise_error(ArgumentError)
  end

  it "matches native" do
    native!
    property_of { Array.new(9) { range(-1000, 1000) + rand.round(2) } + [range(-1, 1)] }.check(500) do |v|
      a = v[0, 3]
      b = v[3, 3]
      n = v[6, 3]
      d = Oracle::Vec.sub(b, a)
      next if Oracle::Vec.dot(d, d) < 1e-3 || Oracle::Vec.dot(n, n) < 1e-3

      expected = Oracle::Construction.mid_points(a, b)
      actual = SketchLinux::Native::Construction.mid_points(a, b)
      expect_close(actual["origin"], expected["origin"], CONSTRUCTION_TOL)
      expect_close(actual["normal"], expected["normal"], CONSTRUCTION_TOL)
      sign = v[9].zero? ? 1 : v[9]
      expected = Oracle::Construction.mid_faces(a, n, b, n.map { _1 * sign })
      actual = SketchLinux::Native::Construction.mid_faces(a, n, b, n.map { _1 * sign })
      expect_close(actual["origin"], expected["origin"], BigDecimal("1e-9"))
      expect_close(construction_round_trip(expected["normal"]), expected["normal"], BigDecimal("1e-30"))
    end
  end
end

RSpec.describe "[MATH-2.8] offset plane" do
  it "moves the origin along the normal" do
    r = Oracle::Construction.offset([500, 500, 1000], [0, 0, 7], -250)
    expect(r["origin"]).to eq([500, 500, 750])
  end

  it "matches native" do
    native!
    property_of { Array.new(7) { range(-1000, 1000) + rand.round(2) } }.check(300) do |v|
      next if Oracle::Vec.dot(v[3, 3], v[3, 3]) < 1e-3

      expected = Oracle::Construction.offset(v[0, 3], v[3, 3], v[6])
      actual = SketchLinux::Native::Construction.offset(v[0, 3], v[3, 3], v[6])
      expect_close(actual["origin"], expected["origin"], BigDecimal("1e-9"))
    end
  end
end

RSpec.describe "[MATH-3.2] gizmo axis drag" do
  it "finds the point of the axis under a ray that crosses it" do
    # A ray straight down through (250, 0, 0) meets the X axis at t = 250.
    expect(Oracle::Gizmo.axis_parameter([0, 0, 0], [1, 0, 0], [250, 0, 100], [0, 0, -1])).to eq(250)
  end

  it "matches native" do
    native!
    property_of { Array.new(12) { range(-1000, 1000) + rand.round(2) } }.check(500) do |v|
      o, a, ro, rd = v.each_slice(3).to_a
      next if Oracle::Vec.dot(a, a) < 1e-3 || Oracle::Vec.dot(rd, rd) < 1e-3

      expected = Oracle::Gizmo.axis_parameter(o, a, ro, rd)
      actual = SketchLinux::Native::Gizmo.axis_parameter(o, a, ro, rd)
      next if expected.nil? || actual.nil?

      expect((Oracle::Vec.big(actual) - expected).abs).to be <= BigDecimal("1e-6") * [1, expected.abs].max
    end
  end
end

RSpec.describe "[MATH-3.3] gizmo ring drag" do
  it "measures the turn about the ring's axis" do
    # Rays straight down onto the XY ring about Z: from +Y to −X is a quarter turn to the left,
    # and a ray through the same direction twice is no turn.
    press = [[0, 1, 100], [0, 0, -1]]
    expect(Oracle::Gizmo.ring_angle([0, 0, 0], [0, 0, 1], press, [[-1, 0, 100], [0, 0, -1]])).to be_within(1e-12).of(90)
    expect(Oracle::Gizmo.ring_angle([0, 0, 0], [0, 0, 1], press, [[0, 5, 100], [0, 0, -1]])).to be_within(1e-12).of(0)
  end

  it "matches native" do
    native!
    property_of { Array.new(6) { range(-500, 500) + rand.round(2) } }.check(300) do |v|
      p0 = [v[0], v[1], 1000]
      p1 = [v[2], v[3], 1000]
      next if p0[0].abs + p0[1].abs < 1 || p1[0].abs + p1[1].abs < 1

      press = [p0, [v[4] / 1000.0, v[5] / 1000.0, -1]]
      now = [p1, [0, 0, -1]]
      expected = Oracle::Gizmo.ring_angle([0, 0, 0], [0, 0, 1], press, now)
      actual = SketchLinux::Native::Gizmo.ring_angle([0, 0, 0], [0, 0, 1], press, now)
      expect(actual).to be_within(1e-9).of(expected)
    end
  end
end

RSpec.describe "[MATH-3.4] gizmo arrow scale" do
  it "lets the arrow's tip follow the pointer and never turns the selection inside out" do
    expect(Oracle::Gizmo.scale_factor(20, 10)).to eq(BigDecimal("1.5"))
    expect(Oracle::Gizmo.scale_factor(20, -10)).to eq(BigDecimal("0.5"))
    expect(Oracle::Gizmo.scale_factor(20, -40)).to eq(BigDecimal("0.01"))
    expect(Oracle::Gizmo.scale_factor(0, 5)).to be_nil
  end

  it "matches native" do
    native!
    property_of { [range(1, 1000) + rand.round(3), range(-2000, 2000) + rand.round(3)] }.check(300) do |g, d|
      expected = Oracle::Gizmo.scale_factor(g, d)
      actual = SketchLinux::Native::Gizmo.scale_factor(g, d)
      expect((Oracle::Vec.big(actual) - expected).abs).to be <= BigDecimal("1e-12") * expected
    end
  end
end

RSpec.describe "[MATH-14.9] look at plane" do
  it "looks from the camera's side: back axis ±normal, W up, U to the right in front" do
    native!
    property_of do
      [Array.new(3) { range(-300, 300) + rand.round(2) }, Array.new(3) { range(-9, 9) + rand.round(3) }]
    end.check(300) do |pov, back_now|
      next if Oracle::Pov.degenerate?(pov)

      # Within rounding of edge-on, either side is right.
      facing = Oracle::Vec.dot(back_now.map { Oracle::Vec.big(_1) }, Oracle::Plane.frame(pov)["n"])
      next if facing.abs < BigDecimal("1e-6")

      expected = Oracle::Camera.look_at_plane(pov, back_now)
      actual = SketchLinux::Native::Camera.look_at_plane(pov, back_now)
      # q and −q are the same rotation.
      sign = Oracle::Quaternion.dot(expected, actual.map { Oracle::Vec.big(_1) }).negative? ? -1 : 1
      expect_close(actual.map { _1 * sign }, expected, BigDecimal("1e-12"))
    end
  end
end
