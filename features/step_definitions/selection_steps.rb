# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Universal selection (ROADMAP §3.4). Elements are stable references (SketchLinux::Ref).
Ref = SketchLinux::Ref

TOP_FACE = "face.normal.z > 0.9".freeze
BOTTOM_FACE = "face.normal.z < -0.9".freeze

# "1 to 4, 7 to 8" → [1, 2, 3, 4, 7, 8]
def numbers(text)
  text.split(",").flat_map do |part|
    from, to = part.strip.split(/\s+to\s+/).map(&:to_i)
    (from..(to || from)).to_a
  end
end

def numbered(range_text) = numbers(range_text).map { |n| @numbered.fetch(n - 1) }

Given("a model with 10 selectable {word} {word} numbered 1 to 10") do |first, second|
  kind = "#{first} #{second}"
  case kind
  when "mesh faces"
    body = doc.find(doc.load_sample("torus")["body"])
    @numbered = body.face_ids.first(10).map { |f| Ref.face(body.id, f) }
  when "mesh vertices"
    body = doc.find(doc.load_sample("torus")["body"])
    @numbered = body.data["vertex_ids"].first(10).map { |v| Ref.vertex(body.id, v) }
  else
    raise "unknown kind #{kind}"
  end
end

Given("a model with 10 selectable bodies numbered 1 to 10") do
  @numbered = (0...10).map { |i| doc.add_box(size: [8, 8, 8], min: [i * 10, 0, 0], name: "Box #{i + 1}").ref }
end

Given(/^(?:mesh vertices|mesh faces|bodies) (\d+ to \d+) are selected$/) do |range|
  doc.selection.pick(numbered(range), operator: :replace)
end

When(/^I pick (?:mesh vertices|mesh faces|bodies) (\d+ to \d+) with the operator "(\w+)"$/) do |range, operator|
  doc.selection.pick(numbered(range), operator: operator)
end

Then(/^exactly (?:mesh vertices|mesh faces|bodies) (.+) should be selected$/) do |result|
  expect(doc.selection.items).to match_array(numbered(result))
end

Given("{int} mesh faces are selected") do |n|
  body = doc.find(doc.load_sample("torus")["body"])
  @expected = body.face_ids.first(n).map { |f| Ref.face(body.id, f) }
  doc.selection.pick(@expected)
  expect(doc.selection.count).to eq(n)
end

When("I switch to the pen tool, orbit the camera by 90° and activate the Front plane") do
  doc.view.tool = :pen
  doc.camera.orbit_step(horizontal: true, degrees: 90)
  doc.camera.set_view("Front")
  doc.active_plane.pov = [-100, -100, 0]
end

When("I switch back to the select tool") do
  doc.view.tool = :select
end

Then("the same {int} mesh faces should be selected") do |n|
  expect(doc.selection.items).to match_array(@expected)
  expect(doc.selection.count_by_kind).to eq({ "face" => n })
end

Given("a box with 6 faces and no selection") do
  @box = doc.find(doc.load_sample("box")["body"])
  expect(@box.face_ids.length).to eq(6)
  expect(doc.selection).to be_empty
end

def top_face = doc.query(TOP_FACE).first
def bottom_face = doc.query(BOTTOM_FACE).first

Given("an edge of the top face is selected") do
  @edge = doc.query("edge.z == 20 mm").first
  doc.selection.pick([@edge])
end

When("I insert a vertex in the middle of the edge") do
  @split = doc.split_edge(@edge, t: 0.5)
end

Then("both resulting edges should be selected") do
  v = @split["vertex"]["vertex"]["v"]
  ends = @edge["edge"].values_at("a", "b")
  expected = ends.map { |e| Ref.edge(@box.id, e, v) }
  expect(doc.selection.items).to match_array(expected)
end

Given("a corner of the top face is selected") do
  @corner = doc.query("vertex.z == 20 mm").first
  doc.selection.pick([@corner])
end

When("I merge that corner into its neighbour along the top face") do
  c = @corner["vertex"]["v"]
  edge = doc.query("edge.z == 20 mm").find { |e| e["edge"].values_at("a", "b").include?(c) }
  other = (edge["edge"].values_at("a", "b") - [c]).first
  @neighbour = Ref.vertex(@box.id, other)
  doc.merge_vertices(@neighbour, @corner)
end

Then("the neighbour should be selected") do
  expect(doc.selection.items).to eq([@neighbour])
end

Given("the top face is selected") do
  @top = top_face
  doc.selection.pick([@top])
end

When("I delete the selection") do
  @deleted = doc.delete
end

Then("the top face should be reported as vanished") do
  expect(@deleted["vanished"]).to include(@top)
end

Then("nothing should be selected") do
  expect(doc.selection).to be_empty
end

When("I select the top face") do
  @top = top_face
  doc.selection.query(TOP_FACE)
end

When("I add the bottom face to the selection") do
  @bottom = bottom_face
  doc.selection.query(BOTTOM_FACE, operator: :add)
end

When("I select the bottom face") do
  @bottom = bottom_face
  doc.selection.query(BOTTOM_FACE)
end

When("I move the selection by {float} mm along Z") do |mm|
  doc.move([0, 0, mm])
end

When("I undo the last selection step") do
  doc.selection.undo_step
end

Then("only the top face should be selected") do
  expect(doc.selection.items).to eq([@top])
end

Then("only the bottom face should be selected") do
  expect(doc.selection.items).to eq([@bottom])
end

Then("the box should still be moved by {float} mm") do |mm|
  expect(doc.query("#{TOP_FACE} and face.z == #{20 + mm} mm")).to eq([@top])
end

When("I disable the first selection step") do
  doc.selection.disable_step(0)
end

Then("the selection history should list {int} steps with methods {string}") do |n, methods|
  history = doc.selection.history
  expect(history.length).to eq(n)
  expect(history.map { |s| s["method"] }.join(", ")).to eq(methods)
end

When("I allow only edges to be picked") do
  doc.selection.filter = [:edge]
end

When("I select everything") do
  doc.selection.all
end

Then("exactly {int} edges should be selected") do |n|
  expect(doc.selection.items.map { |r| Ref.kind(r) }.uniq).to eq(["edge"])
  expect(doc.selection.count).to eq(n)
end

Then("the status should count {int} edges") do |n|
  expect(doc.selection.count_by_kind).to eq({ "edge" => n })
end

When("I turn on sticky {string} mode") do |operator|
  doc.selection.sticky = operator
end

Then("exactly {int} faces should be selected") do |n|
  expect(doc.selection.count_by_kind).to eq({ "face" => n })
end
