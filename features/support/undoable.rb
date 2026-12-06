# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# `@undoable` (ROADMAP §6.1): after the scenario passes, undoing the model steps its `When`
# steps made restores the state hash from before them, and redoing them gives the final state
# again (so the `Then` steps would pass again).

# Keyword of a step, read from its feature file (`And`/`But` continue the previous keyword).
module StepKeywords
  def self.keyword(location, previous)
    line = File.readlines(location.file)[location.line - 1].to_s.strip
    word = line.split.first
    %w[And But *].include?(word) ? previous : word
  rescue StandardError
    previous
  end
end

Before("@undoable") do
  @undoable_keyword = nil
  @undoable_before = nil
end

AfterStep("@undoable") do |_result, test_step|
  @undoable_keyword = StepKeywords.keyword(test_step.location, @undoable_keyword)
  if @undoable_keyword == "Given"
    @undoable_before = { hash: doc.state_hash, steps: doc.undo_stack["undo"].length }
  end
end

After("@undoable") do |scenario|
  next unless scenario.passed?

  before = @undoable_before || { hash: nil, steps: 0 }
  after_hash = doc.state_hash
  count = doc.undo_stack["undo"].length - before[:steps]
  expect(count).to be > 0, "@undoable scenario made no undoable change"
  count.times { doc.undo }
  expect(doc.state_hash).to eq(before[:hash]) if before[:hash]
  count.times { doc.redo }
  expect(doc.state_hash).to eq(after_hash)
end
