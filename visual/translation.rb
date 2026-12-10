# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Which scenarios of the BDD suite (features/) have a visual version (visual/features/), and
# why the others have none (visual/translation.yml). Writes the translation log:
#
#   bundle exec ruby visual/translation.rb features/visual/plans/translation.log
#
# Exits 1 when a BDD scenario has neither a visual version nor a reason, or when a visual
# scenario names a source that does not exist.
require "gherkin"
require "yaml"

module SketchLinuxTranslation
  ROOT = File.expand_path("..", __dir__)
  SOURCE = /\A\s*Translated from (\S+\.feature): (.+?)\s*\z/
  Scenario = Data.define(:file, :line, :name, :description)

  module_function

  # @return [Array<Scenario>] the scenarios and outlines of the feature files (an outline once)
  def scenarios(glob)
    Dir.chdir(ROOT) do
      Dir[glob].flat_map do |file|
        source = File.read(file, encoding: "UTF-8")
        doc = Gherkin.from_source(file, source, include_source: false, include_gherkin_document: true,
                                                include_pickles: false).filter_map(&:gherkin_document).first
        feature = doc&.feature or next []
        feature.children.flat_map { |c| c.rule ? c.rule.children : [c] }.filter_map(&:scenario).map do |s|
          Scenario.new(file: file, line: s.location.line, name: s.name, description: s.description.to_s)
        end
      end
    end
  end

  # @return [Array(Array<String>, Integer)] the log lines and the number of errors
  def report(reasons)
    bdd = scenarios("features/*.feature")
    visual = scenarios("visual/features/*.feature")
    known = bdd.to_h { |s| [[s.file, s.name], s] }
    sources = Hash.new { |h, k| h[k] = [] }
    errors = []
    visual.each do |v|
      v.description.each_line.filter_map { |l| SOURCE.match(l) }.each do |m|
        key = [m[1], m[2]]
        next sources[key] << v if known.key?(key)

        errors << "ERROR      #{v.file}:#{v.line} [#{v.name}] names a BDD scenario that does not exist: " \
                  "#{m[1]}: #{m[2]}"
      end
    end
    lines = bdd.map do |s|
      at = "#{s.file}:#{s.line} [#{s.name}]"
      found = sources[[s.file, s.name]]
      next "TRANSLATED #{at} -> #{found.map { |v| "#{v.file}:#{v.line} [#{v.name}]" }.join("; ")}" if found.any?

      entry = reasons[s.file]
      reason = entry && (entry.fetch("scenarios", {})[s.name] || entry["reason"])
      next "SKIPPED    #{at} #{reason}" if reason

      errors << "ERROR      #{at} has no visual version and no reason in visual/translation.yml"
      nil
    end.compact
    count = ->(word) { lines.count { |l| l.start_with?(word) } }
    with_source = visual.count { |v| v.description.each_line.any?(SOURCE) }
    summary = "#{bdd.size} BDD scenario(s): #{count.call("TRANSLATED")} translated into #{with_source} visual " \
              "scenario(s), #{count.call("SKIPPED")} skipped with a reason; #{errors.size} error(s)"
    [["# Translation of the BDD suite into visual scenarios", *lines, *errors, summary], errors.size]
  end

  def write(log)
    lines, errors = report(YAML.safe_load_file(File.join(ROOT, "visual/translation.yml")))
    File.write(log, "#{lines.join("\n")}\n")
    warn(lines.grep(/\AERROR/).join("\n")) if errors.positive?
    errors
  end
end

exit(SketchLinuxTranslation.write(ARGV.fetch(0)).zero? ? 0 : 1) if $PROGRAM_NAME == __FILE__
