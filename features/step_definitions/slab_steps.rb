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
  def points_in_slab(slab = doc.view.slab.state)
    centred = slab["placement"] == "centred"
    cylinder_points.select do |_, p|
      Oracle::Slab.contains?(slab["reference"], slab["pov"], slab["depth"], centred, p)
    end.keys
  end

  def place_slab(origin: [0, 0, 0], height: 0, pov: [0, 0, 0], depth: nil, mode: nil)
    doc.view.set_slab(origin: origin, height: height, pov: pov, depth: depth, mode: mode)
  end
end
World(SlabHelpers)

When(/^I place a section slab at height (-?[\d.]+) mm with vector (-?[\d.]+) % X, (-?[\d.]+) % Y, (-?[\d.]+) % Z and depth ([\d.]+) mm$/) do |h, x, y, z, d|
  place_slab(height: h.to_f, pov: [x.to_f, y.to_f, z.to_f], depth: d.to_f, mode: :centred)
end

Given("a section slab at height {float} mm with vector {float} % X, {float} % Y, {float} % Z and depth {float} mm") do |h, x, y, z, d|
  place_slab(height: h, pov: [x, y, z], depth: d, mode: :centred)
end

When("I place a section slab at height {float} mm with depth {float} mm in mode {string}") do |h, d, mode|
  place_slab(height: h, depth: d, mode: mode)
end

When("I rotate the slab to vector {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @slabs ||= []
  @slabs << doc.view.slab.state
  doc.view.slab.pov = [x, y, z]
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

Then("the slab should be at height {float} mm") do |h|
  expect(doc.view.slab.reference[2]).to be_within(1e-9).of(h)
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

Then("the slab normal should be the camera's back axis") do
  doc.view.slab.normal.zip(doc.camera.back).each { |a, b| expect(a).to be_within(1e-9).of(b) }
end
