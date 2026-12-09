# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Vertex ids of a body by world position.
def vertex_ids(body, &block)
  body.mesh["vertices"].select { block.call(_1["position"]) }.map { _1["id"] }
end

# The face of a body whose vertices all satisfy the block.
def face_where(body, &block)
  positions = body.mesh["vertices"].to_h { [_1["id"], _1["position"]] }
  face = body.mesh["faces"].find { |f| f["vertices"].all? { block.call(positions[_1]) } }
  expect(face).not_to be_nil
  SketchLinux::Ref.face(body.id, face["id"])
end

Given("a box of {int} by {int} by {int} mm whose top face is tilted 45° rising towards +X") do |x, y, z|
  @box = doc.add_box(size: [x, y, z], name: "Wedge")
  near = ->(a, b) { (a - b).abs < 1e-9 }
  top_left = vertex_ids(@box) { |p| near.call(p[0], 0) && near.call(p[2], z) }
  doc.move([0, 0, -x], elements: top_left.map { SketchLinux::Ref.vertex(@box.id, _1) })
end

def frame_pick(element)
  near = ->(a, b) { (a - b).abs < 1e-9 }
  case element
  when "tilted top face" then [face_where(@box) { |p| p[2] >= 10 - 1e-9 }]
  when "front face" then [face_where(@box) { |p| near.call(p[1], 0) }]
  when "vertical edge at x = 0"
    ids = vertex_ids(@box) { |p| near.call(p[0], 0) && near.call(p[1], 0) }
    [SketchLinux::Ref.edge(@box.id, *ids)]
  when "three points of the slope" then [[0, 0, 10], [10, 0, 20], [0, 10, 10]]
  else raise ArgumentError, element
  end
end

When(/^I pick the ((?!points ).+) as the tool frame source$/) do |what|
  doc.tool_frame.set(pick: frame_pick(what))
end

When(/^I pick the points \((.+)\) and \((.+)\) as the tool frame source$/) do |a, b|
  doc.tool_frame.set(pick: [a.split(",").map(&:to_f), b.split(",").map(&:to_f)])
end

When("I type {string} in the Measurements box for the tool frame") do |text|
  doc.tool_frame.input(text)
end

When("I type {string} in the Measurements box for the tool frame origin") do |text|
  doc.tool_frame.input(text, origin: true)
end

When("I take the tool frame from the view") do
  doc.tool_frame.set(source: :view)
end

When("I take the world as the tool frame") do
  doc.tool_frame.set(source: :world)
end

When("I lock the tool frame") do
  doc.tool_frame.lock
end

When(/^I switch from the (\w+) tool to the (\w+) tool(?: and then to the (\w+) tool)?$/) do |*tools|
  tools.compact.each { doc.view.tool = _1 }
end

Given("the tool frame vector is {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  doc.tool_frame.set(source: :typed, pov: [x, y, z])
end

Given(/^the tool frame vector is (-?[\d.]+) % X, (-?[\d.]+) % Y, (-?[\d.]+) % Z with origin \((.+)\)$/) do |x, y, z, o|
  doc.tool_frame.set(source: :typed, pov: [x.to_f, y.to_f, z.to_f], origin: o.split(",").map(&:to_f))
end

Given("the tool frame scale is {float} mm") do |s|
  doc.tool_frame.scale = s
end

Then("the tool frame source should be {string}") do |source|
  expect(doc.tool_frame.source).to eq(source.to_sym)
end

Then("the tool frame vector should be {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  doc.tool_frame.pov.zip([x, y, z]).each { |a, b| expect(a).to be_within(1e-9).of(b) }
end

Then("the tool frame scale should be {float} mm") do |s|
  expect(doc.tool_frame.scale).to be_within(1e-9).of(s)
end

Then(/^the tool frame origin should be at \((.+)\)$/) do |o|
  doc.tool_frame.origin.zip(o.split(",").map(&:to_f)).each { |a, b| expect(a).to be_within(1e-9).of(b) }
end

Then("the tool frame should be locked") do
  expect(doc.tool_frame).to be_locked
end

When("I set the tool frame scale to {string}") do |text|
  doc.tool_frame.scale = text
end

Given("a box {string} of {int} mm at \\({float}, {float}, {float})") do |name, size, x, y, z|
  @boxes ||= {}
  @boxes[name] = doc.add_box(size: [size, size, size], min: [x, y, z], name: name)
end

When("I select the box {string}") do |name|
  doc.selection.pick([@boxes.fetch(name).ref], operator: :replace)
end

When("I take the selection as the tool frame source") do
  doc.tool_frame.set(source: :selection)
end

Then("taking the selection as the tool frame source should fail with {string}") do |message|
  expect { doc.tool_frame.set(source: :selection) }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq(message) }
end

When("I turn the tool frame to {float}°, {float}° and {float}°") do |x, y, z|
  doc.tool_frame.angles = [x, y, z]
end

Then("the tool frame angles should be {float}°, {float}° and {float}°") do |x, y, z|
  doc.tool_frame.angles.zip([x, y, z]).each { |a, b| expect(a).to be_within(1e-9).of(b) }
end

Then("the tool frame normal should lie in the floor plan") do
  normal = doc.tool_frame.normal
  expect(normal[2]).to be_within(1e-9).of(0)
  expect(Math.sqrt(normal.sum { _1 * _1 })).to be_within(1e-9).of(1)
end
