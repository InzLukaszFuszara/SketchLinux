# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
source "https://rubygems.org"

gem "sketchlinux", path: "ruby/sketchlinux"
gem "VisualBDD_AI", git: "https://github.com/InzLukaszFuszara/VisualBDD_AI",
                    ref: "3ea50e593dea730011c69ea7e4722de2c00009d0"
# Optional for VisualBDD_AI: its Claude API judge (VISUALBDD_AI_JUDGE=api).
gem "anthropic", "~> 2.19"

group :development do
  gem "rake-compiler", "~> 1.2"
  gem "rb_sys", "~> 0.9"
  gem "rubocop", "~> 1.81", require: false
  gem "rubocop-rake", "~> 0.7", require: false
end

group :test do
  gem "benchmark-ips", "~> 2.14"
  gem "bigdecimal"
  gem "chunky_png", "~> 1.4"
  gem "cucumber", "~> 9.2"
  # No longer a default gem from Ruby 4.0; cucumber 9 requires it.
  gem "logger"
  gem "rake", "~> 13.2"
  gem "rantly", "~> 2.0"
  gem "rspec", "~> 3.13"
  gem "tomlrb", "~> 2.0"
end
