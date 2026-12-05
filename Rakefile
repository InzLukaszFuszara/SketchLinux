# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "fileutils"
require "rbconfig"

NATIVE_DIR = "ruby/sketchlinux/lib/sketchlinux"

desc "Build the native Rust extension of the gem for development"
task :native do
  sh "cargo build --release -p sketchlinux_native"
  FileUtils.cp("target/release/libsketchlinux_native.so",
               File.join(NATIVE_DIR, "sketchlinux_native.#{RbConfig::CONFIG['DLEXT']}"))
end

desc "Build the program used by the BDD suite"
task :program do
  sh "cargo build -p sketch-app"
end

desc "Run the BDD suite against the real program (English, then Polish @i18n)"
task bdd: :program do
  sh "bundle exec cucumber"
  sh({ "SKETCHLINUX_LOCALE" => "pl" }, "bundle exec cucumber --profile pl")
end

namespace :verify do
  desc "Independent mathematical verification (oracle, properties, differential tests)"
  task math: :native do
    sh "bundle exec rspec --default-path verification/spec -I verification"
    ruby "verification/formula_coverage.rb"
  end
end

namespace :i18n do
  desc "Fail if a catalogue in po/LINGUAS has untranslated or fuzzy messages"
  task :check do
    File.read("po/LINGUAS").split.each do |lang|
      stats = `msgfmt --check --statistics -o /dev/null po/#{lang}.po 2>&1`
      abort "msgfmt failed for #{lang}: #{stats}" unless $?.success?
      abort "po/#{lang}.po is incomplete: #{stats}" if stats =~ /untranslated|fuzzy/
      puts "#{lang}: #{stats.strip}"
    end
  end
end

task default: %i[i18n:check bdd verify:math]
