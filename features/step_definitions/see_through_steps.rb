# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# See-through pass (ROADMAP §3.15 *Rules*, §7 M3.7): the previewed move, "selected elsewhere"
# markers and ghosts of earlier slab positions.

Given("the points of the cylinder at height {float} mm are selected") do |z|
  doc.selection.filter = [:vertex]
  refs = cylinder_points.select { |_, p| (p[2] - z).abs < 1e-9 }.keys
  expect(refs).not_to be_empty
  doc.selection.pick(refs)
end

When("I start moving the selection along the frame's N axis") do
  @hash_before_preview = doc.state_hash
  @preview_distance = 5.0
  @see_through = doc.view.preview_move(along: :n, distance: @preview_distance)
end

When("I end the move preview") do
  doc.view.cancel_preview
end

Then("no move should be previewed") do
  seen = doc.view.see_through
  expect(seen["preview"]).to be_nil
  expect(seen["affected"].map { _1["moved"] }).to eq(seen["affected"].map { _1["point"] })
end

Then("the model should be unchanged by the preview") do
  expect(doc.state_hash).to eq(@hash_before_preview)
end

Then("the selected points should be drawn in the see-through highlight pass") do
  expect(@see_through["preview"]).not_to be_nil
  affected = @see_through["affected"].map { _1["element"] }
  expect(affected).not_to be_empty
  expect(affected).to match_array(doc.selection.items)
  expect(@see_through["affected"].map { _1["inside"] }).to all(be(true))
end

Then("each should be shown {float} mm further along the frame's N axis") do |d|
  normal = doc.active_plane.normal
  @see_through["affected"].each do |m|
    expect(m["weight"]).to eq(1.0)
    expected = m["point"].zip(normal).map { |x, n| x + d * n }
    expect(m["moved"]).to be_close_to_vector(expected, 1e-9)
  end
end

When("I move the sketch plane to height {float} mm") do |h|
  plane = doc.active_plane
  plane.origin = plane.origin[0, 2] + [h]
end

Then("the points selected at height {float} mm should be drawn with the {string} marker") do |_h, marker|
  expect(marker).to eq("selected elsewhere")
  seen = doc.view.see_through
  selected = doc.selection.items
  expect(selected).not_to be_empty
  expect(seen["elsewhere"].map { _1["element"] }).to match_array(selected)
  expect(seen["elsewhere"].map { _1["inside"] }).to all(be(false))
  expect(seen["selected"]).to be_empty
end

Then("the slab at height {float} mm should be shown as a ghost") do |h|
  ghosts = doc.view.see_through["ghosts"]
  expect(ghosts.size).to eq(1)
  expect(ghosts.first["reference"][2]).to be_within(1e-9).of(h)
  expect(ghosts.first["normal"]).to be_close_to_vector([0, 0, 1], 1e-12)
end

Then("no earlier slab should be shown as a ghost") do
  expect(doc.view.see_through["ghosts"]).to be_empty
end

When("I stop isolating the slab") do
  doc.view.slab.isolate = false
end
