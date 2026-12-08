# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

# The tilted frame of the issue: POV 0 0 100 is a face tilted 45° up towards +X.
TILTED = [0, 0, 100].freeze
TF_R = BigDecimal(2).sqrt(50) / 2

def frame_inputs
  [Array.new(3) { range(-100, 100) }, Array.new(3) { range(-200, 200) }, Array.new(3) { range(-100, 100) }]
end

RSpec.describe "[MATH-13.2] move in the tool frame" do
  it "moves along N of the tilted frame and by its POV vector" do
    expect_close(Oracle::ToolFrame.move([0, 0, 0], TILTED, [0, 0, 10], [0, 0, 0]), [-10 * TF_R, 0, 10 * TF_R], 1e-40)
    v = Oracle::Pov.vector(TILTED, 1000)
    expect(v).to eq([-1000, 0, 1000])
  end

  it "agrees with native on random frames" do
    native!
    property_of { frame_inputs + [Array.new(3) { range(-500, 500) }] }.check(300) do |origin, pov, point, d|
      next if Oracle::Pov.degenerate?(pov)

      got = SketchLinux::Native::ToolFrame.transform(
        origin.map(&:to_f), pov.map(&:to_f), "move", d.map(&:to_f), point.map(&:to_f)
      )
      expect_close(got.first, Oracle::ToolFrame.move(origin, pov, d, point), 1e-9)
    end
  end
end

RSpec.describe "[MATH-13.3] rotate about an axis of the tool frame" do
  it "turns a corner by 90° about N of the tilted frame" do
    expect_close(Oracle::ToolFrame.rotate([0, 0, 0], TILTED, "n", 90, [10, 0, 0]), [5, 10 * TF_R, -5], 1e-40)
  end

  it "agrees with native on random frames, axes and angles" do
    native!
    property_of { frame_inputs + [range(0, 2), range(-720, 720)] }.check(300) do |origin, pov, point, axis, deg|
      next if Oracle::Pov.degenerate?(pov)

      got = SketchLinux::Native::ToolFrame.transform(
        origin.map(&:to_f), pov.map(&:to_f), "rotate", [axis.to_f, deg.to_f], point.map(&:to_f)
      )
      expect_close(got.first, Oracle::ToolFrame.rotate(origin, pov, %w[u w n][axis], deg, point), 1e-9)
    end
  end
end

RSpec.describe "[MATH-13.4] scale in the tool frame" do
  it "stretches along U of the tilted frame" do
    expect_close(Oracle::ToolFrame.scale([0, 0, 0], TILTED, [2, 1, 1], [10, 10, 10]), [20, 10, 20], 1e-40)
  end

  it "agrees with native on random non-uniform factors" do
    native!
    property_of { frame_inputs + [Array.new(3) { choose(-3, -0.5, 0.25, 1, 2, 5) }] }
      .check(300) do |origin, pov, point, s|
      next if Oracle::Pov.degenerate?(pov)

      got = SketchLinux::Native::ToolFrame.transform(
        origin.map(&:to_f), pov.map(&:to_f), "scale", s.map(&:to_f), point.map(&:to_f)
      )
      expect_close(got.first, Oracle::ToolFrame.scale(origin, pov, s, point), 1e-9)
    end
  end
end

RSpec.describe "[MATH-13.5] mirror across the U–W plane" do
  it "reflects a corner across the tilted plane, and twice is the identity" do
    expect_close(Oracle::ToolFrame.mirror([0, 0, 0], TILTED, [10, 0, 0]), [0, 0, 10], 1e-40)
    property_of { frame_inputs }.check(100) do |origin, pov, point|
      next if Oracle::Pov.degenerate?(pov)

      twice = Oracle::ToolFrame.mirror(origin, pov, Oracle::ToolFrame.mirror(origin, pov, point))
      expect_close(twice, point, 1e-40)
    end
  end

  it "agrees with native" do
    native!
    property_of { frame_inputs }.check(300) do |origin, pov, point|
      next if Oracle::Pov.degenerate?(pov)

      got = SketchLinux::Native::ToolFrame.transform(
        origin.map(&:to_f), pov.map(&:to_f), "mirror", [], point.map(&:to_f)
      )
      expect_close(got.first, Oracle::ToolFrame.mirror(origin, pov, point), 1e-9)
    end
  end
end

RSpec.describe "[MATH-13.6] linear and circular arrays" do
  it "spaces a full circle evenly and a partial arc from end to end" do
    full = Oracle::ToolFrame.circular_array([0, 0, 0], [0, 0, 0], 4, 360, [10, 0, 0])
    expect(full.size).to eq(3)
    expect_close(full[1], [-10, 0, 0], 1e-40)
    arc = Oracle::ToolFrame.circular_array([0, 0, 0], [0, 0, 0], 3, 90, [10, 0, 0])
    expect_close(arc.last, [0, 10, 0], 1e-40)
  end

  it "agrees with native on random arrays" do
    native!
    property_of { frame_inputs + [range(0, 2), range(2, 6), range(-50, 50), choose(360, -360, 90, 180, -45)] }
      .check(200) do |origin, pov, point, axis, count, spacing, angle|
      next if Oracle::Pov.degenerate?(pov)

      o, p, x = [origin, pov, point].map { |v| v.map(&:to_f) }
      linear = SketchLinux::Native::ToolFrame.transform(o, p, "linear_array", [axis.to_f, count.to_f, spacing.to_f], x)
      Oracle::ToolFrame.linear_array(origin, pov, %w[u w n][axis], count, spacing, point)
                       .zip(linear) { |want, got| expect_close(got, want, 1e-9) }
      circular = SketchLinux::Native::ToolFrame.transform(o, p, "circular_array", [count.to_f, angle.to_f], x)
      expect(circular.size).to eq(count - 1)
      Oracle::ToolFrame.circular_array(origin, pov, count, angle, point)
                       .zip(circular) { |want, got| expect_close(got, want, 1e-9) }
    end
  end
end
