# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # The words the reviewer gets: the initial prompt, which defines the answer as [INFO],
  # [WARNING] and [ERROR] lines, and the review request of one sequence.
  module Prompt
    INITIAL = <<~TEXT.freeze
      You review a sequence of snapshots of a desktop application, taken while an automated BDD
      scenario drove it as a person would. Snapshot #0 shows the application after it started,
      and every next snapshot was taken right after one mouse or keyboard operation, which is
      named next to it. A snapshot is a screenshot, a text snapshot (the texts and controls the
      window shows, as text; after #0 only the lines that changed, in order: "+" added, "-"
      removed, each after the unchanged line before it, and "…" for unchanged lines left out),
      or both. Judge the sequence as a careful person watching the screen would, against the
      behaviour the scenario describes, the expected results listed after particular snapshots,
      and the preferred behaviours of the interface when they are given. Judge only what the
      snapshots show; never assume what they do not show.

      A failure can lie in the application or in the test tool that drove it. When the
      snapshots suggest that an operation did not happen as named (the pointer missed the
      control it names, nothing at all changed where something should have, a snapshot looks
      taken before the window finished drawing, or a text snapshot contradicts its screenshot),
      say so in the [ERROR] line and name the test tool as the likely cause, e.g. "#2: the
      click at (334, 114) hit no button; likely a test-tool problem (wrong target)". Otherwise
      the [ERROR] is about the application.

      Answer only with messages, one message per line. Every line starts with exactly one tag:
      [INFO] what the snapshots show that agrees with the expected behaviour;
      [WARNING] something doubtful or confusing for a person, a preferred behaviour that is not
      followed but does not break the scenario, or a result the snapshots do not show clearly;
      [ERROR] the snapshots contradict the scenario or an expected result, an expected result
      is not shown at all, or a preferred behaviour is clearly broken.
      Begin each message with the snapshots it is about, e.g. "#2:" or "#3-#5:". Describe every
      snapshot in order, at least one message per snapshot, and say how it changed from the one
      before. Then give one message for each expected result and one for each preferred
      behaviour that is not followed (name its ID, e.g. "PB-10"). No other text: no heading, no
      summary, no lists and no Markdown.
    TEXT

    KINDS = {
      Modes::VISUAL => "screenshots",
      Modes::TEXT => "text snapshots (no screenshots)",
      Modes::BOTH => "screenshots, each with a text snapshot"
    }.freeze

    module_function

    # The review request of a sequence: [:text, String], [:image, Frame] and
    # [:snapshot, Frame, String] parts in order.
    def parts(sequence)
      parts = [[:text, intro(sequence)]]
      previous = nil
      sequence.frames.each do |frame|
        parts << [:text, "Snapshot ##{frame.index}: #{frame.action}"]
        parts << [:image, frame] if frame.file
        next unless frame.text_file

        current = sequence.text(frame).chomp
        parts << [:snapshot, frame, previous ? diff(previous, current) : current]
        previous = current
      end
      parts << [:text, closing(sequence)]
      parts
    end

    def intro(sequence)
      scenario = sequence.scenario || "Scenario: #{sequence.title}"
      "#{scenario}\n\nThe sequence has #{sequence.frames.size} snapshots: #{KINDS.fetch(sequence.mode)}."
    end

    def closing(sequence)
      text = +""
      unless sequence.expectations.empty?
        text << "Expected results:\n"
        sequence.expectations.each { |e| text << "- from snapshot ##{e.after}: #{e.text}\n" }
      end
      if sequence.check_behaviours && sequence.behaviours
        text << "\nPreferred behaviours of the interface:\n#{sequence.behaviours}\n"
      end
      text << "\nReview the sequence now, in [INFO], [WARNING] and [ERROR] lines only."
      text.strip
    end

    # The lines that changed from `before` to `after`, in order: "- " removed, "+ " added, each
    # change after the unchanged line before it ("  "), and "  …" for unchanged lines left out.
    def diff(before, after)
      edits = Diff.edits(before.lines(chomp: true), after.lines(chomp: true))
      return "(no change in the text)" if edits.all? { |op, _| op == " " }

      Diff.hunks(edits).join("\n")
    end

    # The request written out for a reviewer in the Claude Code chat.
    def markdown(sequence)
      body = parts(sequence).map do |kind, value, text|
        case kind
        when :image then "![snapshot ##{value.index}](#{value.file})\n\nScreenshot: `#{value.file}`"
        when :snapshot then "Text snapshot (`#{value.text_file}`):\n\n```text\n#{text}\n```"
        else value
        end
      end
      <<~MD
        # Visual review: #{sequence.title}

        Read this file, then read every screenshot it names in order (#0 first) and look at it.
        Write your answer to `#{Sequence::REVIEW}` in this folder: only the lines the
        instructions ask for. Then run `visualbdd_ai verdict` on the folder.

        ## Instructions

        #{INITIAL}
        ## Review request

        #{body.join("\n\n")}
      MD
    end
  end
end
