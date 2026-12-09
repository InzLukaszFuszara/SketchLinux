# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "tmpdir"

def section_plane(name)
  plane = doc.section_planes.find { _1.name == name }
  expect(plane).not_to be_nil, "no section plane named #{name}"
  plane
end

def add_section_plane(name, height, pov)
  doc.add_section_plane(name: name, origin: [0, 0, height], pov: pov)
end

Given("a section plane {string} at height {float} mm with vector {float} % X, {float} % Y, {float} % Z") do |name, h, x, y, z|
  add_section_plane(name, h, [x, y, z])
end

When("I add a section plane {string} at height {float} mm with vector {float} % X, {float} % Y, {float} % Z") do |name, h, x, y, z|
  add_section_plane(name, h, [x, y, z])
end

Then("the document should list the section plane {string}") do |name|
  expect(doc.section_planes.map(&:name)).to include(name)
end

Then("the section plane {string} should be active") do |name|
  expect(section_plane(name)).to be_active
  expect(doc.active_section_plane).to eq(section_plane(name))
end

Then("the section plane {string} should not be active") do |name|
  expect(section_plane(name)).not_to be_active
end

When("I switch {word} the section plane {string}") do |state, name|
  section_plane(name).active = (state == "on")
end

Then("no section plane should be active") do
  expect(doc.active_section_plane).to be_nil
end

Then("the view should draw the slab from {float} mm to {float} mm in the mode {string}") do |lo, hi, mode|
  drawn = doc.view.drawn_section
  expect(drawn["mode"]).to eq(mode)
  expect(drawn["normal"]).to be_close_to_vector([0, 0, 1], 1e-9)
  expect(drawn["bottom"]).to be_within(1e-9).of(lo)
  expect(drawn["top"]).to be_within(1e-9).of(hi)
end

Then("the view should draw the slab of the sketch plane in the mode {string}") do |mode|
  drawn = doc.view.drawn_section
  slab = doc.view.slab.state
  expect(drawn["mode"]).to eq(mode)
  expect(drawn["bottom"]).to be_within(1e-9).of(slab["reference"][2] - (slab["depth"] / 2.0))
  expect(drawn["top"]).to be_within(1e-9).of(slab["reference"][2] + (slab["depth"] / 2.0))
end

When("I move the section plane {string} to height {float} mm") do |name, h|
  section_plane(name).origin = [0, 0, h]
end

Then("the section plane {string} should pass through height {float} mm") do |name, h|
  plane = section_plane(name)
  expect(plane.origin[2]).to be_within(1e-9).of(h)
  expect(plane.normal).to eq([0.0, 0.0, 1.0])
end

When("I export the outline of the section plane {string} to SVG") do |name|
  plane = section_plane(name)
  @outline = plane.outline
  @svg = File.join(Dir.mktmpdir("sketchlinux-svg"), "outline.svg")
  plane.export_svg(@svg)
end

Then("the outline should consist of {int} closed polyline(s)") do |count|
  expect(@outline.size).to eq(count)
  expect(@outline.map { _1["closed"] }).to all(be(true))
end

Then("the outline of the section plane {string} should consist of {int} closed polyline(s)") do |name, count|
  @outline = section_plane(name).outline
  expect(@outline.size).to eq(count)
  expect(@outline.map { _1["closed"] }).to all(be(true))
end

Then("each polyline should be longer than {float} mm") do |length|
  @outline.each { |p| expect(p["length"]).to be > length }
end

Then("the SVG file should hold {int} closed outline(s) in millimetres") do |count|
  svg = File.read(@svg)
  expect(svg).to start_with("<?xml")
  expect(svg).to match(/<svg[^>]* width="[\d.]+mm" height="[\d.]+mm"/)
  expect(svg.scan("<polygon").size).to eq(count)
end

When("I remove the section plane {string}") do |name|
  section_plane(name).remove
end

# Section plane series ([MATH-15.3]): where the oracle puts the planes, from the model's
# points along the sketch plane's normal.
def oracle_series(depth)
  plane = doc.active_plane
  n = plane.normal
  origin = plane.origin
  t = cylinder_points.values.map { |p| p.zip(origin, n).sum { |x, o, k| (x - o) * k } }
  Oracle::Section.series_offsets(t.min.round(9).to_r, t.max.round(9).to_r, depth)
                 .map { |k| origin.zip(n).map { |o, c| o + k.to_f * c } }
end

When("I slice the model into section planes") do
  @series = doc.slice_into_section_planes
end

When("I slice the model into section planes {string} apart") do |depth|
  @series = doc.slice_into_section_planes(depth: depth)
end

When("I try to slice the model into section planes {string} apart") do |depth|
  @error = capture_api_error { doc.slice_into_section_planes(depth: depth) }
end

Then("the section planes should lie where the oracle puts a series {float} mm apart through the model") do |depth|
  expected = oracle_series(depth.to_r)
  origins = doc.section_planes.map(&:origin)
  expect(origins.size).to eq(expected.size)
  origins.zip(expected) { |o, e| expect(o).to be_close_to_vector(e, 1e-9) }
end

Then("there should be {int} section planes from height {float} mm to {float} mm") do |n, lo, hi|
  heights = doc.section_planes.map { _1.origin[2] }
  expect(heights.size).to eq(n)
  expect(heights.minmax).to eq([lo, hi])
end

Then("there should be no section planes") do
  expect(doc.section_planes).to be_empty
end

Then("every section plane should record the sketch plane's angles and size and the depth {float} mm") do |depth|
  plane = doc.active_plane
  doc.section_planes.each do |sp|
    expect(sp.angles).to be_close_to_vector(plane.angles, 1e-9)
    expect(sp.size).to eq(plane.size)
    expect(sp.depth).to be_within(1e-9).of(depth)
  end
end

Then("every section plane should be parallel to the sketch plane") do
  n = doc.active_plane.normal
  doc.section_planes.each { |sp| expect(sp.normal).to be_close_to_vector(n, 1e-9) }
end

Given("the sketch plane at height {float} mm turned by {float}° X, {float}° Y, {float}° Z and {float} mm wide and {float} mm high") do |h, x, y, z, w, hh|
  plane = doc.active_plane
  plane.origin = [0, 0, h]
  plane.angles = [x, y, z]
  plane.size = [w, hh]
end

Given("the section depth is {float} mm") do |depth|
  doc.view.slab.depth = depth
end

When("I add a section plane {string} on the sketch plane") do |name|
  doc.add_section_plane(name: name)
end

Then("the section plane {string} should record the angles {float}°, {float}°, {float}°, the size {float} mm × {float} mm and the depth {float} mm") do |name, x, y, z, w, h, depth|
  sp = section_plane(name)
  expect(sp.angles).to be_close_to_vector([x, y, z], 1e-9)
  expect(sp.size).to eq([w, h])
  expect(sp.depth).to be_within(1e-9).of(depth)
end

Then("the section plane {string} should pass through {vector}") do |name, point|
  expect(section_plane(name).origin).to be_close_to_vector(point, 1e-9)
end

Then("the section plane {string} should record the angles {float}°, {float}°, {float}°, no size and the depth {float} mm") do |name, x, y, z, depth|
  sp = section_plane(name)
  expect(sp.angles).to be_close_to_vector([x, y, z], 1e-9)
  expect(sp.size).to be_nil
  expect(sp.depth).to be_within(1e-9).of(depth)
end

Then("there should be {int} section planes named {string} to {string}") do |n, first, last|
  names = doc.section_planes.map(&:name)
  expect(names.size).to eq(n)
  expect([names.first, names.last]).to eq([first, last])
end

Then("their slabs should cover the model from {float} mm to {float} mm") do |lo, hi|
  slabs = doc.section_planes.map { [_1.origin[2] - (_1.depth / 2), _1.origin[2] + (_1.depth / 2)] }.sort
  expect(slabs.first[0]).to be <= lo
  expect(slabs.last[1]).to be >= hi
  slabs.each_cons(2) { |(_, top), (bottom, _)| expect(bottom).to be_within(1e-9).of(top) }
end

Given("a new empty document in {string}") do |unit|
  SketchLinux.reset!(locale: LOCALE, unit: unit)
end

Then("the section depth should be {float} mm") do |mm|
  expect(doc.view.slab.depth).to be_within(1e-9).of(mm)
end
