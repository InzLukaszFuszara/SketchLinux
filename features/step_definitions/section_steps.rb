# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Given("a woven cylinder of radius {int} mm and height {int} mm with {int} mm density") do |r, h, density|
  bounds = doc.load_sample("cylinder")
  expect(bounds["max"][0]).to be_within(1e-9).of(r)
  expect(bounds["max"][2] - bounds["min"][2]).to be_within(1e-9).of(h)
  expect(density).to eq(2) # the built-in sample has 2 mm rows
end

When("I choose the section display mode {string}") do |mode|
  doc.view.section_mode = mode
end

Given("the section display mode is {string}") do |mode|
  doc.view.section_mode = mode
end

Then("faces {word} the slab should be drawn {word}") do |region, style|
  expect(doc.view.style_of(region)).to eq(style)
end

Then("the section outline should consist of {int} closed polylines") do |count|
  @outline = doc.view.section_outline
  expect(@outline.size).to eq(count)
  expect(@outline.map { _1["closed"] }).to all(be(true))
end

Then("each polyline should have a length within {float} % of {float} mm") do |pct, length|
  @outline.each { |p| expect((p["length"] - length).abs / length * 100).to be <= pct }
end

When("I click on the far wall of the cylinder at height {float} mm") do |z|
  pixel = doc.camera.project([0, 20, z])
  @picked = doc.view.pick(pixel.map(&:round))
end

Then("an element inside the slab should be picked, not the outer wall in front of it") do
  expect(@picked).not_to be_nil
  point = @picked["point"]
  expect(point[2]).to be_between(48 - 1e-6, 52 + 1e-6)
  expect(point[1]).to be > 15 # the far wall, behind the axis
end

Then("the outer wall in front of the slab should be picked") do
  expect(@picked).not_to be_nil
  expect(@picked["point"][1]).to be < -15 # the near wall
  expect(@picked["point"][2]).to be > 52
end

Then("the GPU and CPU section outlines should agree within {float} % in length") do |pct|
  lengths = doc.view.section_outline_length
  expect(lengths["cpu"]).to be_positive
  expect((lengths["gpu"] - lengths["cpu"]).abs / lengths["cpu"] * 100).to be <= pct
end
