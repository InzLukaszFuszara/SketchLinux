# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # Native Rust extension (`sketch-core`); see ROADMAP §6.3.
  module Native
    # True when the compiled extension could be loaded.
    def self.available? = const_defined?(:VERSION, false)
  end
end

begin
  # Precompiled ("fat") gems carry one binary per Ruby minor version; source builds one.
  require_relative "#{RUBY_VERSION[/\A\d+\.\d+/]}/sketchlinux_native"
rescue LoadError
  begin
    require_relative "sketchlinux_native"
  rescue LoadError
    # Not compiled yet: run `bundle exec rake native`.
  end
end
