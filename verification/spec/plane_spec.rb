# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe "[MATH-2.1] [MATH-1.1] [MATH-1.2] plane normal from POV" do
  it "matches the hand-derived fixtures" do
    Tomlrb.load_file(File.join(FIXTURES, "planes.toml"))["normal"].each do |f|
      expect_close(Oracle::Plane.normal(f["pov"]), f["m"].map { BigDecimal(_1) }, BigDecimal("1e-45"))
    end
  end

  it "is exact for the presets" do
    expect(Oracle::Plane.normal([0, 0, 0])).to eq([0, 0, 1])
    expect(Oracle::Plane.normal([-100, -100, 0])).to eq([0, -1, 0])
  end

  it "rejects the zero-length vector" do
    expect { Oracle::Plane.normal([-100, 0, 0]) }.to raise_error(ArgumentError, /zero length/)
  end
end

RSpec.describe "[MATH-2.2] [MATH-3.1] plane frame" do
  it "is right-handed and orthonormal for random POVs" do
    property_of { Array.new(3) { range(-500, 500) } }.check(300) do |pov|
      next if Oracle::Pov.degenerate?(pov)

      f = Oracle::Plane.frame(pov)
      tol = BigDecimal("1e-40")
      %w[u w n].each { |k| expect((Oracle::Vec.dot(f[k], f[k]) - 1).abs).to be <= tol }
      expect(Oracle::Vec.dot(f["u"], f["w"]).abs).to be <= tol
      expect_close(Oracle::Vec.cross(f["u"], f["w"]), f["n"], tol)
    end
  end

  it "matches the native implementation (differential)" do
    native!
    property_of { Array.new(3) { range(-500, 500) + rand.round(3) } }.check(2_000) do |pov|
      next if Oracle::Pov.degenerate?(pov)

      expected = Oracle::Plane.frame(pov)
      actual = SketchLinux::Native::Plane.frame(pov.map(&:to_f))
      %w[u w n].each { |k| expect_close(actual[k], expected[k], BigDecimal("1e-12")) }
    end
  end
end

RSpec.describe "[MATH-13.1] canonical POV" do
  it "reproduces the presets" do
    s = BigMath.sqrt(BigDecimal(2), 50) / 2
    expect(Oracle::Pov.canonical([-s, 0, s]).map { _1.round(30) }).to eq([0, 0, 100])
    expect(Oracle::Pov.canonical([0, -1, 0])).to eq([-100, -100, 0])
    expect(Oracle::Pov.canonical([1, 0, 0])).to eq([-100, 0, -100])
  end

  it "round-trips the normal and matches native" do
    native!
    property_of { Array.new(3) { range(-300, 300) } }.check(1_000) do |pov|
      next if Oracle::Pov.degenerate?(pov)

      m = Oracle::Plane.normal(pov)
      back = Oracle::Plane.normal(Oracle::Pov.canonical(m))
      expect_close(back, m, BigDecimal("1e-40"))
      expect_close(SketchLinux::Native::Pov.canonical(m.map(&:to_f)), Oracle::Pov.canonical(m),
                   BigDecimal("1e-7"))
    end
  end
end
