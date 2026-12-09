# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Independent reference implementation of ROADMAP §3, written from the formulas — never ported
# from the Rust code. Exact Rational arithmetic where the formula is rational; BigDecimal with
# DIGITS significant digits for square roots and trigonometry.
require "bigdecimal"
require "bigdecimal/math"
require "bigdecimal/util"

module Oracle
  DIGITS = 50

  module Vec
    module_function

    def sub(a, b) = a.zip(b).map { |x, y| x - y }
    def add(a, b) = a.zip(b).map { |x, y| x + y }
    def scale(a, k) = a.map { |x| x * k }
    def dot(a, b) = a.zip(b).sum { |x, y| x * y }

    def cross(a, b)
      [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    end

    # Exact rational square root when it exists, otherwise a 50-digit BigDecimal.
    def sqrt(q)
      q = q.to_r
      num = Integer.sqrt(q.numerator)
      den = Integer.sqrt(q.denominator)
      return Rational(num, den) if num * num == q.numerator && den * den == q.denominator

      BigMath.sqrt(q.to_d(DIGITS), DIGITS)
    end

    def length(a) = sqrt(dot(a, a))

    # Converts Integer, Rational, Float or BigDecimal to a 50-digit BigDecimal.
    def big(x)
      case x
      when BigDecimal then x
      when Rational then x.to_d(DIGITS)
      else BigDecimal(x.to_s)
      end
    end

    def normalize(a)
      len = length(a)
      a.map { |x| len.is_a?(Rational) && !x.is_a?(BigDecimal) ? x.to_r / len : big(x).div(big(len), DIGITS) }
    end
  end

  module Pov
    module_function

    def exact(p) = p.map { |x| x.is_a?(Float) ? x.to_r : Rational(x) }

    # [MATH-1] v = x̂ + p/100
    def raw(p)
      x, y, z = exact(p)
      [1 + x / 100, y / 100, z / 100]
    end

    def degenerate?(p) = Vec.dot(raw(p), raw(p)).zero?

    # [MATH-1] n = v/|v|
    def direction(p)
      raise ArgumentError, "The vector has zero length" if degenerate?(p)

      Vec.normalize(raw(p))
    end

    # [MATH-1.3] V(p, s) = s · (−p_z/100, p_y/100, 1 + pₓ/100) (exact, Rational)
    def vector(p, s)
      s = scale(s)
      x, y, z = exact(p)
      [-s * z / 100, s * y / 100, s * (1 + x / 100)]
    end

    # [MATH-1.4] ℓ(q, s) = s · q / 100
    def percent_length(q, s) = scale(s) * exact([q]).first / 100

    def scale(s)
      s = exact([s]).first
      raise ArgumentError, "The scale of 100 % must be a positive length, e.g. 100 mm" unless s.positive?

      s
    end

    # [MATH-13.1] canonical POV of a plane normal m
    def canonical(m)
      m = Vec.normalize(exact(m))
      n = [m[2], m[1], -m[0]]
      if n[0] >= Rational(1, 2)
        [0, 100 * n[1] / n[0], 100 * n[2] / n[0]]
      else
        [100 * (n[0] - 1), 100 * n[1], 100 * n[2]]
      end
    end
  end

  module Plane
    module_function

    # [MATH-2.1] m = Q·n = (−n_z, n_y, n_x)
    def normal(p)
      n = Pov.direction(p)
      [-n[2], n[1], n[0]]
    end

    # [MATH-2.2] / [MATH-3.1] frame (u, w, m)
    def frame(p)
      m = normal(p)
      projected = Vec.sub([1, 0, 0], Vec.scale(m, m[0]))
      u = if Vec.dot(projected, projected).abs < BigDecimal("1e-30")
            [0, m[0].positive? ? 1 : -1, 0]
          else
            Vec.normalize(projected)
          end
      { "u" => u, "w" => Vec.cross(m, u), "n" => m }
    end

    # [MATH-2.9] R = R_z(γ) · R_y(β) · R_x(α) (degrees), U = R·x̂, W = R·ŷ, N = R·ẑ: the
    # columns of the product of the three elementary rotations, written out.
    def frame_from_angles(angles)
      pi = BigMath.PI(DIGITS)
      ca, cb, cg, sa, sb, sg = angles.map { Vec.big(_1) * pi / 180 }.then do |a, b, g|
        [BigMath.cos(a, DIGITS), BigMath.cos(b, DIGITS), BigMath.cos(g, DIGITS),
         BigMath.sin(a, DIGITS), BigMath.sin(b, DIGITS), BigMath.sin(g, DIGITS)]
      end
      {
        "u" => [cg * cb, sg * cb, -sb],
        "w" => [cg * sb * sa - sg * ca, sg * sb * sa + cg * ca, cb * sa],
        "n" => [cg * sb * ca + sg * sa, sg * sb * ca - cg * sa, cb * ca]
      }
    end
  end

  module Slab
    module_function

    # [MATH-4.1] δ(x) = m·(x − o); centred: |δ| ≤ D/2; in front: 0 ≤ δ ≤ D
    def contains?(origin, pov, depth, centred, point)
      d = Vec.dot(Plane.normal(pov), Vec.sub(Pov.exact(point), Pov.exact(origin)))
      depth = depth.to_r
      centred ? d.abs <= depth / 2 : d.between?(0, depth)
    end

    # [MATH-4.2] crossing: some part of a connected element lies in the slab, i.e. the interval
    # of δ over its vertices meets the slab's range.
    def reached_by?(origin, pov, depth, centred, points)
      ds = points.map { |p| Vec.dot(Plane.normal(pov), Vec.sub(Pov.exact(p), Pov.exact(origin))) }
      depth = depth.to_r
      lo, hi = centred ? [-depth / 2, depth / 2] : [0, depth]
      ds.min <= hi && ds.max >= lo
    end
  end

  module Falloff
    module_function

    PI = BigMath.PI(DIGITS)

    def profile(name, tau)
      t = tau.to_r.clamp(0, 1)
      case name
      when "smoothstep" then t * t * (3 - 2 * t)
      when "cosine" then (1 - BigMath.cos(PI * t.to_d(DIGITS), DIGITS)) / 2
      when "gaussian"
        e = ->(x) { BigMath.exp(x.to_d(DIGITS), DIGITS) }
        (1 - e.call(-Rational(9, 2) * t * t)) / (1 - e.call(-Rational(9, 2)))
      when "linear" then t
      when "constant" then t < 1 ? 0 : 1
      else raise ArgumentError, "unknown profile #{name}"
      end
    end

    # [MATH-8.1] w = 1 − f(clamp((d − r_in)/(r_out − r_in), 0, 1))
    def weight(name, d, r_in, r_out)
      d, r_in, r_out = [d, r_in, r_out].map(&:to_r)
      return 1 if d <= r_in
      return (name == "constant" && d <= r_out ? 1 : 0) if d >= r_out

      1 - profile(name, (d - r_in) / (r_out - r_in))
    end

    # [MATH-8.2] d = ‖Rᵀ(x − c)‖_A with A the ellipsoid factors along (U, W, N)
    def soft_distance(centre, pov, radii, x) = soft_distance_in(centre, Plane.frame(pov), radii, x)

    # [MATH-8.2] in a frame given by its axes ("u", "w", "n"), e.g. a plane's
    # Plane.frame_from_angles: the soft selection measures along the active plane's axes.
    def soft_distance_in(centre, f, radii, x)
      v = Vec.sub(Pov.exact(x), Pov.exact(centre))
      local = %w[u w n].map { |k| Vec.dot(v, f[k]) }
      Vec.sqrt(local.zip(radii.map(&:to_r)).sum { |c, a| (c / a)**2 })
    end

    # [MATH-8.3] The ring d = r on the section plane through p (normal N): h = (p − c)·N,
    # ρ² = r² − (h/a_n)²; the ellipse (x_u/a_u)² + (x_w/a_w)² = ρ² centred at c + h·N.
    # @return [Array(Array, BigDecimal), nil] [centre on the plane, ρ], nil when it misses
    def ring_in_plane(centre, f, radii, r, plane_point)
      c = Pov.exact(centre)
      h = Vec.dot(Vec.sub(Pov.exact(plane_point), c), f["n"])
      q = r.to_r**2 - (h / radii[2].to_r)**2
      return nil unless q.positive?

      [Vec.add(c, Vec.scale(f["n"], h)), Vec.sqrt(q)]
    end
  end

  module Bezier
    module_function

    def lerp(a, b, t) = a.zip(b).map { |x, y| x + (y - x) * t }

    # Bernstein form (deliberately different from the Rust de Casteljau evaluation).
    def eval(points, t)
      t = t.to_r
      pts = points.map { |p| Pov.exact(p) }
      b = [(1 - t)**3, 3 * t * (1 - t)**2, 3 * t * t * (1 - t), t**3]
      (0..1).map { |k| (0..3).sum { |i| b[i] * pts[i][k] } }
    end

    # [MATH-5.1] de Casteljau split
    def split(points, t)
      t = t.to_r
      a, b, c, d = points.map { |p| Pov.exact(p) }
      ab = lerp(a, b, t)
      bc = lerp(b, c, t)
      cd = lerp(c, d, t)
      abc = lerp(ab, bc, t)
      bcd = lerp(bc, cd, t)
      m = lerp(abc, bcd, t)
      [[a, ab, abc, m], [m, bcd, cd, d]]
    end

    # [MATH-6.3] n = ceil(√(M/(8ε))), M = 6·max(|P0−2P1+P2|, |P1−2P2+P3|)
    def chordal_segments(points, eps)
      p0, p1, p2, p3 = points.map { |p| Pov.exact(p) }
      second = ->(a, b, c) { Vec.length(Vec.add(Vec.sub(a, Vec.scale(b, 2)), c)) }
      m = 6 * [second.call(p0, p1, p2), second.call(p1, p2, p3)].max
      return 1 if m.zero?

      [Vec.sqrt(m.to_r / (8 * eps.to_r)).ceil, 1].max
    end
  end
end

module Oracle
  # Quaternions as [w, x, y, z] in BigDecimal / Rational.
  module Quaternion
    module_function

    def dot(a, b) = a.zip(b).sum { |x, y| x * y }
    def conj(q) = [q[0], -q[1], -q[2], -q[3]]

    def mul(a, b)
      aw, ax, ay, az = a
      bw, bx, by, bz = b
      [aw * bw - ax * bx - ay * by - az * bz,
       aw * bx + ax * bw + ay * bz - az * by,
       aw * by - ax * bz + ay * bw + az * bx,
       aw * bz + ax * by - ay * bx + az * bw]
    end

    def normalize(q) = Vec.normalize(q)

    # Rotation matrix with columns x, y, z → quaternion (Shepperd's method).
    def from_columns(x, y, z)
      m = [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]].map { |r| r.map { Vec.big(_1) } }
      trace = m[0][0] + m[1][1] + m[2][2]
      sq = ->(v) { BigMath.sqrt(v, DIGITS) }
      q = if trace.positive?
            s = sq.call(trace + 1) * 2
            [s / 4, (m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s]
          elsif m[0][0] > m[1][1] && m[0][0] > m[2][2]
            s = sq.call(1 + m[0][0] - m[1][1] - m[2][2]) * 2
            [(m[2][1] - m[1][2]) / s, s / 4, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s]
          elsif m[1][1] > m[2][2]
            s = sq.call(1 + m[1][1] - m[0][0] - m[2][2]) * 2
            [(m[0][2] - m[2][0]) / s, (m[0][1] + m[1][0]) / s, s / 4, (m[1][2] + m[2][1]) / s]
          else
            s = sq.call(1 + m[2][2] - m[0][0] - m[1][1]) * 2
            [(m[1][0] - m[0][1]) / s, (m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, s / 4]
          end
      normalize(q)
    end
  end

  module Camera
    module_function

    STANDARD = {
      "Front" => [[0, -1, 0], [0, 0, 1]], "Back" => [[0, 1, 0], [0, 0, 1]],
      "Right" => [[1, 0, 0], [0, 0, 1]], "Left" => [[-1, 0, 0], [0, 0, 1]],
      "Top" => [[0, 0, 1], [0, 1, 0]], "Bottom" => [[0, 0, -1], [0, -1, 0]],
      "Iso" => [[1, -1, 1], [0, 0, 1]]
    }.freeze

    # Camera looks along local −Z; local +Z points to the eye (`back`), +Y is screen-up.
    def standard(name)
      back, up = STANDARD.fetch(name)
      z = Vec.normalize(back.map(&:to_r))
      x = Vec.normalize(Vec.cross(up, z))
      y = Vec.cross(z, x)
      Quaternion.from_columns(x, y, z)
    end

    # [MATH-14.1] arcball with hyperbolic sheet
    def sphere_point(px, py, w, h, r)
      px, py, w, h, r = [px, py, w, h, r].map(&:to_r)
      s = [w, h].min
      x = (2 * px - w) / s
      y = (h - 2 * py) / s
      d2 = x * x + y * y
      z = d2 <= r * r / 2 ? Vec.sqrt(r * r - d2) : (r * r / 2) / Vec.big(Vec.sqrt(d2))
      Vec.normalize([x, y, z])
    end

    # [MATH-14.2] q = normalize(1 + p0·p1, p0 × p1)
    def drag_quaternion(p0, p1)
      c = Vec.cross(p0, p1)
      Quaternion.normalize([1 + Vec.dot(p0, p1), *c])
    end

    # [MATH-14.3] q = normalize(q_press ⊗ q_drag⁻¹)
    def orientation_after_drag(q_press, p0, p1)
      Quaternion.normalize(Quaternion.mul(q_press, Quaternion.conj(drag_quaternion(p0, p1))))
    end

    # [MATH-14.4] shortest-arc slerp
    def slerp(q0, q1, t)
      q0 = q0.map { Vec.big(_1) }
      q1 = q1.map { Vec.big(_1) }
      d = Quaternion.dot(q0, q1)
      if d.negative?
        q1 = q1.map(&:-@)
        d = -d
      end
      t = Vec.big(t)
      d = [d, BigDecimal(1)].min
      omega = BigMath.atan(Vec.big(Vec.sqrt(1 - d * d)) / d, DIGITS) # acos via atan, d > 0
      return Quaternion.normalize(q0.zip(q1).map { |a, b| a * (1 - t) + b * t }) if omega < BigDecimal("1e-20")

      s = BigMath.sin(omega, DIGITS)
      a = BigMath.sin((1 - t) * omega, DIGITS) / s
      b = BigMath.sin(t * omega, DIGITS) / s
      Quaternion.normalize(q0.zip(q1).map { |x, y| x * a + y * b })
    end
  end

  module Section
    module_function

    # [MATH-15.1] polylines where n·x = offset cuts a triangle mesh; returns their total length.
    # Built independently: per-triangle segments, then chained by equal endpoints (exact Rational).
    def total_length(positions, triangles, normal, offset)
      pos = positions.map { |p| p.map(&:to_r) }
      n = normal.map(&:to_r)
      off = offset.to_r
      dist = pos.map { |p| Vec.dot(n, p) - off }
      cut = lambda do |a, b|
        da = dist[a]
        db = dist[b]
        f = da / (da - db)
        pos[a].zip(pos[b]).map { |x, y| x + (y - x) * f }
      end
      above = ->(i) { dist[i] >= 0 }
      segments = triangles.filter_map do |t|
        edges = [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].reject { |a, b| above.call(a) == above.call(b) }
        edges.map { |a, b| cut.call(*[a, b].sort) } if edges.size == 2
      end
      segments.sum { |a, b| Vec.big(Vec.length(Vec.sub(b, a))) }
    end

    # [MATH-15.2] clip distances (centred: D/2 − δ, δ + D/2; in front: D − δ, δ)
    def clip_distances(origin, pov, depth, centred, point)
      d = Vec.dot(Plane.normal(pov), Vec.sub(Pov.exact(point), Pov.exact(origin)))
      depth = depth.to_r
      centred ? [depth / 2 - d, d + depth / 2] : [depth - d, d]
    end

    # [MATH-15.3] offsets t_k = k·D of a series of section planes through a model spanning
    # lo ..= hi along the normal, in step with the plane at 0: every whole k whose slab
    # kD − D/2 … kD + D/2 overlaps the span (exact), the slab above for a flat model on a border
    def series_offsets(lo, hi, depth)
      lo, hi, depth = [lo, hi, depth].map(&:to_r)
      first = (lo / depth - Rational(1, 2)).floor + 1
      last = [(hi / depth + Rational(1, 2)).ceil - 1, first].max
      (first..last).map { |k| k * depth }
    end

    # [MATH-15.4] where the edge a→b crosses the level ℓ of a linear function with f(a) = fa,
    # f(b) = fb: t = (ℓ − fa)/(fb − fa), x = a + t(b − a); nil unless ℓ lies strictly between.
    def level_crossing(a, b, fa, fb, level)
      fa, fb, level = [fa, fb, level].map(&:to_r)
      return nil unless (fa < level && level < fb) || (fb < level && level < fa)

      t = (level - fa) / (fb - fa)
      a.map(&:to_r).zip(b.map(&:to_r)).map { |x, y| x + (t * (y - x)) }
    end
  end
end

module Oracle
  module Camera
    module_function

    # [MATH-14.6] navigation cube: the eye in direction d = (x, y, z) ∈ {−1, 0, 1}³ \ {0};
    # screen-up is Z, except straight from above (Y) and below (−Y).
    def cube_view(x, y, z)
      up = if [x, y] == [0, 0]
             z.positive? ? [0, 1, 0] : [0, -1, 0]
           else
             [0, 0, 1]
           end
      back = Vec.normalize([x, y, z].map(&:to_r))
      right = Vec.normalize(Vec.cross(up, back))
      Quaternion.from_columns(right, Vec.cross(back, right), back)
    end

    # Rotates vector v by the unit quaternion q: q ⊗ (0, v) ⊗ q*.
    def rotate(q, v) = Quaternion.mul(Quaternion.mul(q, [0, *v]), Quaternion.conj(q))[1..]

    # [MATH-14.7] orbit about the point under the cursor: R = q ⊗ q_press⁻¹, c' = P + R (c_press − P)
    def pivot_after_orbit(q_press, q, pivot_press, centre)
      qp = Quaternion.normalize(q_press.map { Vec.big(_1) })
      qn = Quaternion.normalize(q.map { Vec.big(_1) })
      r = Quaternion.mul(qn, Quaternion.conj(qp))
      p = centre.map { Vec.big(_1) }
      Vec.add(p, rotate(r, Vec.sub(pivot_press.map { Vec.big(_1) }, p)))
    end

    # [MATH-14.5] zoom towards the pointer: P = c + right·x_n·h·W/H + up·y_n·h; c' = P + (c − P)/f; d' = d/f
    def zoom_at(pivot, right, up, distance, fov_deg, factor, px, py, w, h)
      half = Vec.big(distance) * BigMath.tan(Vec.big(fov_deg) * BigMath.PI(DIGITS) / 360, DIGITS)
      xn = Rational(2 * px, w) - 1
      yn = 1 - Rational(2 * py, h)
      p = (0..2).map do |i|
        Vec.big(pivot[i]) + Vec.big(right[i]) * Vec.big(xn) * half * Vec.big(Rational(w, h)) +
          Vec.big(up[i]) * Vec.big(yn) * half
      end
      f = Vec.big(factor)
      [(0..2).map { |i| p[i] + (Vec.big(pivot[i]) - p[i]) / f }, Vec.big(distance) / f]
    end
  end

  module Units
    module_function

    # [MATH-16.1] exact definitions: 1 in = 25.4 mm (international inch, 1959), 1 ft = 12 in.
    MM_PER_UNIT = { "mm" => 1r, "cm" => 10r, "m" => 1000r, "in" => 254r / 10, "ft" => 12 * 254r / 10 }.freeze

    def mm_per_unit(symbol) = MM_PER_UNIT.fetch(symbol)
  end
end

# Construction planes and the plane gizmo (ROADMAP §7 M3.3–M3.4), in exact or 50-digit arithmetic.
module Oracle
  module Construction
    module_function

    def big3(v) = v.map { Vec.big(_1) }

    def unit(v)
      v = big3(v)
      len = BigMath.sqrt(Vec.dot(v, v), DIGITS)
      raise ArgumentError, "degenerate" if len.zero?

      v.map { _1.div(len, DIGITS) }
    end

    # [MATH-2.4] o = a, m = normalize((b − a) × (c − a))
    def three_points(a, b, c)
      n = Vec.cross(Vec.sub(big3(b), big3(a)), Vec.sub(big3(c), big3(a)))
      raise ArgumentError, "collinear" if Vec.dot(n, n).zero?

      { "origin" => big3(a), "normal" => unit(n) }
    end

    # [MATH-2.5] o = p, m = normalize(n_face)
    def tangent(face_normal, point) = { "origin" => big3(point), "normal" => unit(face_normal) }

    # [MATH-2.6] m = m₀ cos θ + (e × m₀) sin θ + e (e·m₀)(1 − cos θ), e = normalize(b − a), o = a
    def angle_to_edge(a, b, m0, degrees)
      e = unit(Vec.sub(big3(b), big3(a)))
      m0 = unit(m0)
      th = Vec.big(degrees) * BigMath.PI(DIGITS) / 180
      c = BigMath.cos(th, DIGITS)
      s = BigMath.sin(th, DIGITS)
      m = Vec.add(Vec.add(Vec.scale(m0, c), Vec.scale(Vec.cross(e, m0), s)),
                  Vec.scale(e, Vec.dot(e, m0) * (1 - c)))
      { "origin" => big3(a), "normal" => unit(m) }
    end

    # [MATH-2.7] two points: o = (a + b)/2, m = normalize(b − a)
    def mid_points(a, b)
      { "origin" => Vec.scale(Vec.add(big3(a), big3(b)), BigDecimal("0.5")),
        "normal" => unit(Vec.sub(big3(b), big3(a))) }
    end

    # [MATH-2.7] two parallel faces: m = n₁, o = p₁ + ((p₂ − p₁)·m / 2) m
    def mid_faces(p1, n1, p2, n2)
      m = unit(n1)
      raise ArgumentError, "not parallel" if Vec.dot(m, unit(n2)).abs < 1 - BigDecimal("1e-9")

      d = Vec.dot(Vec.sub(big3(p2), big3(p1)), m) / 2
      { "origin" => Vec.add(big3(p1), Vec.scale(m, d)), "normal" => m }
    end

    # [MATH-2.8] o' = o + d m
    def offset(origin, normal, distance)
      m = unit(normal)
      { "origin" => Vec.add(big3(origin), Vec.scale(m, Vec.big(distance))), "normal" => m }
    end
  end

  module Gizmo
    module_function

    # [MATH-3.2] t of the point on the axis o + t·a (unit a) closest to the ray p + s·d:
    # t = ((p − o)·a − ((p − o)·d)(a·d)/(d·d)) / (1 − (a·d)²/(d·d))
    def axis_parameter(origin, axis, ray_origin, ray_dir)
      a = Construction.unit(axis)
      d = Construction.big3(ray_dir)
      w = Vec.sub(Construction.big3(ray_origin), Construction.big3(origin))
      dd = Vec.dot(d, d)
      ad = Vec.dot(a, d)
      denom = 1 - ad * ad / dd
      return nil if denom < BigDecimal("1e-9")

      (Vec.dot(w, a) - Vec.dot(w, d) * ad / dd) / denom
    end

    # [MATH-3.3] angle (degrees) between the hits x₀, x₁ of two rays on the ring plane:
    # atan2(a·(v₀ × v₁), v₀·v₁), vᵢ = xᵢ − o
    def ring_angle(origin, axis, press, now)
      a = Construction.unit(axis)
      o = Construction.big3(origin)
      hit = lambda do |(ro, rd)|
        ro = Construction.big3(ro)
        rd = Construction.big3(rd)
        s = Vec.dot(Vec.sub(o, ro), a) / Vec.dot(rd, a)
        Vec.sub(Vec.add(ro, Vec.scale(rd, s)), o)
      end
      v0 = hit.call(press)
      v1 = hit.call(now)
      y = Vec.dot(a, Vec.cross(v0, v1))
      x = Vec.dot(v0, v1)
      Math.atan2(y.to_f, x.to_f) * 180 / Math::PI
    end

    # [MATH-3.4] scale factor of a transform-gizmo arrow of length g dragged Δt along its axis:
    # k = max((g + Δt) / g, 0.01); nil unless g > 0
    def scale_factor(size, distance)
      g = Vec.big(size)
      return nil unless g.positive?

      [(g + Vec.big(distance)) / g, BigDecimal("0.01")].max
    end
  end

  module Camera
    module_function

    # [MATH-14.9] look at a plane from the side the camera is on: in front of it
    # (back_now·m ≥ 0) right = u, up = w, back = m; behind it right = −u, up = w, back = −m
    def look_at_plane(pov, back_now)
      f = Plane.frame(pov)
      if Vec.dot(back_now.map { Vec.big(_1) }, f["n"]) < BigDecimal("-1e-9")
        Quaternion.from_columns(Vec.scale(f["u"], -1), f["w"], Vec.scale(f["n"], -1))
      else
        Quaternion.from_columns(f["u"], f["w"], f["n"])
      end
    end
  end
end

# Move, Rotate, Scale, Mirror and Array in the tool frame (ROADMAP §3.13, §7 M3.11), written per
# axis in world coordinates rather than as a conjugated matrix, in 50-digit arithmetic.
module Oracle
  module ToolFrame
    module_function

    def axes(pov)
      f = Plane.frame(pov)
      { "u" => Construction.big3(f["u"]), "w" => Construction.big3(f["w"]), "n" => Construction.big3(f["n"]) }
    end

    def sum(vectors) = vectors.reduce { |a, b| Vec.add(a, b) }

    # [MATH-13.2] x' = x + d_u U + d_w W + d_n N
    def move(_origin, pov, d, point)
      a = axes(pov)
      Vec.add(Construction.big3(point), sum(%w[u w n].each_with_index.map { |k, i| Vec.scale(a[k], Vec.big(d[i])) }))
    end

    # [MATH-13.3] Rodrigues about the world axis a through o:
    # x' = o + v cos θ + (a × v) sin θ + a (a·v)(1 − cos θ), v = x − o
    def rotate(origin, pov, axis, degrees, point)
      a = axes(pov)[axis.to_s]
      o = Construction.big3(origin)
      v = Vec.sub(Construction.big3(point), o)
      th = Vec.big(degrees) * BigMath.PI(DIGITS) / 180
      c = BigMath.cos(th, DIGITS)
      s = BigMath.sin(th, DIGITS)
      Vec.add(o, sum([Vec.scale(v, c), Vec.scale(Vec.cross(a, v), s), Vec.scale(a, Vec.dot(a, v) * (1 - c))]))
    end

    # [MATH-13.4] x' = o + Σᵢ sᵢ ((x − o)·eᵢ) eᵢ over the axes U, W, N
    def scale(origin, pov, factors, point)
      a = axes(pov)
      o = Construction.big3(origin)
      v = Vec.sub(Construction.big3(point), o)
      Vec.add(o, sum(%w[u w n].each_with_index.map { |k, i| Vec.scale(a[k], Vec.big(factors[i]) * Vec.dot(v, a[k])) }))
    end

    # [MATH-13.5] x' = x − 2 ((x − o)·N) N
    def mirror(origin, pov, point)
      n = axes(pov)["n"]
      x = Construction.big3(point)
      Vec.sub(x, Vec.scale(n, 2 * Vec.dot(Vec.sub(x, Construction.big3(origin)), n)))
    end

    # [MATH-13.6] linear: copy k moved by k·spacing along the axis
    def linear_array(origin, pov, axis, count, spacing, point)
      d = { "u" => 0, "w" => 1, "n" => 2 }.fetch(axis.to_s)
      (1...count).map do |k|
        step = [0, 0, 0]
        step[d] = Vec.big(spacing) * k
        move(origin, pov, step, point)
      end
    end

    # [MATH-13.6] circular: copy k turned by k·φ about N, φ = angle/count for a full turn,
    # angle/(count − 1) otherwise
    def circular_array(origin, pov, count, angle, point)
      step = Vec.big(angle) / ((angle.abs - 360).abs < 1e-9 ? count : count - 1)
      (1...count).map { |k| rotate(origin, pov, "n", step * k, point) }
    end
  end
end
