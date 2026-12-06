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
