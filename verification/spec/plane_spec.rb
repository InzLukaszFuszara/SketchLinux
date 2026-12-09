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

# Metamorphic check (issue #20): turning the whole scene by a rotation R and taking the frame
# of the canonical POV of the turned normal must describe every point the same way. The new
# in-plane axes may differ from R·u, R·w by a turn about the normal, so the normal coordinate
# and the in-plane radius are compared; with the frame turned as a whole, all three are equal.
RSpec.describe "[MATH-3.1] [MATH-13.1] rotating the scene and the frame together" do
  # Exact rotation from an integer quaternion q: R·v = q v q* / |q|².
  def rotation(q)
    n2 = Oracle::Quaternion.dot(q, q).to_r
    ->(v) { Oracle::Camera.rotate(q, v).map { _1 / n2 } }
  end

  def local(frame, origin, x)
    d = Oracle::Vec.sub(x, origin)
    %w[u w n].map { Oracle::Vec.dot(d, frame[_1]) }
  end

  def case_gen
    property_of do
      [Array.new(3) { range(-300, 300) }, Array.new(4) { range(-9, 9) },
       Array.new(3) { range(-1000, 1000) }, Array.new(3) { range(-1000, 1000) }]
    end
  end

  it "keeps local coordinates (oracle)" do
    tol = BigDecimal("1e-25")
    case_gen.check(300) do |pov, q, origin, x|
      next if Oracle::Pov.degenerate?(pov) || q.all?(&:zero?)

      rot = rotation(q)
      f = Oracle::Plane.frame(pov)
      before = local(f, origin, x)
      turned = %w[u w n].to_h { [_1, rot.call(f[_1])] }
      expect_close(local(turned, rot.call(origin), rot.call(x)), before, tol)

      after = local(Oracle::Plane.frame(Oracle::Pov.canonical(turned["n"])), rot.call(origin), rot.call(x))
      expect((after[2] - before[2]).abs).to be <= tol
      expect(((after[0]**2) + (after[1]**2) - (before[0]**2) - (before[1]**2)).abs).to be <= tol
    end
  end

  it "keeps local coordinates (native)" do
    native!
    case_gen.check(2_000) do |pov, q, origin, x|
      next if Oracle::Pov.degenerate?(pov) || q.all?(&:zero?)

      rot = ->(v) { rotation(q).call(v).map(&:to_f) }
      before = local(SketchLinux::Native::Plane.frame(pov.map(&:to_f)), origin, x)
      m = rot.call(SketchLinux::Native::Plane.frame(pov.map(&:to_f))["n"])
      frame = SketchLinux::Native::Plane.frame(SketchLinux::Native::Pov.canonical(m))
      after = local(frame, rot.call(origin), rot.call(x))
      expect((after[2] - before[2]).abs).to be <= 1e-7
      expect(Math.hypot(after[0], after[1])).to be_within(1e-7).of(Math.hypot(before[0], before[1]))
    end
  end
end

RSpec.describe "[MATH-2.9] plane turned by angles about the world axes" do
  it "gives the floor plan, the presets and a turn in the floor by hand" do
    f = Oracle::Plane.frame_from_angles([0, 0, 0])
    expect(f).to eq("u" => [1, 0, 0], "w" => [0, 1, 0], "n" => [0, 0, 1])
    tol = BigDecimal("1e-40")
    front = Oracle::Plane.frame_from_angles([90, 0, 0])
    expect_close(front["n"], [0, -1, 0], tol)
    expect_close(front["w"], [0, 0, 1], tol)
    right = Oracle::Plane.frame_from_angles([90, 0, 90])
    expect_close(right["n"], [1, 0, 0], tol)
    expect_close(right["u"], [0, 1, 0], tol)
    slope = Oracle::Plane.frame_from_angles([0, -45, 0])
    expect_close(slope["n"], Oracle::Plane.normal([0, 0, 100]), tol)
  end

  it "matches native, is right-handed and reads its angles back" do
    native!
    property_of { [range(-179, 179), range(-89, 89), range(-179, 179)].map { _1 + rand.round(3) } }.check(500) do |a|
      expected = Oracle::Plane.frame_from_angles(a)
      actual = SketchLinux::Native::Plane.frame_from_angles(a)
      %w[u w n].each { |k| expect_close(actual[k], expected[k], BigDecimal("1e-12")) }
      expect_close(Oracle::Vec.cross(expected["u"], expected["w"]), expected["n"], BigDecimal("1e-40"))
      expect_close(actual["angles"], a, BigDecimal("1e-9"))
    end
  end
end
