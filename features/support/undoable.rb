# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# `@undoable` (ROADMAP §6.1): after the scenario passes, undoing the model steps its `When`
# steps made restores the state hash from before them, and redoing them gives the final state
# again (so the `Then` steps would pass again). Every edit is also recorded on the timeline:
# the scenario changes the timeline, and undoing restores the timeline it started with.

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
    @undoable_before = { hash: doc.state_hash, steps: doc.undo_stack["undo"].length,
                         timeline: timeline_snapshot }
  end
end

# Features of the timeline with their state, comparable between moments.
def timeline_snapshot
  data = SketchLinux.client.call("timeline.features")
  [data["marker"], data["features"].map { |f| f.slice("id", "name", "params", "suppressed") }]
end

After("@undoable") do |scenario|
  next unless scenario.passed?

  before = @undoable_before || { hash: nil, steps: 0 }
  after_hash = doc.state_hash
  after_timeline = timeline_snapshot
  count = doc.undo_stack["undo"].length - before[:steps]
  expect(count).to be_positive, "@undoable scenario made no undoable change"
  if before[:timeline]
    expect(after_timeline).not_to eq(before[:timeline]), "@undoable edits were not recorded on the timeline"
  end
  count.times { doc.undo }
  expect(doc.state_hash).to eq(before[:hash]) if before[:hash]
  expect(timeline_snapshot).to eq(before[:timeline]) if before[:timeline]
  count.times { doc.redo }
  expect(doc.state_hash).to eq(after_hash)
  expect(timeline_snapshot).to eq(after_timeline)
  check_persistence! if scenario.source_tag_names.include?("@persist")
end
