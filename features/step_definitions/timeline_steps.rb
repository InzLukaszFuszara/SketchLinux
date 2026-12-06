# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Timeline (ROADMAP §3.9) and model undo (§5.2).
Ref = SketchLinux::Ref unless defined?(Ref)

def timeline = doc.timeline

def last_feature = timeline.features.last

def make_edit(edit)
  case edit
  when "add a box" then @extra = doc.add_box(min: [60, 0, 0], size: [10, 10, 10], name: "Extra")
  when "move" then @extra.move([0, 5, 0])
  when "split an edge"
    @edge = doc.query("edge.z == 20 mm").first
    @split = doc.split_edge(@edge)
  when "merge vertices"
    doc.merge_vertices(Ref.vertex(@box.id, @edge["edge"]["a"]), @split["vertex"])
  when "rename" then @box.name = "Crate"
  when "group" then @group = doc.group([@box, @extra], name: "Pair")
  when "ungroup" then doc.ungroup(@group)
  when "make a component" then @instance = doc.make_component([@extra], name: "Part")
  when "place an instance" then @placed = @instance.place(translation: [0, 40, 0])
  when "make unique" then @placed.make_unique
  when "create a tag" then @tag = doc.create_tag("Hidden parts")
  when "assign tags" then @box.tags = [@tag]
  when "hide a tag" then @tag.visible = false
  when "lock a tag" then @tag.locked = true
  when "unlock a tag" then @tag.locked = false
  when "change the plane" then doc.active_plane.pov = [0, 0, 100]
  when "change the units" then doc.units = "cm"
  when "change the section" then doc.view.section_mode = "x-ray"
  when "create a set" then @set = doc.create_selection_set("Up", query: "face.normal.z > 0.9")
  when "delete a set" then @set.delete
  when "delete" then doc.delete([@placed.ref])
  else raise "unknown edit #{edit}"
  end
end

When("I make each of these edits, each one is recorded on the timeline:") do |table|
  table.hashes.each do |row|
    count = timeline.features.length
    make_edit(row["edit"])
    expect(timeline.features.length).to eq(count + 1), "#{row['edit']} was not recorded"
    expect(last_feature.name).to eq(row["feature"])
  end
end

Then("the timeline should hold {int} features") do |n|
  expect(timeline.features.length).to eq(n)
  expect(timeline.marker).to eq(n)
end

Then("the timeline should still hold {int} features") do |n|
  expect(timeline.features.length).to eq(n)
end

Then("recomputing the timeline should give the same state hash") do
  hash = doc.state_hash
  n = timeline.features.length
  timeline.rollback_to(0)
  expect(doc.state_hash).not_to eq(hash)
  timeline.rollback_to(n)
  expect(doc.state_hash).to eq(hash)
  # The two marker moves are undoable steps themselves; take them back.
  2.times { doc.undo }
end

Given("the box is moved by {int} mm along X and then renamed {string}") do |mm, name|
  @box.move([mm, 0, 0])
  @box.name = name
end

def feature_named(name) = timeline.features.find { |f| f.name == name }

When("I change the move to {int} mm along X") do |mm|
  timeline.edit(feature_named("move"), delta: [mm, 0, 0])
end

Then("the box should be at {int} mm along X") do |mm|
  expect(@box.translation[0]).to eq(mm.to_f)
end

Then("the box should be called {string}") do |name|
  expect(@box.name).to eq(name)
end

When("I roll the timeline back to {int} features") do |n|
  timeline.rollback_to(n)
end

When("I rename the box {string}") do |name|
  @box.name = name
end

When("I roll the timeline forward to the end") do
  timeline.rollback_to(timeline.features.length)
end

Then("the timeline should list {string}") do |names|
  expect(timeline.features.map(&:name).join(", ")).to eq(names)
end

Given("a second box is added and then moved by {int} mm along Y") do |mm|
  @extra = doc.add_box(min: [60, 0, 0], size: [10, 10, 10], name: "Extra")
  @extra.move([0, mm, 0])
end

When("I suppress the feature that added the second box") do
  timeline.suppress(feature_named("add_body"))
end

When("I restore the feature that added the second box") do
  timeline.suppress(feature_named("add_body"), suppressed: false)
end

Then("the move feature should be flagged {string}") do |message|
  expect(feature_named("move").error).to eq(message)
  expect(feature_named("add_body").suppressed).to be(true)
end

Then("no feature should be flagged") do
  expect(timeline.features.map(&:error).compact).to be_empty
end

When("I delete the move feature") do
  timeline.delete(feature_named("move"))
end

When("I undo") do
  @error = capture_api_error { @undone = doc.undo }
end

Then("the move feature should have the delta {int} mm along X") do |mm|
  expect(feature_named("move").params["delta"]).to eq([mm.to_f, 0.0, 0.0])
end

Then("the timeline should be hidden") do
  expect(timeline).not_to be_parametric
end

When("I switch the document to parametric modelling") do
  timeline.parametric = true
end

Then("the timeline should be shown") do
  expect(timeline).to be_parametric
end

When("I drag the box with {int} updates of {int} mm along X, {int} ms apart") do |n, mm, ms|
  n.times { |i| doc.move([mm, 0, 0], elements: [@box.ref], at_ms: 1000 + i * ms) }
end

When("I release the mouse") do
  doc.end_drag
end

Then("the undo history should list {string}") do |labels|
  expect(doc.undo_stack["undo"].join(", ")).to eq(labels)
end

Then("the undo history should be empty") do
  expect(doc.undo_stack["undo"]).to be_empty
end

When("I redo") do
  doc.redo
end

Then("the undone action should be called {string}") do |label|
  expect(@undone["label"]).to eq(SketchLinux.t(label))
end

When("I redo the last selection step") do
  doc.selection.redo_step
end

When("I change the operator of the second selection step to {string}") do |operator|
  doc.selection.set_step_operator(1, operator)
end

When("I clear the selection") do
  doc.selection.clear
end
