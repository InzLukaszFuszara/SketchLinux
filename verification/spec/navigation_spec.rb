# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

CUBE = [-1, 0, 1].product([-1, 0, 1], [-1, 0, 1]).reject { _1 == [0, 0, 0] }.freeze

RSpec.describe "[MATH-14.6] navigation cube views" do
  it "has 26 views; faces agree with the standard views" do
    expect(CUBE.size).to eq(26)
    { [0, -1, 0] => "Front", [0, 0, 1] => "Top", [1, 0, 0] => "Right", [1, -1, 1] => "Iso" }.each do |d, name|
      a = Oracle::Camera.cube_view(*d)
      b = Oracle::Camera.standard(name)
      expect((Oracle::Quaternion.dot(a, b).abs - 1).abs).to be <= BigDecimal("1e-40")
    end
  end

  it "looks from the cube direction with Z up (Y from above)" do
    CUBE.each do |d|
      q = Oracle::Camera.cube_view(*d)
      expect_close(Oracle::Camera.rotate(q, [0, 0, 1]), Oracle::Vec.normalize(d.map(&:to_r)), BigDecimal("1e-40"))
      right = Oracle::Camera.rotate(q, [1, 0, 0])
      expect(right[2].abs).to be <= BigDecimal("1e-40") # level horizon in every view
    end
  end

  it "matches native for all 26 views" do
    native!
    CUBE.each do |d|
      expected = Oracle::Camera.cube_view(*d)
      actual = SketchLinux::Native::Camera.cube_view(*d)
      dot = Oracle::Quaternion.dot(actual.map { Oracle::Vec.big(_1) }, expected)
      expect((dot.abs - 1).abs).to be <= BigDecimal("1e-14")
    end
  end
end

RSpec.describe "[MATH-14.7] orbit about the point under the cursor" do
  it "keeps the eye's distance to the centre (rotation about P)" do
    q0 = Oracle::Camera.standard("Front")
    q1 = Oracle::Camera.cube_view(1, -1, 1)
    pivot = [0, 0, 14]
    centre = [30, -10, 20]
    eye0 = Oracle::Vec.add(pivot, Oracle::Camera.rotate(q0, [0, 0, 200]))
    pivot1 = Oracle::Camera.pivot_after_orbit(q0, q1, pivot, centre)
    eye1 = Oracle::Vec.add(pivot1, Oracle::Camera.rotate(q1, [0, 0, 200]))
    d0 = Oracle::Vec.length(Oracle::Vec.sub(eye0, centre))
    d1 = Oracle::Vec.length(Oracle::Vec.sub(eye1, centre))
    expect((Oracle::Vec.big(d0) - Oracle::Vec.big(d1)).abs).to be <= BigDecimal("1e-40")
    # P in camera coordinates is unchanged: q*(P − eye) before and after.
    before = Oracle::Camera.rotate(Oracle::Quaternion.conj(q0), Oracle::Vec.sub(centre, eye0))
    after = Oracle::Camera.rotate(Oracle::Quaternion.conj(q1), Oracle::Vec.sub(centre, eye1))
    expect_close(after, before, BigDecimal("1e-40"))
  end

  it "matches native for random rotations, pivots and centres" do
    native!
    property_of { Array.new(14) { range(-1000, 1000) } }.check(1_000) do |v|
      qa = v[0, 4].map { _1 + 0.5 }
      qb = v[4, 4].map { _1 + 0.25 }
      pivot = v[8, 3].map { _1 / 10.0 }
      centre = v[11, 3].map { _1 / 10.0 }
      expected = Oracle::Camera.pivot_after_orbit(qa, qb, pivot, centre)
      nq = lambda { |q|
        l = Math.sqrt(q.sum { _1 * _1 })
        q.map { _1 / l }
      }
      actual = SketchLinux::Native::Camera.pivot_after_orbit(nq.call(qa), nq.call(qb), pivot, centre)
      expect_close(actual, expected, BigDecimal("1e-9"))
    end
  end
end
