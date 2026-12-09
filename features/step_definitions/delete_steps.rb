# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Deleting the selection (ROADMAP §3.4): vertices, edges, faces and objects in one step.

def box_named(name) = @boxes.fetch(name)

# The mesh of a box by name, or nil once it is deleted.
def box_mesh(name)
  doc.find(box_named(name)).mesh
rescue SketchLinux::ApiError
  nil
end

def box_top_face(name)
  m = box_mesh(name)
  z = m["vertices"].to_h { [_1["id"], _1["position"][2]] }
  face = m["faces"].find { |f| f["vertices"].all? { z[_1] > 9.999 } }
  Ref.face(box_named(name), face["id"])
end

Given("the boxes {string} and {string} of {int} mm") do |a, b, size|
  @boxes = {
    a => doc.add_box(size: [size] * 3, name: a).id,
    b => doc.add_box(size: [size] * 3, min: [20, 0, 0], name: b).id
  }
end

When("I select the corner at origin of the box {string}") do |name|
  m = box_mesh(name)
  corner = m["vertices"].find { |v| v["position"] == [20.0, 0.0, 0.0] }
  doc.selection.pick([Ref.vertex(box_named(name), corner["id"])], operator: :replace)
end

When("I select an edge of its base of the box {string}") do |name|
  m = box_mesh(name)
  base = m["vertices"].select { |v| v["position"][2].abs < 1e-9 }.map { _1["id"] }
  face = m["faces"].find { |f| f["vertices"].all? { base.include?(_1) } }
  a, b = face["vertices"].first(2).minmax
  doc.selection.pick([Ref.edge(box_named(name), a, b)], operator: :replace)
end

When("I select the top face of the box {string}") do |name|
  doc.selection.pick([box_top_face(name)], operator: :replace)
end

When("I select the box {string} and the top face of the box {string}") do |a, b|
  doc.selection.pick([Ref.object(box_named(a)), box_top_face(b)], operator: :replace)
end

When("I select the box {string} and its top face") do |name|
  doc.selection.pick([Ref.object(box_named(name)), box_top_face(name)], operator: :replace)
end

Then("the box {string} should have {int} faces") do |name, n|
  expect(box_mesh(name)["faces"].size).to eq(n)
end

Then("there should be no box {string}") do |name|
  expect(box_mesh(name)).to be_nil
end
