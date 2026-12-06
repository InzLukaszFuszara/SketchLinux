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
