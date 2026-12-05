# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
ParameterType(
  name: "vector",
  regexp: /\((-?\d+(?:\.\d+)?), (-?\d+(?:\.\d+)?), (-?\d+(?:\.\d+)?)\)/,
  transformer: ->(x, y, z) { [x.to_f, y.to_f, z.to_f] }
)

ParameterType(
  name: "axis",
  regexp: /[+-][XYZ]/,
  transformer: lambda { |s|
    v = { "X" => [1.0, 0.0, 0.0], "Y" => [0.0, 1.0, 0.0], "Z" => [0.0, 0.0, 1.0] }.fetch(s[1])
    s[0] == "-" ? v.map(&:-@) : v
  }
)

RSpec::Matchers.define :be_close_to_vector do |expected, tolerance|
  match do |actual|
    actual.size == expected.size &&
      actual.zip(expected).all? { |a, e| (a - e).abs <= tolerance }
  end
  failure_message { |actual| "expected #{actual.inspect} to be within #{tolerance} of #{expected.inspect}" }
end
