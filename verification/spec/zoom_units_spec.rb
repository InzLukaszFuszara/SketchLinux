# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe "[MATH-14.5] zoom towards the pointer" do
  it "matches native for random pointers and factors" do
    native!
    q = Oracle::Camera.standard("Iso")
    qf = q.map(&:to_f)
    right = Oracle::Quaternion.mul(Oracle::Quaternion.mul(q, [0, 1, 0, 0]), Oracle::Quaternion.conj(q))[1..]
    up = Oracle::Quaternion.mul(Oracle::Quaternion.mul(q, [0, 0, 1, 0]), Oracle::Quaternion.conj(q))[1..]
    property_of { [range(0, 800), range(0, 600), range(20, 400) / 100.0] }.check(500) do |px, py, f|
      exp_pivot, exp_d = Oracle::Camera.zoom_at([1, 2, 3], right, up, 200, 35, f.to_r, px, py, 800, 600)
      pivot, d = SketchLinux::Native::Camera.zoom_at(
        [1.0, 2.0, 3.0], qf, 200.0, 35.0, f, [px.to_f, py.to_f], [800.0, 600.0]
      )
      expect_close(pivot, exp_pivot, BigDecimal("1e-9"))
      expect((Oracle::Vec.big(d) - exp_d).abs).to be <= BigDecimal("1e-9")
    end
  end
end

RSpec.describe "[MATH-16.1] unit definitions" do
  it "uses the exact international inch and foot" do
    native!
    Oracle::Units::MM_PER_UNIT.each do |symbol, exact|
      expect(SketchLinux::Native::Units.mm_per_unit(symbol).to_r).to eq(exact.to_f.to_r)
    end
  end

  it "parses what it formats (metric and US, both decimal separators)" do
    native!
    property_of { [range(-100_000, 100_000) / 10.0, choose("mm", "cm", "m", "in", "ft"), boolean] }
      .check(2_000) do |mm, unit, comma|
      text = SketchLinux::Native::Units.format(mm, unit, 6, comma)
      back = SketchLinux::Native::Units.parse(text, unit)
      expect((back - mm).abs).to be <= 1e-6 * Oracle::Units.mm_per_unit(unit)
    end
  end

  it "converts feet and inches exactly like the definition" do
    native!
    property_of { [range(0, 500), range(0, 11)] }.check(500) do |ft, inch|
      expected = ft * Oracle::Units.mm_per_unit("ft") + inch * Oracle::Units.mm_per_unit("in")
      expect((SketchLinux::Native::Units.parse("#{ft}' #{inch}\"", "mm") - expected).abs).to be <= 1e-9
    end
  end
end
