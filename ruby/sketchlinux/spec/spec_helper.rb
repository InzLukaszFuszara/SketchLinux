# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Unit tests of the gem's Ruby API against a fake JSON-RPC client: no program is started.
$LOAD_PATH.unshift(File.expand_path("../lib", __dir__))
require "pathname"
require "sketchlinux"

# Records every call and answers from canned results (a value or a block of the params).
class FakeClient
  attr_reader :calls

  def initialize(answers = {})
    @answers = answers
    @calls = []
  end

  def call(method, params = nil)
    @calls << [method, params]
    answer = @answers.fetch(method) { raise KeyError, "unexpected RPC call #{method}" }
    answer.respond_to?(:call) ? answer.call(params) : answer
  end
end

RSpec.configure do |config|
  config.disable_monkey_patching!
  config.order = :random
end
