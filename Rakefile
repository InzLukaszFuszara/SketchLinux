# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "fileutils"
require "rbconfig"
require "tmpdir"

NATIVE_DIR = "ruby/sketchlinux/lib/sketchlinux".freeze

desc "Build the native Rust extension of the gem for development"
task :native do
  sh "cargo build --release -p sketchlinux_native"
  FileUtils.cp("target/release/libsketchlinux_native.so",
               File.join(NATIVE_DIR, "sketchlinux_native.#{RbConfig::CONFIG["DLEXT"]}"))
end

desc "Build the program used by the BDD suite"
task :program do
  sh "cargo build -p sketch-app"
end

desc "Run the BDD suite against the real program (English, then Polish @i18n)"
# The plane steps compare the Ruby API with the native extension (ROADMAP §6.3).
task bdd: %i[program native] do
  sh "bundle exec cucumber"
  sh({ "SKETCHLINUX_LOCALE" => "pl" }, "bundle exec cucumber --profile pl")
end

namespace :gem do
  desc "Stage the standalone gem sources in pkg/gem-stage"
  task :stage do
    Dir.chdir("ruby/sketchlinux") { sh "bundle exec rake stage" }
  end

  desc "Build the precompiled gem for this platform and the source gem into pkg/"
  task build: :stage do
    gemfile = File.expand_path("Gemfile", __dir__)
    Dir.chdir("pkg/gem-stage") do
      sh({ "BUNDLE_GEMFILE" => gemfile }, "bundle exec rake native gem")
    end
    FileUtils.mkdir_p("pkg")
    FileUtils.cp(Dir["pkg/gem-stage/pkg/*.gem"], "pkg")
    puts Dir["pkg/*.gem"]
  end
end

namespace :spec do
  desc "Unit tests of the gem's Ruby API against a fake RPC client (no program needed)"
  task :gem do
    sh "bundle exec rspec --default-path ruby/sketchlinux/spec -I ruby/sketchlinux/spec"
  end

  desc "Unit tests of the VisualBDD_AI gem (offline: a fake mouse backend and a fake Claude)"
  task :visual do
    Dir.chdir(Gem.loaded_specs.fetch("VisualBDD_AI").full_gem_path) { sh "bundle exec rspec" }
  end
end

# Opt-in: drives the real window with the mouse, takes a screenshot after every operation and
# leaves each sequence for review in the Claude Code chat (skill visual-review), or reviews it
# through the Claude API with VISUALBDD_AI_JUDGE=api. Needs a display (e.g. Xvfb), xdotool
# and ImageMagick.
desc "Visual BDD scenarios (VisualBDD_AI): screenshot sequences reviewed by Claude (opt-in)"
task visual: :program do
  sh "bundle exec cucumber --profile visual"
  sh "bundle exec visualbdd_ai verdict artifacts/visual" do |ok, status|
    next if ok

    abort "visual review failed" unless status.exitstatus == 2

    puts "Sequences wait for a review: ask Claude Code to review them (skill visual-review)."
  end
end

# The JSON plans of the visual scenarios, next to the BDD suite in features/visual/plans: the
# mouse and keyboard operations of every scenario and its review mode (text, visual or
# visual+text), for `visualbdd_ai replay`. conversion.log lists the problems of the conversion;
# translation.log says which BDD scenarios have a visual version and why the others have none
# (visual/translation.yml).
VISUAL_PLANS = "features/visual/plans".freeze

def write_visual_plans(dir)
  sh "bundle exec visualbdd_ai convert visual/features --config visual/visualbdd_ai.rb --out #{dir}"
  sh "bundle exec ruby visual/translation.rb #{File.join(dir, "translation.log")}"
end

namespace :visual do
  desc "Convert the visual feature files to JSON plans in #{VISUAL_PLANS}, with the logs"
  task :convert do
    write_visual_plans(VISUAL_PLANS)
  end

  desc "Check that #{VISUAL_PLANS} matches the feature files (no display needed)"
  task :plans do
    Dir.mktmpdir do |dir|
      write_visual_plans(dir)
      stale = (Dir.children(dir) | Dir.children(VISUAL_PLANS)).reject do |f|
        File.exist?(File.join(VISUAL_PLANS, f)) && File.exist?(File.join(dir, f)) &&
          FileUtils.identical?(File.join(dir, f), File.join(VISUAL_PLANS, f))
      end
      abort "#{VISUAL_PLANS} is out of date (#{stale.join(", ")}): run `rake visual:convert`" unless stale.empty?
    end
  end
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
      abort "msgfmt failed for #{lang}: #{stats}" unless Process.last_status.success?
      abort "po/#{lang}.po is incomplete: #{stats}" if stats =~ /untranslated|fuzzy/
      puts "#{lang}: #{stats.strip}"
    end
  end
end

desc "Benchmarks: criterion (Rust) and native-vs-Ruby speed-ups with targets (ROADMAP §6.3)"
task bench: :native do
  sh "bundle exec ruby -Iruby/sketchlinux/lib benchmarks/native_vs_ruby.rb"
  next if ENV["SKIP_CRITERION"] == "1"

  sh "cargo bench -p sketch-core --bench geometry -- --quick"
  sh "cargo bench -p sketch-doc --bench selection"
  sh "cargo bench -p sketch-render --bench frame"
  # Targets of the roadmap; BENCH_STRICT=1 (nightly) fails when one is missed.
  sh "ruby scripts/check-criterion.rb" do |ok, _|
    abort "criterion targets missed" if !ok && ENV["BENCH_STRICT"] == "1"
  end
end

begin
  require "rubocop/rake_task"
  desc "Check the style of every Ruby file (configured in .rubocop.yml)"
  RuboCop::RakeTask.new
rescue LoadError
  desc "Check the style of every Ruby file (needs the development gems: bundle install)"
  task(:rubocop) { abort "RuboCop is not installed: run bundle install" }
end

task default: %i[rubocop spec:gem spec:visual visual:plans i18n:check bdd verify:math]
