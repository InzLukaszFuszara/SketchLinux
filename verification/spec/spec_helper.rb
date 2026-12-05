# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Encoding.default_external = Encoding::UTF_8
require "oracle"
require "rantly"
require "rantly/rspec_extensions"
require "tomlrb"
require "sketchlinux/native"

ENV["RANTLY_VERBOSE"] ||= "0"
# Fixed seed in CI for reproducibility; nightly runs set RANTLY_SEED to a fresh value.
srand(Integer(ENV.fetch("RANTLY_SEED", "20261205")))

FIXTURES = File.expand_path("../fixtures", __dir__)

module DifferentialHelpers
  def native!
    skip "native extension not built (bundle exec rake native)" unless SketchLinux::Native.available?
  end

  def expect_close(actual, expected, tol)
    expect(actual.size).to eq(expected.size)
    actual.zip(expected).each { |a, e| expect((Oracle::Vec.big(a) - Oracle::Vec.big(e)).abs).to be <= tol }
  end
end

RSpec.configure { |c| c.include DifferentialHelpers }
