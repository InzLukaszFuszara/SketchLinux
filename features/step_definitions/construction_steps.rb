# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Construction planes (ROADMAP §7 M3.4, [MATH-2.4]–[MATH-2.8]). The cube's vertices and faces
# have the ids of PolyMesh::cuboid: vertices 0–7 (0 at the origin, 1 on +X, 6 opposite 0),
# faces 0 bottom, 1 top, 2 front, 3 back, 4 left, 5 right.
CUBE_FACES = { "bottom" => 0, "top" => 1, "front" => 2, "back" => 3, "left" => 4, "right" => 5 }.freeze

Given("a cube of {int} mm with its corner at the origin") do |mm|
  SketchLinux.reset!(locale: LOCALE)
  @cube = doc.add_box(size: [mm, mm, mm], name: "Cube")
end

def cube_vertex(v) = SketchLinux::Ref.vertex(@cube.id, v)
def cube_face(name) = SketchLinux::Ref.face(@cube.id, CUBE_FACES.fetch(name))

def construct(kind, name: nil, **params)
  @error = capture_api_error { doc.planes.construct(kind, name: name, **params) }
end

When(/^I construct a plane "([^"]*)" through the vertices (\d+), (\d+) and (\d+) of the cube$/) do |name, a, b, c|
  construct(:three_points, name: name, points: [a, b, c].map { cube_vertex(_1.to_i) })
  expect(@error).to be_nil
end

When("I construct a plane {string} tangent to the {word} face of the cube at {vector}") do |name, face, point|
  construct(:tangent, name: name, face: cube_face(face), point: point)
  expect(@error).to be_nil
end

When(/^I construct a plane "([^"]*)" at (-?\d+)° to the edge from vertex (\d+) to vertex (\d+) of the cube$/) do |name, angle, a, b|
  construct(:angle_to_edge, name: name, edge: SketchLinux::Ref.edge(@cube.id, a.to_i, b.to_i), angle: angle.to_f)
  expect(@error).to be_nil
end

When("I construct a mid-plane {string} between the {word} and the {word} face of the cube") do |name, f1, f2|
  construct(:mid_plane, name: name, a: cube_face(f1), b: cube_face(f2))
  expect(@error).to be_nil
end

When("I construct a mid-plane {string} between the points {vector} and {vector}") do |name, a, b|
  construct(:mid_plane, name: name, a: a, b: b)
  expect(@error).to be_nil
end

When(/^I construct a plane "([^"]*)" offset from (the floor plan|the top face of the cube) by "([^"]*)"$/) do |name, base, distance|
  base = base == "the floor plan" ? doc.planes.floor_plan : cube_face("top")
  distance = Float(distance, exception: false) || distance
  construct(:offset, name: name, base: base, distance: distance)
  expect(@error).to be_nil
end

When("I try to construct a plane through the points {vector}, {vector} and {vector}") do |a, b, c|
  construct(:three_points, points: [a, b, c])
end

When("I try to construct a mid-plane between the {word} and the {word} face of the cube") do |f1, f2|
  construct(:mid_plane, a: cube_face(f1), b: cube_face(f2))
end

When("I move the cube by {vector}") do |delta|
  @cube.move(delta)
end

When("I delete the cube") do
  doc.delete([@cube.ref])
end

When("I change the angle of the plane {string} to {int}°") do |name, angle|
  plane = plane_named(name)
  params = plane.construction["params"]
  plane.construction = { angle_to_edge: { edge: params["edge"], angle: angle.to_f } }
end

When("I move the origin of the plane {string} to {vector}") do |name, origin|
  plane_named(name).origin = origin
end

Then("the plane {string} should have the normal {vector}") do |name, normal|
  expect(plane_named(name).normal).to be_close_to_vector(normal, 1e-4)
end

Then("the plane {string} should have its origin at {vector}") do |name, origin|
  expect(plane_named(name).origin).to be_close_to_vector(origin, 1e-6)
end

Then("the plane {string} should be a {string} construction") do |name, kind|
  expect(plane_named(name).construction["kind"]).to eq(kind)
end

Then("the plane {string} should be a free plane") do |name|
  expect(plane_named(name)).not_to be_construction
end

Then("the plane {string} should be flagged {string}") do |name, message|
  expect(plane_named(name).broken).to eq(SketchLinux.t(message))
end

Then("the plane {string} should not be flagged") do |name|
  expect(plane_named(name)).not_to be_broken
end

Then("the feature {string} should be flagged {string}") do |name, message|
  expect(feature_named(name).error).to eq(message)
end
