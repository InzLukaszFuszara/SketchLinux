# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # The step vocabulary of visual scenarios. One list serves both Cucumber (the step
  # definitions) and the converter of feature files to JSON plans: every step becomes one or more
  # operations, plain Hashes that JSON keeps as they are:
  #
  #   {"op" => "start", "env" => {…}}
  #   {"op" => "click", "target" => "the Modify tab", "button" => "left", "count" => 1}
  #   {"op" => "long_press", "target" => …, "button" => …, "seconds" => 1.5}
  #   {"op" => "drag", "from" => …, "to" => … | "offset" => [dx, dy], "button" => …}
  #   {"op" => "scroll", "target" => …, "direction" => "up", "notches" => 5}
  #   {"op" => "type", "text" => "25"}, {"op" => "press", "key" => "Return"}
  #   {"op" => "expect", "text" => …}, {"op" => "behaviours"}
  #
  # Ops.resolve adds the window pixels of each target ("at", "from_at", "to_at").
  module Steps
    Q = '"([^"]*)"'.freeze
    BUTTON = "(left|right|middle)".freeze
    OFFSETS = { "to the right" => [1, 0], "to the left" => [-1, 0], "up" => [0, -1], "down" => [0, 1] }.freeze

    Entry = Data.define(:pattern, :builder) do
      def match(text) = pattern.match(text)
    end

    module_function

    def entry(pattern, &builder) = Entry.new(pattern: pattern, builder: builder)

    def click(target, button = "left", count = 1)
      { "op" => "click", "target" => target, "button" => button,
        "count" => count }
    end

    # The steps every suite has; projects add their own start steps (Configuration#start_step).
    def builtin
      @builtin ||= (start_steps + click_steps + gesture_steps + keyboard_steps + review_steps).freeze
    end

    def start_steps
      [entry(/\Athe application is started\z/) { |_m, _t| [{ "op" => "start", "env" => {} }] },
       entry(/\Athe application is started with:\z/) do |_m, table|
         raise Error, "the step needs a table of variables" unless table

         [{ "op" => "start", "env" => table.to_h { |row| [row.fetch(0), row.fetch(1)] } }]
       end]
    end

    def click_steps
      [entry(/\AI click #{Q}\z/) { |m, _| [click(m[1])] },
       entry(/\AI double-click #{Q}\z/) { |m, _| [click(m[1], "left", 2)] },
       entry(/\AI right-click #{Q}\z/) { |m, _| [click(m[1], "right")] },
       entry(/\AI middle-click #{Q}\z/) { |m, _| [click(m[1], "middle")] }]
    end

    def gesture_steps
      [entry(/\AI long-press #{Q} with the #{BUTTON} button(?: for (\d+(?:\.\d+)?) seconds)?\z/) do |m, _|
        seconds = m[3] ? m[3].to_f : Mouse::LONG_PRESS_SECONDS
        [{ "op" => "long_press", "target" => m[1], "button" => m[2], "seconds" => seconds }]
      end,
       entry(/\AI drag from #{Q} to #{Q} with the #{BUTTON} button\z/) do |m, _|
         [{ "op" => "drag", "from" => m[1], "to" => m[2], "button" => m[3] }]
       end,
       entry(/\AI drag #{Q} (\d+) pixels (to the right|to the left|up|down) with the #{BUTTON} button\z/) do |m, _|
         dx, dy = OFFSETS.fetch(m[3])
         [{ "op" => "drag", "from" => m[1], "offset" => [dx * m[2].to_i, dy * m[2].to_i], "button" => m[4] }]
       end,
       entry(/\AI turn the wheel (up|down) (\d+) times? over #{Q}\z/) do |m, _|
         [{ "op" => "scroll", "target" => m[3], "direction" => m[1], "notches" => m[2].to_i }]
       end]
    end

    def keyboard_steps
      [entry(/\AI type #{Q} into #{Q}\z/) do |m, _|
        [click(m[2], "left", 3), { "op" => "type", "text" => m[1] }, { "op" => "press", "key" => "Return" }]
      end,
       entry(/\AI type #{Q} and press Enter\z/) do |m, _|
         [{ "op" => "type", "text" => m[1] }, { "op" => "press", "key" => "Return" }]
       end]
    end

    def review_steps
      [entry(/\Athe screen should show #{Q}\z/) { |m, _| [{ "op" => "expect", "text" => m[1] }] },
       entry(/\Athe sequence should follow the preferred behaviours\z/) { |_m, _| [{ "op" => "behaviours" }] }]
    end
  end

  # Checks and completes operations.
  module Ops
    ACTIONS = %w[click long_press drag scroll type press].freeze
    KINDS = (%w[start expect behaviours] + ACTIONS).freeze

    module_function

    # Adds the window pixels of the op's targets; raises UnknownTarget or ForbiddenKey.
    def resolve(op, targets)
      op = op.dup
      case op.fetch("op")
      when "click", "long_press", "scroll" then op["at"] ||= targets.resolve(op.fetch("target"))
      when "drag" then resolve_drag(op, targets)
      when "type" then check_text(op.fetch("text"))
      when "press" then check_key(op.fetch("key"))
      when *KINDS then nil
      else raise Error, "unknown operation #{op["op"].inspect}"
      end
      op
    end

    def resolve_drag(op, targets)
      op["from_at"] ||= targets.resolve(op.fetch("from"))
      op["to_at"] ||= if op["offset"]
                        op["from_at"].zip(op["offset"]).map(&:sum)
                      else
                        targets.resolve(op.fetch("to"))
                      end
    end

    def check_text(text)
      raise ForbiddenKey, "only printable text can be typed, not #{text.inspect}" unless Keyboard.allowed_text?(text)
    end

    def check_key(key)
      raise ForbiddenKey, "#{key} is not needed to enter a value" unless Keyboard::ALLOWED_KEYS.include?(key)
    end

    def action?(op) = ACTIONS.include?(op["op"])

    # What a person would call the operation, with the pixels it used.
    def describe(op)
      case op["op"]
      when "click"
        name = { 1 => "click", 2 => "double-click", 3 => "triple-click" }.fetch(op["count"], "#{op["count"]} clicks")
        "#{op["button"]}-button #{name} on #{place(op["target"], op["at"])}"
      when "long_press" then "#{op["button"]}-button long press (#{op["seconds"]} s) on #{place(op["target"],
                                                                                                op["at"])}"
      when "drag"
        "#{op["button"]}-button drag from #{place(op["from"], op["from_at"])} to #{place(op["to"], op["to_at"])}"
      when "scroll" then "wheel turned #{op["direction"]} #{op["notches"]} notch(es) over #{place(op["target"],
                                                                                                  op["at"])}"
      when "type" then "typed #{op["text"].inspect}"
      when "press" then "pressed #{op["key"]}"
      else op["op"]
      end
    end

    def place(name, at)
      literal = name.nil? || Targets::POINT.match?(name)
      literal ? "(#{at.join(", ")})" : "\"#{name}\" (#{at.join(", ")})"
    end
  end
end
