# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Section slabs in the universal selection (ROADMAP §3.4, §7 M3.5). The expected points are
# computed here from the mesh with the oracle's slab test ([MATH-4.1]), not by the program.
require "oracle"

module SlabHelpers
  # World positions of every vertex of the sample body, keyed by reference.
  def cylinder_points
    @cylinder_points ||= doc.find(101).mesh["vertices"].to_h do |v|
      [{ "vertex" => { "body" => 101, "v" => v["id"] } }, v["position"]]
    end
  end

  def selected_points = doc.selection.items.filter_map { cylinder_points[_1] }

  # The references of the points inside the current slab, by the oracle.
  # The slab is always centred on the active plane.
  def points_in_slab(slab = doc.view.slab.state)
    cylinder_points.select do |_, p|
      Oracle::Slab.contains?(slab["reference"], slab["pov"], slab["depth"], true, p)
    end.keys
  end

  # Turns the active sketch plane to `pov` and puts its origin `height` along its normal from
  # `origin`; the section slab, of `depth`, lies on it.
  def place_slab(origin: [0, 0, 0], height: 0, pov: [0, 0, 0], depth: nil)
    plane = doc.active_plane
    plane.pov = pov
    plane.origin = origin.zip(plane.normal).map { |o, n| o + height * n }
    doc.view.set_slab(depth: depth) if depth
  end
end
World(SlabHelpers)

When(/^I place the sketch plane at height (-?[\d.]+) mm with vector (-?[\d.]+) % X, (-?[\d.]+) % Y, (-?[\d.]+) % Z and a section slab of depth ([\d.]+) mm$/) do |h, x, y, z, d|
  place_slab(height: h.to_f, pov: [x.to_f, y.to_f, z.to_f], depth: d.to_f)
end

Given("the sketch plane at height {float} mm with vector {float} % X, {float} % Y, {float} % Z and a section slab of depth {float} mm") do |h, x, y, z, d|
  place_slab(height: h, pov: [x, y, z], depth: d)
end

When("I place the sketch plane at height {float} mm with a section slab of depth {float} mm") do |h, d|
  place_slab(height: h, depth: d)
end

When("I turn the sketch plane to vector {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @slabs ||= []
  @slabs << doc.view.slab.state
  doc.active_plane.pov = [x, y, z]
end

Then("the slab should be centred on the sketch plane with its normal") do
  plane = doc.active_plane
  slab = doc.view.slab
  expect(slab.reference).to be_close_to_vector(plane.origin, 1e-9)
  expect(slab.normal).to be_close_to_vector(plane.normal, 1e-9)
end

When("I move the sketch plane's origin to {float}, {float}, {float}") do |x, y, z|
  doc.active_plane.origin = [x, y, z]
end

When("a script tries to place the slab apart from the plane") do
  @error = capture_api_error { SketchLinux.client.call("view.set_section", { height: 10 }) }
end

Then("the script should be told that the section lies on the active plane") do
  expect(@error).not_to be_nil
  expect(@error.message).to include("the section lies on the active plane")
end

Given("all points of the cylinder are selected") do
  doc.selection.filter = [:vertex]
  doc.selection.all
  expect(doc.selection.count).to eq(cylinder_points.size)
end

When(/^I (select|add|subtract) all points in the slab(?: (?:to|from) the selection)?$/) do |verb|
  doc.selection.filter = [:vertex]
  operator = { "select" => :replace, "add" => nil, "subtract" => :subtract }[verb]
  doc.view.slab.select(operator: operator)
end

When("I store the selection as the set {string}") do |name|
  SketchLinux::SelectionSet.create(name)
end

Then("every selected point should lie between height {float} mm and {float} mm") do |lo, hi|
  expect(selected_points).not_to be_empty
  expect(selected_points.map { _1[2] }).to all(be_between(lo - 1e-9, hi + 1e-9))
end

Then("no point outside the slab should be selected") do
  expect(doc.selection.items).to match_array(points_in_slab)
end

Then("the selection should contain the points of both slab positions") do
  slabs = @slabs + [doc.view.slab.state]
  expected = slabs.flat_map { points_in_slab(_1) }.uniq
  slabs.each { |s| expect(points_in_slab(s)).not_to be_empty }
  expect(doc.selection.items).to match_array(expected)
  history = doc.selection.history.map { _1["slab"] }
  expect(history.map { _1["pov"] }).to eq(slabs.map { _1["pov"] })
end

Then("the selection history should list {int} steps") do |n|
  expect(doc.selection.history.length).to eq(n)
end

Then("no selected point should lie below height {float} mm") do |h|
  expect(selected_points).not_to be_empty
  below = selected_points.select { _1[2] < h - 1e-9 }
  expect(below).to be_empty
  expect(selected_points.size).to eq(cylinder_points.size - points_in_slab.size)
end

When("I slice through the model {int} times, adding the points of each slice") do |n|
  n.times do
    doc.view.slab.slice_through
    doc.view.slab.select
  end
end

Then("the slab and the sketch plane should be at height {float} mm") do |h|
  expect(doc.view.slab.reference[2]).to be_within(1e-9).of(h)
  expect(doc.active_plane.origin[2]).to be_within(1e-9).of(h)
end

Given("the camera looks at the model from {string}") do |view|
  doc.camera.set_view(view)
end

When("I turn the slab to follow the view") do
  doc.view.slab.follow_view
end

When("I isolate the slab") do
  doc.view.slab.isolate = true
end

Then("the slab normal and the sketch plane's normal should be the camera's back axis") do
  doc.view.slab.normal.zip(doc.camera.back).each { |a, b| expect(a).to be_within(1e-9).of(b) }
  doc.active_plane.normal.zip(doc.camera.back).each { |a, b| expect(a).to be_within(1e-9).of(b) }
end

# Selection scope (ROADMAP §3.4): free, or only inside the section slab.
When("I choose the selection scope {string}") do |scope|
  doc.selection.scope = scope.tr(" ", "_")
end

When("I select points with a box over the whole view") do
  doc.selection.filter = [:vertex]
  doc.selection.region(rect: [[0, 0], [800, 600]])
end

Then("the section should be shown in the mode {string}") do |mode|
  expect(doc.view.slab.state["mode"]).to eq(mode)
end

Then("the selected points should not all lie in the slab") do
  expect(selected_points).not_to be_empty
  expect(doc.selection.items - points_in_slab).not_to be_empty
end

When("I select all points the scope reaches") do
  doc.selection.filter = [:vertex]
  doc.selection.all
end

Then("exactly the points outside the slab should be selected") do
  inside = points_in_slab
  expect(doc.selection.items).to match_array(cylinder_points.keys - inside)
end

# What the view shows limits the free scope (ROADMAP §3.4, §3.15).
Then("the slab should be isolated") do
  expect(doc.view.slab.isolate?).to be(true)
end

Then("the slab should not be isolated") do
  expect(doc.view.slab.isolate?).to be(false)
end

When("I show the whole model") do
  doc.view.section_mode = "off"
  doc.view.slab.isolate = false
  doc.section_planes.each { _1.active = false } if doc.section_planes.any?(&:active?)
end

def points_between(lo, hi)
  cylinder_points.select { |_, p| p[2].between?(lo - 1e-9, hi + 1e-9) }.keys
end

Then("exactly the points in the slab should be selected") do
  expect(points_in_slab).not_to be_empty
  expect(doc.selection.items).to match_array(points_in_slab)
end

Then("exactly the points up to height {float} mm should be selected") do |h|
  expect(doc.selection.items).to match_array(points_between(-Float::INFINITY, h))
end

Then("exactly the points above height {float} mm should be selected") do |h|
  expected = cylinder_points.keys - points_between(-Float::INFINITY, h)
  expect(expected).not_to be_empty
  expect(doc.selection.items).to match_array(expected)
end

Then("no point should be selected") do
  expect(doc.selection.items).to be_empty
end

When("I add all points the scope reaches") do
  doc.selection.filter = [:vertex]
  doc.selection.all(operator: :add)
end

Then("the selected points should lie at heights from {float} mm to {float} mm and from {float} mm to {float} mm") do |a, b, c, d|
  expected = points_between(a, b) + points_between(c, d)
  expect(points_between(a, b)).not_to be_empty
  expect(points_between(c, d)).not_to be_empty
  expect(doc.selection.items).to match_array(expected)
end

Given("a box tagged {string} that is hidden") do |name|
  @hidden_box = doc.add_box(min: [100, 0, 0], size: [10, 10, 10], name: "Hidden box")
  tag = doc.create_tag(name)
  @hidden_box.tags = [tag]
  tag.visible = false
end

Then("only points of the cylinder should be selected") do
  expect(doc.selection.items).to match_array(cylinder_points.keys)
end

Given("nothing is selected and no kind is filtered") do
  doc.selection.filter = []
  doc.selection.clear
end

When("I drag a box over the whole view") do
  doc.selection.region(rect: [[0, 0], [800, 600]])
end

Then("the selection should be the cylinder object") do
  expect(doc.selection.items).to eq([SketchLinux::Ref.object(101)])
end
