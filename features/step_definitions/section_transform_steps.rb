# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Transforms in the section scope (ROADMAP §3.15 *Transforms in the section*): the slices are
# checked from their meshes, in world coordinates.

module SectionTransformHelpers
  def body_named(name)
    body = boxes.find { _1.name == name }
    expect(body).not_to be_nil, "no body named #{name.inspect} in #{boxes.map(&:name).inspect}"
    body
  end

  # Every edge of every face is used once in each direction: the mesh is closed and its faces
  # are consistently turned.
  def expect_closed(body)
    halves = body.mesh["faces"].flat_map { |f| f["vertices"].zip(f["vertices"].rotate) }
    expect(halves.uniq.length).to eq(halves.length)
    missing = halves.reject { |a, b| halves.include?([b, a]) }
    expect(missing).to be_empty, "#{body.name} has open edges #{missing.first(3).inspect}"
  end

  def world_box(body)
    points = body.mesh["vertices"].map { _1["position"] }
    [points.transpose.map(&:min), points.transpose.map(&:max)]
  end
end
World(SectionTransformHelpers)

Given("the selection scope is {string}") do |scope|
  doc.selection.scope = scope.tr(" ", "_")
end

Then("{string} should be closed and keep only what lies below {float} mm and above {float} mm") do |name, below, above|
  body = body_named(name)
  expect_closed(body)
  heights = body.mesh["vertices"].map { _1["position"][2] }
  expect(heights.reject { _1 <= below + 1e-9 || _1 >= above - 1e-9 }).to be_empty
  expect(heights).to include(be_within(1e-9).of(below), be_within(1e-9).of(above))
end

Then(/^the slice "([^"]+)" should be closed and reach from \((.+)\) to \((.+)\)$/) do |name, from, to|
  body = body_named(name)
  expect_closed(body)
  lo, hi = world_box(body)
  expect_point(lo, xyz(from))
  expect_point(hi, xyz(to))
end

Then("the slice {string} should be selected instead of {string}") do |name, _original|
  expect(doc.selection.items).to eq([body_named(name).ref])
end

Then(/^moving "([^"]+)" along ([UWN]) by ([\d.]+) mm should fail with "([^"]+)"$/) do |name, axis, d, message|
  expect { doc.transform.move(along: axis.downcase.to_sym, distance: d.to_f, elements: [body_named(name).ref]) }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq(message) }
end

Then("there should be no transform gizmo") do
  expect { doc.transform.gizmo }
    .to raise_error(SketchLinux::ApiError) { expect(_1.message_id).to eq("Select something to transform") }
end
