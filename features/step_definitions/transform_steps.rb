# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

def xyz(text) = text.split(",").map(&:to_f)

# Vertex id of a 10 mm box corner by its original position (PolyMesh::cuboid order).
CORNERS = [[0, 0, 0], [10, 0, 0], [10, 10, 0], [0, 10, 0],
           [0, 0, 10], [10, 0, 10], [10, 10, 10], [0, 10, 10]].freeze

def corner_id(original)
  id = CORNERS.index(original.map(&:round))
  expect(id).not_to be_nil, "no corner at #{original.inspect}"
  id
end

def corner(element, original)
  element.mesh["vertices"].find { _1["id"] == corner_id(original) }["position"]
end

def expect_point(actual, expected)
  actual.zip(expected).each { |a, b| expect(a).to be_within(1e-4).of(b) }
end

def boxes = doc.all_elements.select { _1.kind == "body" }
def copies = boxes.reject { _1 == @block }

Given("a box {string} of {int} mm at the origin, selected") do |name, size|
  @block = doc.add_box(size: [size, size, size], name: name)
  doc.view.select([@block.ref])
  @undo_before = doc.undo_stack["undo"].length
end

When(/^I move (a copy of )?the selection along ([UWN]) by ([\d.]+) mm$/) do |copy, axis, d|
  doc.transform.move(along: axis.downcase.to_sym, distance: d.to_f, copy: !copy.nil?)
end

When("I move the selection by the POV vector of the tool frame") do
  doc.transform.move(by: :pov)
end

When("I move the selection by {string}") do |text|
  doc.transform.move(by: text)
end

When(/^I rotate the selection by (-?[\d.]+)° about ([UWN])$/) do |angle, axis|
  doc.transform.rotate(angle: angle.to_f, axis: axis.downcase.to_sym)
end

When(/^I drag a rotation of the selection about ([UWN]) through (.+)$/) do |axis, angles|
  @undo_before = doc.undo_stack["undo"].length
  previous = 0
  angles.scan(/-?[\d.]+/).map(&:to_f).each_with_index do |angle, i|
    doc.transform.rotate(angle: angle - previous, axis: axis.downcase.to_sym, at_ms: 100 * i)
    previous = angle
  end
  doc.end_drag
end

When(/^I drag a rotation of the selection by (-?[\d.]+)° about ([UWN]), snapping to ([\d.]+)°$/) do |angle, axis, step|
  doc.transform.rotate(angle: angle.to_f, axis: axis.downcase.to_sym, snap: step.to_f)
end

When(/^I type "([^"]*)" in the Measurements box with the (\w+) tool$/) do |text, tool|
  doc.transform.typed(tool.to_sym, text)
end

When(/^I type "([^"]*)" in the Measurements box with the (\w+) tool in (degrees|radians)$/) do |text, tool, unit|
  doc.transform.typed(tool.to_sym, text, angle_unit: unit == "radians" ? "rad" : "deg")
end

When(/^I type "([^"]*)" in the Measurements box with the (\w+) tool, it should fail with "([^"]+)"$/) do |text, tool, message|
  expect { doc.transform.typed(tool.to_sym, text) }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq(message) }
end

When(/^I scale the selection by ([\d.]+) along U, ([\d.]+) along W and ([\d.]+) along N$/) do |u, w, n|
  doc.transform.scale(factor: [u.to_f, w.to_f, n.to_f])
end

When(/^I mirror (a copy of )?the selection$/) do |copy|
  doc.transform.mirror(copy: !copy.nil?)
end

When(/^I make a linear array of (\d+) along ([UWN]), ([\d.]+) mm apart$/) do |count, axis, spacing|
  doc.transform.array(count: count.to_i, axis: axis.downcase.to_sym, spacing: spacing.to_f)
end

When(/^I make a circular array of (\d+) over ([\d.]+)°$/) do |count, angle|
  doc.transform.array(count: count.to_i, kind: :circular, angle: angle.to_f)
end

When("I select the top face of {string}") do |_name|
  positions = @block.mesh["vertices"].to_h { [_1["id"], _1["position"]] }
  face = @block.mesh["faces"].find { |f| f["vertices"].all? { positions[_1][2] > 9.99 } }
  doc.view.select([SketchLinux::Ref.face(@block.id, face["id"])])
end

When(/^I preview a rotation of the selection by (-?[\d.]+)° about ([UWN])$/) do |angle, axis|
  @hash_before_preview = doc.state_hash
  @see_through = doc.transform.rotate(angle: angle.to_f, axis: axis.downcase.to_sym, preview: true)
end

Then(/^the corner of "([^"]+)" that was at \((.+)\) should be at \((.+)\)$/) do |_name, from, to|
  expect_point(corner(@block, xyz(from)), xyz(to))
end

Then(/^the corner of the copy that was at \((.+)\) should be at \((.+)\)$/) do |from, to|
  expect(copies.length).to eq(1)
  expect_point(corner(copies.first, xyz(from)), xyz(to))
end

Then(/^there should be (\d+) box(?:es|\(es\))?$/) do |n|
  expect(boxes.length).to eq(n.to_i)
end

Then("the copy should be a new object with a new id") do
  expect(copies.length).to eq(1)
  expect(copies.first.id).to be > @block.id
  expect(copies.first.name).to eq(@block.name)
end

Then("the copy should be selected instead of {string}") do |_name|
  expect(doc.selection.items).to eq([copies.first.ref])
end

Then("{string} should still be selected") do |_name|
  expect(doc.selection.items).to eq([@block.ref])
end

Then(/^all (\d+) boxes should be selected$/) do |n|
  expect(doc.selection.items).to match_array(boxes.map(&:ref))
  expect(doc.selection.count).to eq(n.to_i)
end

Then(/^the copies should start at (.+)$/) do |points|
  expected = points.scan(/\(([^)]+)\)/).map { xyz(_1.first) }
  starts = copies.sort_by(&:id).map { corner(_1, [0, 0, 0]) }
  expect(starts.length).to eq(expected.length)
  starts.zip(expected).each { |a, b| expect_point(a, b) }
end

# Outward faces: each face's normal (Newell, from the world vertex order) points away from
# the body's centre.
Then("the faces of the copy should face outwards") do
  mesh = copies.first.mesh
  pos = mesh["vertices"].to_h { [_1["id"], _1["position"]] }
  centre = pos.values.transpose.map { _1.sum / _1.length }
  mesh["faces"].each do |f|
    pts = f["vertices"].map { pos[_1] }
    normal = [0, 0, 0]
    pts.each_with_index do |a, i|
      b = pts[(i + 1) % pts.length]
      normal = [normal[0] + (a[1] - b[1]) * (a[2] + b[2]),
                normal[1] + (a[2] - b[2]) * (a[0] + b[0]),
                normal[2] + (a[0] - b[0]) * (a[1] + b[1])]
    end
    mid = pts.transpose.map { _1.sum / _1.length }
    out = mid.zip(centre).map { |m, c| m - c }
    expect(normal.zip(out).sum { |a, b| a * b }).to be_positive, "face #{f["id"]} faces inwards"
  end
end

Then("the undo stack should have grown by {int} step") do |n|
  expect(doc.undo_stack["undo"].length - @undo_before).to eq(n)
end

Then("the timeline should end with a {string} feature labelled {string}") do |name, label|
  feature = doc.timeline.features.last
  expect(feature.name).to eq(name)
  expect(feature.label).to eq(label)
end

Then("moving a copy of the selection should fail with {string}") do |message|
  expect { doc.transform.move(along: :n, distance: 5, copy: true) }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq(message) }
end

Then(/^the corner of "([^"]+)" at \((.+)\) should be previewed at \((.+)\)$/) do |_name, from, to|
  mark = @see_through["affected"].find { _1["element"] == SketchLinux::Ref.vertex(@block.id, corner_id(xyz(from))) }
  expect(mark).not_to be_nil
  expect_point(mark["moved"], xyz(to))
end

# The transform gizmo (Modify tab): dragged along pixel paths in PLANE_VIEWPORT.
Given("the camera looks at the box from the Iso view") do
  doc.camera.set_view("Iso")
end

Then("the transform gizmo should be at {vector}") do |point|
  expect_point(doc.transform.gizmo["origin"], point)
end

def gizmo_arrow_path(axis, mm)
  g = doc.transform.gizmo
  o = g["origin"]
  dir = g[axis.downcase]
  [px(o), px(add_v(o, scale_v(dir, mm / 2.0))), px(add_v(o, scale_v(dir, mm)))]
end

When(/^I drag (a copy along )?the ([UWN]) arrow of the transform gizmo by ([\d.]+) mm with the (\w+) tool$/) do |copy, axis, mm, tool|
  @undo_before = doc.undo_stack["undo"].length
  path = gizmo_arrow_path(axis, mm.to_f)
  doc.transform.drag_gizmo(tool, axis.downcase, path, viewport: PLANE_VIEWPORT, copy: !copy.nil?)
end

When(/^I drag the ([UWN]) arrow of the transform gizmo by half its length with the (\w+) tool$/) do |axis, tool|
  path = gizmo_arrow_path(axis, doc.transform.gizmo["size"] / 2.0)
  doc.transform.drag_gizmo(tool, axis.downcase, path, viewport: PLANE_VIEWPORT)
end

When(/^I drag the ring about N of the transform gizmo by (-?[\d.]+)° with the (\w+) tool$/) do |degrees, tool|
  g = doc.transform.gizmo
  o = g["origin"]
  radius = g["size"] * 0.7
  ring = lambda do |deg|
    t = deg * Math::PI / 180
    px(add_v(o, add_v(scale_v(g["u"], radius * Math.cos(t)), scale_v(g["w"], radius * Math.sin(t)))))
  end
  steps = [0, degrees.to_f / 3, 2 * degrees.to_f / 3, degrees.to_f]
  doc.transform.drag_gizmo(tool, :turn_n, steps.map(&ring), viewport: PLANE_VIEWPORT)
end
