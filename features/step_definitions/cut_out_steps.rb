# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Cut out on the Modify tab (ROADMAP §3.15 *Cut out*): the parts are checked from their meshes,
# in world coordinates.

module CutOutHelpers
  # Half-edges of a body's faces without a twin: its open boundary, as pairs of positions.
  def open_edges(body)
    mesh = body.mesh
    at = mesh["vertices"].to_h { [_1["id"], _1["position"]] }
    halves = mesh["faces"].flat_map { |f| f["vertices"].zip(f["vertices"].rotate) }
    halves.reject { |a, b| halves.include?([b, a]) }.map { |a, b| [at[a], at[b]] }
  end

  # The face of `body` whose corners all lie at X = 0, with its vertex ids.
  def side_at_x0(body)
    mesh = body.mesh
    x = mesh["vertices"].to_h { [_1["id"], _1["position"][0]] }
    mesh["faces"].find { |f| f["vertices"].all? { x[_1].abs < 1e-9 } }
  end
end
World(CutOutHelpers)

When("I cut the selection out") do
  doc.transform.cut_out
end

When("I cut a copy of the selection out") do
  doc.transform.cut_out(copy: true)
end

Then("cutting the selection out should fail with {string}") do |message|
  expect { doc.transform.cut_out }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq(message) }
end

Given("the section is turned off") do
  doc.selection.scope = "free"
  doc.view.section_mode = "off"
  doc.view.slab.isolate = false
end

When(/^I select (the face|the 4 edges|the 4 corners) of the side of "([^"]+)" at X 0$/) do |what, name|
  body = body_named(name)
  face = side_at_x0(body)
  ring = face["vertices"]
  refs = case what
         when "the face" then [SketchLinux::Ref.face(body.id, face["id"])]
         when "the 4 edges" then ring.zip(ring.rotate).map { |a, b| SketchLinux::Ref.edge(body.id, a, b) }
         else ring.map { SketchLinux::Ref.vertex(body.id, _1) }
         end
  doc.selection.pick(refs, operator: :replace)
end

Then("{string} should be a group holding the bodies {string} and {string}") do |name, a, b|
  groups = doc.all_elements.select { _1.kind == "group" && _1.name == name }
  expect(groups.size).to eq(1), "groups named #{name.inspect}: #{groups.size}"
  children = doc.all_elements.select { _1.parent == groups.first.id }
  expect(children.map { [_1.kind, _1.name] }).to contain_exactly(["body", a], ["body", b])
end

Then(/^the body "([^"]+)" should be closed and reach from \((.+)\) to \((.+)\)$/) do |name, from, to|
  body = body_named(name)
  expect_closed(body)
  lo, hi = world_box(body)
  expect_point(lo, xyz(from))
  expect_point(hi, xyz(to))
end

Then(/^the slice "([^"]+)" should be one open face from \((.+)\) to \((.+)\)$/) do |name, from, to|
  body = body_named(name)
  expect(body.mesh["faces"].size).to eq(1)
  expect(open_edges(body).size).to eq(4)
  lo, hi = world_box(body)
  expect_point(lo, xyz(from))
  expect_point(hi, xyz(to))
end

Then("the body {string} should be open where the slice was, with {int} faces") do |name, faces|
  body = body_named(name)
  expect(body.mesh["faces"].size).to eq(faces)
  opening = open_edges(body)
  expect(opening.size).to eq(4)
  opening.flatten(1).each do |x, _y, z|
    expect(x).to be_within(1e-9).of(0)
    expect(z).to be_between(3 - 1e-9, 7 + 1e-9)
  end
end
