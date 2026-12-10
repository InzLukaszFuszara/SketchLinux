# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # The default reviewer: Claude in the Claude Code chat. The judge writes the review request
  # (prompt.md) next to the screenshots and leaves the review to the chat, which reads the
  # images and writes review.txt; `visualbdd_ai verdict` then gives the result.
  class ChatJudge
    def mode = :chat

    # @return [nil] the review is pending until the chat writes it
    def review(sequence)
      sequence.save
      sequence.discard_review
      nil
    end
  end

  # Sends requests to the Claude API through the official `anthropic` gem (optional: add it to
  # your Gemfile) and returns `{"stop_reason", "text", "model"}`. Credentials come from
  # `ant auth login` or ANTHROPIC_API_KEY.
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
      rescue LoadError
        raise Error, "the API judge needs the anthropic gem: add gem \"anthropic\" to your Gemfile"
      end
    end
  end

  # The optional reviewer: Claude through the API. It sends the whole sequence in one request,
  # writes the answer to review.txt and returns the report.
  class ApiJudge
    DEFAULT_MODEL = "claude-opus-5-5".freeze

    attr_reader :model, :effort

    # @param transport [#call] takes the request parameters, returns {"stop_reason", "text"}
    # @param cache [ResponseCache, nil] keeps answers on disk
    def initialize(transport: ClaudeTransport.new, cache: nil, model: DEFAULT_MODEL, effort: "medium",
                   max_tokens: 16_000)
      @transport = transport
      @cache = cache
      @model = model
      @effort = effort
      @max_tokens = max_tokens
    end

    def mode = :api

    # @return [Report]
    def review(sequence)
      sequence.save
      sequence.discard_review
      params = request(sequence)
      reply = @cache ? @cache.fetch(params) { @transport.call(params) } : @transport.call(params)
      case reply["stop_reason"]
      when "refusal" then raise ReviewError, "the model declined to review #{sequence.title}"
      when "max_tokens" then raise ReviewError, "the review of #{sequence.title} was cut off (max_tokens)"
      end
      report = Report.parse(reply["text"])
      sequence.write_review(reply["text"])
      report
    end

    # The parameters of the request; public so tests and the cache can see them.
    def request(sequence)
      count = sequence.frames.count(&:file)
      content = Prompt.parts(sequence).map do |kind, value, text|
        case kind
        when :image then sequence.screenshot(value).to_content(images: count)
        when :snapshot then { type: "text", text: "Text snapshot:\n#{text}" }
        else { type: "text", text: value }
        end
      end
      {
        model: model,
        max_tokens: @max_tokens,
        system_: [{ type: "text", text: Prompt::INITIAL, cache_control: { type: "ephemeral" } }],
        messages: [{ role: "user", content: content }],
        output_config: { effort: effort }
      }
    end
  end
end
