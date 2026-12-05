# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# Small quaternion helpers ([w, x, y, z]) for assertions in step definitions.
module Quat
  module_function

  def dot(a, b) = a.zip(b).sum { |x, y| x * y }
  def length(q) = Math.sqrt(dot(q, q))
  def conj(q) = [q[0], -q[1], -q[2], -q[3]]

  def mul(a, b)
    aw, ax, ay, az = a
    bw, bx, by, bz = b
    [aw * bw - ax * bx - ay * by - az * bz,
     aw * bx + ax * bw + ay * bz - az * by,
     aw * by - ax * bz + ay * bw + az * bx,
     aw * bz + ax * by - ay * bx + az * bw]
  end

  # Rotation angle in degrees between two orientations.
  def angle_between(a, b) = 2 * Math.acos([dot(a, b).abs, 1.0].min) * 180 / Math::PI

  # Unit axis of the relative rotation a⁻¹·b (in a's local frame).
  def relative_axis(a, b)
    r = mul(conj(a), b)
    v = r[1..]
    n = Math.sqrt(v.sum { _1 * _1 })
    n.zero? ? [0, 0, 0] : v.map { _1 / n }
  end
end

def vector_angle_deg(a, b)
  d = a.zip(b).sum { |x, y| x * y } / (Math.sqrt(a.sum { _1**2 }) * Math.sqrt(b.sum { _1**2 }))
  Math.acos(d.clamp(-1.0, 1.0)) * 180 / Math::PI
end
