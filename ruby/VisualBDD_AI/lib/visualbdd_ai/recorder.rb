# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Performs operations (see Steps) on an application and, after every mouse or keyboard
  # operation, adds to the sequence what the scenario's mode asks for: a screenshot, a text
  # snapshot of the window, or both. Every operation is kept in the sequence, so that the run can
  # be replayed from its sequence.json.
  class Recorder
    attr_reader :sequence

    # @param application [Application] a started application
    # @param targets [Targets] named points of the window
    # @param settle [Float] seconds to let the window redraw before the snapshot
    # @param text_probe [#call, nil] takes the application, returns the window as text
    def initialize(application, sequence, targets: Targets.new, settle: 1.0, text_probe: nil)
      @app = application
      @sequence = sequence
      @targets = targets
      @settle = settle
      @text_probe = text_probe
      return unless Modes.texts?(sequence.mode) && text_probe.nil?

      raise Error, "the #{sequence.mode} mode needs a text probe (VisualBDD_AI.configure { |c| c.text_probe = … })"
    end

    # The first snapshot: the application as it started. `env` is kept for a replay.
    def start(env: {}, step: nil)
      @sequence.steps << { "op" => "start", "env" => env, "step" => step }.compact
      snapshot("the application after it started")
    end

    # Performs one operation; `step` is the Gherkin step it came from.
    def perform(op, step: nil)
      op = Ops.resolve(op, @targets)
      @sequence.steps << op.merge("step" => step).compact
      case op["op"]
      when "expect" then @sequence.expect(op.fetch("text"))
      when "behaviours" then @sequence.check_behaviours = true
      when "start" then raise Error, "the application is already started"
      else
        act(op)
        @app.settle(@settle)
        snapshot(Ops.describe(op))
      end
    end

    private

    def act(op)
      mouse = @app.mouse
      case op["op"]
      when "click" then mouse.click(*op["at"], button: op["button"].to_sym, count: op["count"])
      when "long_press" then mouse.long_press(*op["at"], button: op["button"].to_sym, seconds: op["seconds"])
      when "drag" then mouse.drag(op["from_at"], op["to_at"], button: op["button"].to_sym)
      when "scroll" then mouse.scroll(*op["at"], notches: op["notches"], direction: op["direction"].to_sym)
      when "type" then @app.keyboard.type(op["text"])
      when "press" then @app.keyboard.press(op["key"])
      end
    end

    def snapshot(action)
      image = @app.screen.capture if Modes.images?(@sequence.mode)
      text = @text_probe.call(@app).to_s if Modes.texts?(@sequence.mode)
      @sequence.add(action: action, screenshot: image, text: text)
    end
  end
end
