# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  class CLI
    # The commands that read and write reviews: `pending`, `verdict` and `judge`.
    module Reviews
      def pending(root)
        waiting = Sequence.all(root).reject(&:reviewed?)
        waiting.each { |s| @out.puts(File.join(s.dir, Sequence::PROMPT)) }
        @err.puts("#{waiting.size} sequence(s) wait for a review")
        0
      end

      def verdict(root, strict: false)
        sequences = Sequence.all(root)
        return missing(root) if sequences.empty?

        counts = Hash.new(0)
        sequences.each { |s| counts[show(s, strict)] += 1 }
        @out.puts("\n#{counts[:passed]} passed, #{counts[:failed]} failed, #{counts[:pending]} waiting for a review")
        return 1 if counts[:failed].positive?

        counts[:pending].positive? ? 2 : 0
      end

      def judge(root, all: false)
        judge = ApiJudge.new(cache: @config.cache, model: @config.model, effort: @config.effort)
        Sequence.all(root).each do |sequence|
          next if sequence.reviewed? && !all

          @err.puts("reviewing #{sequence.dir} …")
          judge.review(sequence)
        end
        verdict(root, strict: @config.strict)
      end

      private

      def missing(root)
        @err.puts("no sequences in #{root}: run the visual scenarios first")
        2
      end

      def show(sequence, strict)
        return status(sequence, :pending, "waiting for a review: #{File.join(sequence.dir, Sequence::PROMPT)}") \
          unless sequence.reviewed?

        report = sequence.report
        passed = report.passed?(strict: strict)
        status(sequence, passed ? :passed : :failed, report.summary)
        (passed ? report.warnings : report.errors + report.warnings).each { |m| @out.puts("    #{m}") }
        passed ? :passed : :failed
      rescue ReviewError => e
        status(sequence, :failed, e.message)
      end

      def status(sequence, state, detail)
        @out.puts("#{state.to_s.upcase.ljust(8)} #{sequence.title} — #{detail}")
        state
      end
    end
  end
end
