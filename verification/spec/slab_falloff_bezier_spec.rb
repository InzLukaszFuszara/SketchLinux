# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe "[MATH-4.1] [MATH-4.2] section slab membership" do
  it "selects a band of 17.5–22.5 mm on the floor plan with a Right-plane slab" do
    inside = (0..49).select { |x| Oracle::Slab.contains?([20, 0, 0], [-100, 0, -100], 5, true, [x, 0, 0]) }
    expect(inside).to eq([18, 19, 20, 21, 22])
  end

  it "agrees with native on random points away from the boundary" do
    native!
    property_of { [Array.new(3) { range(-50, 50) }, Array.new(3) { range(-200, 200) }, range(1, 20), boolean] }
      .check(2_000) do |point, pov, depth, centred|
      next if Oracle::Pov.degenerate?(pov)

      d = Oracle::Vec.dot(Oracle::Plane.normal(pov), point.map(&:to_r))
      edges = centred ? [depth/2r, -depth/2r] : [0, depth]
      next if edges.any? { |e| (d - e).abs < BigDecimal("1e-6") }

      expect(SketchLinux::Native::Slab.contains?([0.0, 0, 0], pov.map(&:to_f), depth.to_f, centred, point.map(&:to_f)))
        .to eq(Oracle::Slab.contains?([0, 0, 0], pov, depth, centred, point))
    end
  end
end

FALLOFF_PROFILES = %w[smoothstep cosine gaussian linear constant].freeze

RSpec.describe "[MATH-8.1] falloff weight" do
  it "is 1 inside r_in, 0 beyond r_out, monotone in between" do
    FALLOFF_PROFILES.each do |p|
      weights = (0..80).map { |i| Oracle::Falloff.weight(p, Rational(i, 10), 2, 6) }
      expect(weights.first(21)).to all(eq(1))
      expect(weights.last(19)).to all(eq(0))
      weights.each_cons(2) { |a, b| expect(a).to be >= b }
    end
  end

  it "matches native" do
    native!
    FALLOFF_PROFILES.each do |p|
      property_of { range(0, 8_000) / 1000.0 }.check(300) do |d|
        expect((SketchLinux::Native::Falloff.weight(p, d, 2.0, 6.0) - Oracle::Falloff.weight(p, d, 2, 6)).abs)
          .to be <= 1e-12
      end
    end
  end
end

RSpec.describe "[MATH-8.3] soft-selection ring on the section plane" do
  floor = Oracle::Plane.frame_from_angles([0, 0, 0])

  it "is the circle where the plane cuts the sphere, about the centre's foot on the plane" do
    centre, rho = Oracle::Falloff.ring_in_plane([20, 0, 50], floor, [1, 1, 1], 5, [0, 0, 47])
    expect(centre).to eq([20, 0, 47])
    expect(rho).to eq(4)
  end

  it "is missing where the plane does not cut the ellipsoid" do
    expect(Oracle::Falloff.ring_in_plane([0, 0, 0], floor, [1, 1, 1], 10, [0, 0, 10])).to be_nil
    expect(Oracle::Falloff.ring_in_plane([0, 0, 0], floor, [1, 1, 2], 10, [0, 0, 19])).not_to be_nil
  end

  it "keeps every point of the ring at soft distance r (metamorphic)" do
    property_of { [range(1, 40), range(-60, 60), Array.new(3) { range(1, 4) }] }.check(200) do |r, h, radii|
      ring = Oracle::Falloff.ring_in_plane([0, 0, 0], floor, radii, r, [0, 0, h])
      next if ring.nil?

      c, rho = ring
      point = Oracle::Vec.add(c, [rho * radii[0], 0, 0])
      d = Oracle::Falloff.soft_distance_in([0, 0, 0], floor, radii, point)
      expect((d - r).abs).to be < BigDecimal("1e-25")
    end
  end

  it "matches native" do
    native!
    property_of { [range(1, 40), range(-60, 60), Array.new(3) { range(1, 4) }] }.check(300) do |r, h, radii|
      oracle = Oracle::Falloff.ring_in_plane([1, -2, 3], Oracle::Plane.frame([0, 0, 100]), radii, r, [5, 5, h])
      native = SketchLinux::Native::Falloff.ring_in_plane([1.0, -2.0, 3.0], [0.0, 0.0, 100.0],
                                                          radii.map(&:to_f), r.to_f, [5.0, 5.0, h.to_f])
      if oracle.nil? || (oracle[1]**2) < BigDecimal("1e-9")
        expect(native.nil? || native[1] < 1e-4).to be(true)
      else
        native[0].zip(oracle[0]) { |a, b| expect((a - b).abs).to be <= 1e-9 }
        expect((native[1] - oracle[1]).abs).to be <= 1e-9
      end
    end
  end
end

RSpec.describe "[MATH-8.2] soft-selection distance in the POV frame" do
  it "is Euclidean with unit radii and scales each frame axis by its radius" do
    expect(Oracle::Falloff.soft_distance([1, 2, 3], [0, 0, 0], [1, 1, 1], [4, 6, 3])).to eq(5)
    expect(Oracle::Falloff.soft_distance([0, 0, 0], [0, 0, 0], [2, 4, 8], [6, 16, 0])).to eq(5)
  end

  it "measures along a plane's axes given by its angles (the active plane's frame)" do
    front = Oracle::Plane.frame_from_angles([90, 0, 0]) # U = X, W = Z, N = -Y
    d = Oracle::Falloff.soft_distance_in([0, 0, 0], front, [1, 1, 2], [0, -6, 0])
    expect((d - 3).abs).to be < BigDecimal("1e-40")
    floor = Oracle::Plane.frame_from_angles([0, 0, 0])
    expect(Oracle::Falloff.soft_distance_in([1, 2, 3], floor, [1, 1, 1], [4, 6, 3])).to eq(5)
  end

  it "is the world distance of the point rotated into the frame (metamorphic)" do
    property_of { [Array.new(3) { range(-200, 200) }, Array.new(3) { range(-30, 30) }, Array.new(3) { range(1, 5) }] }
      .check(200) do |pov, local, radii|
      next if Oracle::Pov.degenerate?(pov)

      f = Oracle::Plane.frame(pov)
      world = %w[u w n].each_with_index.map { |k, i| Oracle::Vec.scale(f[k], local[i]) }.reduce { |a, b| Oracle::Vec.add(a, b) }
      expected = Oracle::Vec.sqrt(local.zip(radii).sum { |c, a| Rational(c, a)**2 })
      expect((Oracle::Falloff.soft_distance([0, 0, 0], pov, radii, world) - expected).abs).to be < BigDecimal("1e-40")
    end
  end

  it "matches native" do
    native!
    property_of do
      [Array.new(3) { range(-200, 200) }, Array.new(3) { range(-50, 50) }, Array.new(3) { Rational(range(1, 40), 10) }]
    end
      .check(500) do |pov, point, radii|
      next if Oracle::Pov.degenerate?(pov)

      native = SketchLinux::Native::Falloff.soft_distance(
        [1.0, -2.0, 3.0], pov.map(&:to_f), radii.map(&:to_f), point.map(&:to_f)
      )
      expect((native - Oracle::Falloff.soft_distance([1, -2, 3], pov, radii, point)).abs).to be <= 1e-9
    end
  end
end

RSpec.describe "[MATH-5.1] [MATH-6.3] Bézier split and chordal bound" do
  it "split reproduces the curve exactly (Rational)" do
    property_of { [Array.new(4) { [range(-100, 100), range(-100, 100)] }, range(1, 99), range(0, 100)] }
      .check(300) do |pts, ti, si|
      t = Rational(ti, 100)
      s = Rational(si, 100)
      left, right = Oracle::Bezier.split(pts, t)
      expect(Oracle::Bezier.eval(left, s)).to eq(Oracle::Bezier.eval(pts, s * t))
      expect(Oracle::Bezier.eval(right, s)).to eq(Oracle::Bezier.eval(pts, t + s * (1 - t)))
    end
  end

  it "chordal segment count matches native" do
    native!
    property_of { Array.new(4) { [range(-100, 100), range(-100, 100)] } }.check(1_000) do |pts|
      expect(SketchLinux::Native::Bezier.chordal_segments(pts.map { _1.map(&:to_f) }, 0.05))
        .to eq(Oracle::Bezier.chordal_segments(pts, Rational(5, 100)))
    end
  end

  it "evaluation matches native" do
    native!
    property_of { [Array.new(4) { [range(-100, 100), range(-100, 100)] }, range(0, 1000)] }.check(1_000) do |pts, ti|
      expect_close(SketchLinux::Native::Bezier.eval(pts.map { _1.map(&:to_f) }, ti / 1000.0),
                   Oracle::Bezier.eval(pts, Rational(ti, 1000)), BigDecimal("1e-9"))
    end
  end
end
