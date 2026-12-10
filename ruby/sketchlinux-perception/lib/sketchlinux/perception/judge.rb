# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "json"

module SketchLinux
  module Perception
    # Sends requests to Claude through the official `anthropic` gem and returns the parts the
    # judge needs: `{"stop_reason", "text", "model"}`. Credentials come from `ant auth login`
    # or ANTHROPIC_API_KEY.
    class ClaudeTransport
      # Lets the API answer with another model when the requested one is overloaded.
      FALLBACK_BETA = "server-side-fallback-2026-07-01".freeze

      def initialize(client: nil)
        @client = client
      end

      def call(params)
        message = client.beta.messages.create(**params, betas: [FALLBACK_BETA], fallbacks: :default)
        text = message.content.select { |block| block.type.to_s == "text" }.map(&:text).join
        { "stop_reason" => message.stop_reason.to_s, "text" => text, "model" => message.model.to_s }
      end

      private

      def client
        @client ||= begin
          require "anthropic"
          Anthropic::Client.new
        end
      end
    end

    # What the judge saw: `verdict` is "pass", "fail" or "unsure"; `violated` lists the IDs of
    # preferred behaviours the screenshot breaks.
    Verdict = Data.define(:verdict, :observations, :violated, :reason) do
      def pass? = verdict == "pass"

      def to_s
        lines = ["Verdict: #{verdict}", "Seen: #{observations}", "Why: #{reason}"]
        lines << "Broken behaviours: #{violated.join(", ")}" unless violated.empty?
        lines.join("\n")
      end
    end

    # JSON schemas of the judge's answers (structured outputs).
    module Schemas
      LOCATE = {
        type: "object",
        properties: {
          found: { type: "boolean" },
          x: { type: "integer" },
          y: { type: "integer" },
          explanation: { type: "string" }
        },
        required: %w[found x y explanation],
        additionalProperties: false
      }.freeze

      ASSESS = {
        type: "object",
        properties: {
          verdict: { type: "string", enum: %w[pass fail unsure] },
          observations: { type: "string" },
          violated: { type: "array", items: { type: "string" } },
          reason: { type: "string" }
        },
        required: %w[verdict observations violated reason],
        additionalProperties: false
      }.freeze
    end

    # Asks Claude to look at screenshots as a careful person would: to find what a step
    # describes ("the red arrow of the gizmo") and to judge whether the screen shows what a
    # scenario expects and follows the preferred behaviours.
    class Judge
      DEFAULT_MODEL = "claude-opus-5-5".freeze

      SYSTEM = <<~TEXT.freeze
        You are a careful human tester of SketchLinux, a GTK 4 / libadwaita desktop program for
        3D modelling. You judge only what a person could see on the screenshots you are given:
        do not assume anything that is not visible, and say "unsure" when a picture does not
        show enough to decide. The window has a ribbon of tabs at the top, a 3D view in the
        middle, side panels and a status bar. In the 3D view the gizmo has red, green and blue
        arrows and rings for the U, W and N axes; the handle under the pointer is amber.
        Coordinates are pixels of the image as you see it, with 0, 0 at the top-left corner.
      TEXT

      attr_reader :model, :effort

      # @param transport [#call] takes the request parameters, returns {"stop_reason", "text"}
      # @param cache [ResponseCache, nil] keeps answers on disk
      def initialize(transport: ClaudeTransport.new, cache: nil,
                     model: ENV.fetch("SKETCHLINUX_PERCEPTION_MODEL", DEFAULT_MODEL),
                     effort: ENV.fetch("SKETCHLINUX_PERCEPTION_EFFORT", "medium"), max_tokens: 16_000)
        @transport = transport
        @cache = cache
        @model = model
        @effort = effort
        @max_tokens = max_tokens
      end

      # Finds the element a description names.
      # @return [Array(Integer, Integer)] its centre in window pixels
      # @raise [NotFound] when the screenshot does not show it
      def locate(screenshot, description, scenario: nil)
        w, h = screenshot.model_size
        content = [
          screenshot.to_content,
          text(<<~TEXT)
            #{context(scenario)}The screenshot is #{w} x #{h} pixels. Find this element: "#{description}".
            Give the pixel a person would click or start a drag at. When the description names a
            point relative to something ("150 pixels further along the red arrow"), work it out
            from what you see. If nothing on the screenshot matches, set found to false.
          TEXT
        ]
        answer = ask(content, Schemas::LOCATE)
        raise NotFound, "the screen shows no #{description}: #{answer["explanation"]}" unless answer["found"]

        screenshot.from_model(answer["x"].clamp(0, w - 1), answer["y"].clamp(0, h - 1))
      end

      # Judges whether the screen shows what a scenario expects.
      # @param before [Screenshot, nil] the screen before the last action, to compare with
      # @param after [Screenshot] the screen now
      # @param expectation [String, nil] what should be seen; nil checks only the behaviours
      # @param behaviours [Behaviours, nil] preferred behaviours to check as well
      # @return [Verdict]
      def assess(after:, before: nil, expectation: nil, scenario: nil, behaviours: nil)
        content = []
        if before
          content << text("The screen before the last action:")
          content << before.to_content
        end
        content << text(before ? "The screen now:" : "The screen:")
        content << after.to_content
        content << text(assessment(expectation, scenario, behaviours))
        answer = ask(content, Schemas::ASSESS)
        Verdict.new(verdict: answer["verdict"], observations: answer["observations"],
                    violated: Array(answer["violated"]), reason: answer["reason"])
      end

      # The parameters of one request; public so tests and the cache can see them.
      def request(content, schema)
        {
          model: model,
          max_tokens: @max_tokens,
          system_: [{ type: "text", text: SYSTEM, cache_control: { type: "ephemeral" } }],
          messages: [{ role: "user", content: content }],
          output_config: { effort: effort, format: { type: "json_schema", schema: schema } }
        }
      end

      private

      def ask(content, schema)
        params = request(content, schema)
        reply = @cache ? @cache.fetch(params) { @transport.call(params) } : @transport.call(params)
        case reply["stop_reason"]
        when "refusal" then raise JudgeError, "the model declined to judge this screenshot"
        when "max_tokens" then raise JudgeError, "the answer was cut off (max_tokens)"
        end
        JSON.parse(reply["text"])
      rescue JSON::ParserError => e
        raise JudgeError, "the model's answer is not the expected JSON: #{e.message}"
      end

      def text(value) = { type: "text", text: value }

      def context(scenario) = scenario ? "The test scenario:\n#{scenario}\n\n" : ""

      def assessment(expectation, scenario, behaviours)
        parts = [context(scenario).strip]
        if expectation
          parts << "Does the screen show this? \"#{expectation}\" Answer pass only if a person would " \
                   "agree from the screenshots; fail if it clearly does not; unsure if they cannot tell."
        end
        if behaviours
          parts << "Check the screen against these preferred behaviours of the interface. Put the ID " \
                   "of every behaviour the screen clearly breaks in violated; a broken behaviour " \
                   "makes the verdict fail. Ignore behaviours the screen cannot show.\n#{behaviours.to_prompt}"
        end
        parts << "Describe in observations what you see that matters for the answer."
        parts.reject(&:empty?).join("\n\n")
      end
    end
  end
end
