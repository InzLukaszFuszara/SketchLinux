# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # The words the reviewer gets: the initial prompt, which defines the answer as [INFO],
  # [WARNING] and [ERROR] lines, and the review request of one sequence.
  module Prompt
    INITIAL = <<~TEXT.freeze
      You review a sequence of screenshots of a desktop application, taken while an automated
      BDD scenario drove it as a person would: image #0 shows the application after it started,
      and every next image was taken right after one mouse or keyboard operation, which is named
      next to the image. Judge the sequence as a careful person watching the screen would,
      against the behaviour the scenario describes, the expected results listed after particular
      images, and the preferred behaviours of the interface when they are given. Judge only what
      the images show; never assume what they do not show.

      Answer only with messages, one message per line. Every line starts with exactly one tag:
      [INFO] what the images show that agrees with the expected behaviour;
      [WARNING] something doubtful or confusing for a person, a preferred behaviour that is not
      followed but does not break the scenario, or a result the images do not show clearly;
      [ERROR] the images contradict the scenario or an expected result, an expected result is
      not visible at all, or a preferred behaviour is clearly broken.
      Begin each message with the images it is about, e.g. "#2:" or "#3-#5:". Describe every
      image in order, at least one message per image, and say how it changed from the image
      before. Then give one message for each expected result and one for each preferred
      behaviour that is not followed (name its ID, e.g. "PB-10"). No other text: no heading, no
      summary, no lists and no Markdown.
    TEXT

    module_function

    # The review request of a sequence: [:text, String] and [:image, Frame] parts in order.
    def parts(sequence)
      parts = [[:text, intro(sequence)]]
      sequence.frames.each do |frame|
        parts << [:text, "Image ##{frame.index}: #{frame.action}"]
        parts << [:image, frame]
      end
      parts << [:text, closing(sequence)]
      parts
    end

    def intro(sequence)
      scenario = sequence.scenario || "Scenario: #{sequence.title}"
      "#{scenario}\n\nThe sequence has #{sequence.frames.size} images."
    end

    def closing(sequence)
      text = +""
      unless sequence.expectations.empty?
        text << "Expected results:\n"
        sequence.expectations.each { |e| text << "- from image ##{e.after}: #{e.text}\n" }
      end
      text << "\nPreferred behaviours of the interface:\n#{sequence.behaviours}\n" if sequence.behaviours
      text << "\nReview the sequence now, in [INFO], [WARNING] and [ERROR] lines only."
      text.strip
    end

    # The request written out for a reviewer in the Claude Code chat.
    def markdown(sequence)
      body = parts(sequence).map do |kind, value|
        kind == :image ? "![image ##{value.index}](#{value.file})\n\nFile: `#{value.file}`" : value
      end
      <<~MD
        # Visual review: #{sequence.title}

        Read this file, then read every image file below in order (#0 first) and look at it.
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
