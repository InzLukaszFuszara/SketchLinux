# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

# Scale of 100 % (ROADMAP §3.1, issue #21).
RSpec.describe "[MATH-1.3] POV vector with the scale of 100 %" do
  it "matches hand-derived values" do
    expect(Oracle::Pov.vector([0, 0, 0], 2000)).to eq([0, 0, 2000])
    expect(Oracle::Pov.vector([0, 0, 100], 100)).to eq([-100, 0, 100])
    expect(Oracle::Pov.vector([-100, -100, 0], 1000)).to eq([0, -1000, 0])
  end

  it "refuses a scale that is not positive" do
    [0, -1].each { |s| expect { Oracle::Pov.vector([0, 0, 0], s) }.to raise_error(ArgumentError, /positive length/) }
  end

  it "keeps the plane normal for every scale and grows linearly with it (metamorphic)" do
    property_of { [Array.new(3) { range(-500, 500) }, [range(1, 100_000), range(1, 1000)], range(1, 50)] }
      .check(1_000) do |pov, (a, b), k| # s = a / b mm
      next if Oracle::Pov.degenerate?(pov)

      s = Rational(a, b)
      v = Oracle::Pov.vector(pov, s)
      expect_close(Oracle::Vec.normalize(v), Oracle::Plane.normal(pov), BigDecimal("1e-40"))
      expect(Oracle::Pov.vector(pov, s * k)).to eq(v.map { _1 * k })
      expect(Oracle::Vec.dot(v, v)).to eq(s * s * Oracle::Vec.dot(Oracle::Pov.raw(pov), Oracle::Pov.raw(pov)))
    end
  end

  it "matches the native implementation (differential)" do
    native!
    property_of { [Array.new(3) { range(-500, 500) + rand.round(3) }, range(1, 100_000) + rand.round(3)] }
      .check(2_000) do |pov, s|
      expected = Oracle::Pov.vector(pov, s).map(&:to_f)
      actual = SketchLinux::Native::Pov.vector(pov.map(&:to_f), s.to_f)
      actual.zip(expected).each { |x, e| expect(x).to be_within(1e-9 * [1, e.abs].max).of(e) }
    end
    expect { SketchLinux::Native::Pov.vector([0.0, 0.0, 0.0], 0.0) }.to raise_error(ArgumentError, /positive length/)
  end
end

RSpec.describe "[MATH-1.4] percent lengths and percent coordinates" do
  it "is half the scale at 50 % and linear in q and s" do
    expect(Oracle::Pov.percent_length(50, 2000)).to eq(1000)
    property_of { [range(-1000, 1000), range(1, 100_000), range(-1000, 1000)] }.check(1_000) do |q, s, r|
      sum = Oracle::Pov.percent_length(q, s) + Oracle::Pov.percent_length(r, s)
      expect(Oracle::Pov.percent_length(q + r, s)).to eq(sum)
      expect(Oracle::Pov.percent_length(q, 2 * s)).to eq(2 * Oracle::Pov.percent_length(q, s))
    end
  end

  it "the POV vector is the tip of the reference axis moved by percentages of s" do
    # V(p, s) = ℓ(100, s)·ẑ + Q·(ℓ(pₓ), ℓ(p_y), ℓ(p_z)) with Q·(a, b, c) = (−c, b, a).
    property_of { [Array.new(3) { range(-500, 500) }, range(1, 100_000)] }.check(500) do |p, s|
      l = p.map { Oracle::Pov.percent_length(_1, s) }
      expected = [-l[2], l[1], Oracle::Pov.percent_length(100, s) + l[0]]
      expect(Oracle::Pov.vector(p, s)).to eq(expected)
    end
  end

  it "matches native percent lengths and frame points (differential)" do
    native!
    property_of do
      [range(-1000, 1000) + rand.round(3), range(1, 100_000) + rand.round(3),
       Array.new(3) { range(-300, 300) }, Array.new(3) { range(-1000, 1000) }, Array.new(3) { range(-200, 200) }]
    end.check(2_000) do |q, s, pov, origin, abc|
      expected = Oracle::Pov.percent_length(q, s).to_f
      expect(SketchLinux::Native::Pov.percent_length(q.to_f, s.to_f)).to be_within(1e-9 * s).of(expected)
      next if Oracle::Pov.degenerate?(pov)

      f = Oracle::Plane.frame(pov)
      local = abc.map { Oracle::Pov.percent_length(_1, s) }
      expected = Oracle::Vec.add(origin, Oracle::Vec.add(Oracle::Vec.add(Oracle::Vec.scale(f["u"], local[0]),
                                                                         Oracle::Vec.scale(f["w"], local[1])),
                                                         Oracle::Vec.scale(f["n"], local[2])))
      actual = SketchLinux::Native::Plane.percent_point(origin.map(&:to_f), pov.map(&:to_f), abc.map(&:to_f), s.to_f)
      expect_close(actual, expected, BigDecimal("1e-6"))
    end
  end
end
