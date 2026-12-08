# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Independent evaluator of selection queries (docs/selection-queries.md) for face properties,
# written from the documentation, not from the Rust code. Exact rational arithmetic.
module Oracle
  module Query
    UNIT_MM = { "mm" => 1, "cm" => 10, "m" => 1000, "in" => Rational(254, 10), "ft" => Rational(3048, 10) }.freeze

    module_function

    # Area, normal and centre of a face of `body` (a SketchLinux::Element), exactly.
    def face_properties(body, face_ref)
      mesh = body.mesh
      pos = mesh["vertices"].to_h { |v| [v["id"], v["position"].map(&:to_r)] }
      ids = mesh["faces"].find { |f| f["id"] == face_ref["face"]["f"] }["vertices"]
      pts = ids.map { |i| pos.fetch(i) }
      # Newell's area vector: ½ Σ p_i × p_{i+1}.
      area_vec = pts.each_with_index.reduce([0, 0, 0]) do |acc, (p, i)|
        Vec.add(acc, Vec.cross(p, pts[(i + 1) % pts.size]))
      end.map { |c| c / 2 }
      area = Vec.length(area_vec)
      centre = pts.transpose.map { |c| c.sum / pts.size }
      normal = area_vec.map { |c| c / area }
      { "area" => area, "x" => centre[0], "y" => centre[1], "z" => centre[2],
        "normal.x" => normal[0], "normal.y" => normal[1], "normal.z" => normal[2] }
    end

    def matches?(text, props) = Parser.new(tokens(text)).expr.call(props)

    def tokens(text)
      out = []
      s = text.dup
      until s.strip.empty?
        s = s.lstrip
        rest = nil
        case s
        when /\A(-?\d+(?:[.,]\d+)?)\s*(mm|cm|m|in|ft)(²|³|\^\d)?/
          rest = $'
          power = { "²" => 2, "³" => 3 }[$3] || ($3 ? $3[1].to_i : 1)
          out << [:num, Rational($1.tr(",", ".")) * UNIT_MM.fetch($2)**power]
        when /\A(-?\d+(?:[.,]\d+)?)/
          rest = $'
          out << [:num, Rational($1.tr(",", "."))]
        when /\A(and|or|not)\b/i
          rest = $'
          out << [$1.downcase.to_sym]
        when /\A(<=|>=|==|!=|<|>)/
          rest = $'
          out << [:cmp, $1]
        when /\A([a-z_][\w.]*)/i
          rest = $'
          out << [:prop, $1.downcase.delete_prefix("face.")]
        when /\A([()])/
          rest = $'
          out << [$1.to_sym]
        else raise ArgumentError, "cannot read #{s}"
        end
        s = rest
      end
      out
    end

    # Recursive descent: or → and → not → comparison.
    class Parser
      def initialize(tokens)
        @t = tokens
      end

      def expr
        left = conj
        while peek == :or
          @t.shift
          a = left
          b = conj
          left = ->(p) { a.call(p) || b.call(p) }
        end
        left
      end

      def conj
        left = neg
        while peek == :and
          @t.shift
          a = left
          b = neg
          left = ->(p) { a.call(p) && b.call(p) }
        end
        left
      end

      def neg
        if peek == :not
          @t.shift
          inner = neg
          return ->(p) { !inner.call(p) }
        end
        if peek == :"("
          @t.shift
          e = expr
          @t.shift
          return e
        end
        prop = @t.shift[1]
        op = @t.shift[1]
        value = @t.shift[1]
        lambda do |p|
          x = p.fetch(prop)
          case op
          when "<" then x < value
          when "<=" then x <= value
          when ">" then x > value
          when ">=" then x >= value
          when "==" then x == value
          when "!=" then x != value
          end
        end
      end

      private

      def peek = @t.first&.first
    end
  end
end
