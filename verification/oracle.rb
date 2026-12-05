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
  end

  module Slab
    module_function

    # [MATH-4.1] δ(x) = m·(x − o); centred: |δ| ≤ D/2; in front: 0 ≤ δ ≤ D
    def contains?(origin, pov, depth, centred, point)
      d = Vec.dot(Plane.normal(pov), Vec.sub(Pov.exact(point), Pov.exact(origin)))
      depth = depth.to_r
      centred ? d.abs <= depth / 2 : d >= 0 && d <= depth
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
