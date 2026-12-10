# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  class CLI
    # The commands that write and run JSON plans: `convert` and `replay`.
    module Plans
      def convert(paths, out:, log:)
        raise Error, "convert needs feature files and --out DIR" if paths.empty? || out.nil?

        log ||= File.join(out, "conversion.log")
        converter = Converter.new(config: @config)
        plans = converter.convert(feature_files(paths), out: out, log: log)
        @out.puts("#{plans.size} plan(s) in #{out}; log: #{log}")
        converter.errors.each { |p| @err.puts(p) }
        converter.errors.empty? ? 0 : 1
      end

      def replay(path, only: nil)
        raise Error, "replay needs a plan or a sequence.json" unless path

        runner = Runner.new(config: @config)
        chosen = Runner.scenarios(path).select { |s| only.nil? || s["name"].include?(only) }
        failed = chosen.map { |scenario| replay_failed?(runner, scenario) }.any?
        failed ? 1 : 0
      end

      private

      def feature_files(paths)
        paths.flat_map { |p| File.directory?(p) ? Dir[File.join(p, "**", "*.feature")] : [p] }
      end

      # @return [Boolean] whether the scenario failed its review
      def replay_failed?(runner, scenario)
        sequence, report = runner.run(scenario)
        @out.puts("#{scenario["name"]}: #{report ? report.summary : "waiting for a review"} (#{sequence.dir})")
        report ? !report.passed?(strict: @config.strict) : false
      end
    end
  end
end
