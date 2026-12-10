# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
# Tasks for working on the gem on its own; in the SketchLinux repository use `rake spec:visual`.
desc "Unit tests (offline: a fake mouse backend and a fake Claude)"
task :spec do
  sh "rspec"
end

desc "Check the style"
task :rubocop do
  sh "rubocop"
end

task default: %i[rubocop spec]
