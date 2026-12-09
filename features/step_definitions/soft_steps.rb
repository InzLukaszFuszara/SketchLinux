# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Soft-selection falloff (ROADMAP §3.8, §7 M3.9). The expected weights are computed here with
# the oracle ([MATH-8.1], [MATH-8.2]) from the vertex positions, not by the program.
require "oracle"

module SoftHelpers
  def soft = doc.selection.soft

  # Weights by the program, keyed by the vertex reference.
  def soft_weights = soft.weights(all: true)

  # The falloff frame: the active plane's axes, from its angles by the oracle.
  def soft_axes(state = soft.state) = Oracle::Plane.frame_from_angles(state["angles"])

  def soft_distance(point, state = soft.state)
    Oracle::Falloff.soft_distance_in(state["centre"], soft_axes(state), state["radii"], point)
  end

  def oracle_weight(point, state = soft.state)
    Oracle::Falloff.weight(state["profile"], soft_distance(point, state), state["r_in"], state["r_out"])
  end

  # [distance, weight] of every cylinder point, nearest first.
  def weights_by_distance
    weights = soft_weights
    cylinder_points.map { |ref, p| [soft_distance(p), weights.fetch(ref)] }.sort_by(&:first)
  end
end
World(SoftHelpers)

def set_soft(centre, r_in, r_out)
  soft.set(center: centre, r_in: r_in, r_out: r_out)
end

When("I set a soft selection centred at {vector} with inner radius {string} and outer radius {string}") do |c, r_in, r_out|
  set_soft(c, r_in, r_out)
end

Given("a soft selection centred at {vector} with inner radius {string} and outer radius {string}") do |c, r_in, r_out|
  set_soft(c, r_in, r_out)
end

When("I choose the falloff profile {string}") do |name|
  soft.set(profile: name)
end

When("I change the outer radius to {string}") do |text|
  soft.set(r_out: text)
end

When("I try to change the inner radius to {string}") do |text|
  @error = capture_api_error { soft.set(r_in: text) }
end

When("I tilt the sketch plane to vector {float} % X, {float} % Y, {float} % Z and give the falloff axis factors {vector}") do |x, y, z, radii|
  doc.active_plane.pov = [x, y, z]
  soft.set(radii: radii)
end

When("a script tries to tilt the falloff frame on its own") do
  @error = capture_api_error { SketchLinux.client.call("selection.set_soft", { pov: [0, 0, 100] }) }
end

Then("the script should be told that the falloff frame is the active plane's") do
  expect(@error).not_to be_nil
  expect(@error.message).to include("the soft selection's frame is the active plane's")
end

Then("the falloff axes should be the sketch plane's") do
  plane = doc.active_plane
  expected = Oracle::Plane.frame_from_angles(plane.angles)
  soft.axes.zip(%w[u w n]).each { |axis, k| expect(axis).to be_close_to_vector(expected[k].map(&:to_f), 1e-9) }
end

When("I centre the soft selection on the selection with outer radius {string}") do |text|
  soft.set(center: :selection, r_in: "0 mm", r_out: text)
end

Given("the points of the cylinder at height {float} mm are selected") do |z|
  doc.selection.filter = [:vertex]
  refs = cylinder_points.select { |_, p| (p[2] - z).abs < 1e-9 }.keys
  expect(refs).not_to be_empty
  doc.selection.pick(refs)
end

Then("every point within {float} mm of the centre should have weight {int}") do |d, w|
  near = weights_by_distance.select { |dist, _| dist <= d }
  expect(near).not_to be_empty
  expect(near.map(&:last)).to all(eq(w))
end

Then("every point farther than {float} mm from the centre should have weight {int}") do |d, w|
  far = weights_by_distance.select { |dist, _| dist > d }
  expect(far).not_to be_empty
  expect(far.map(&:last)).to all(eq(w))
end

Then("the weights should decrease monotonically with the distance from the centre") do
  weights_by_distance.each_cons(2) { |(_, a), (_, b)| expect(a + 1e-12).to be >= b }
  expect(weights_by_distance.map(&:last).uniq.size).to be > 2
end

Then("every weight should match the oracle") do
  state = soft.state
  weights = soft_weights
  expect(weights.size).to eq(cylinder_points.size)
  cylinder_points.each do |ref, p|
    expect(weights.fetch(ref)).to be_within(1e-9).of(oracle_weight(p, state).to_f)
  end
end

Then("the point {float} mm above the centre along the tilted normal direction should be weighted more than the point {float} mm along its first axis") do |a, b|
  state = soft.state
  frame = soft_axes(state)
  along = ->(axis, d) { Oracle::Vec.add(state["centre"].map(&:to_r), Oracle::Vec.scale(frame[axis], d.to_r)) }
  expect(oracle_weight(along.call("n", a), state)).to be > oracle_weight(along.call("u", b), state)
end

Then("the soft selection should use the profile {string} with radii {float} mm and {float} mm") do |profile, r_in, r_out|
  expect(soft.profile).to eq(profile.to_sym)
  expect(soft.r_in).to be_within(1e-9).of(r_in)
  expect(soft.r_out).to be_within(1e-9).of(r_out)
end

Then("the last timeline feature should be {string}") do |name|
  expect(timeline.features.last.name).to eq(name)
end

Then("the soft selection centre should be the mean of the selected points") do
  points = selected_points
  mean = (0..2).map { |i| points.sum { _1[i] } / points.size }
  expect(soft.center).to be_close_to_vector(mean, 1e-9)
end

Then("only points of the cylinder should be weighted") do
  refs = soft.weights.keys
  expect(refs).not_to be_empty
  expect(refs.map { SketchLinux::Ref.owner(_1) }.uniq).to eq([101])
end

# See-through pass (ROADMAP §3.15 *Rules*, §7 M3.7).
Given("a soft selection inside the slab with inner radius {float} mm and outer radius {float} mm") do |r_in, r_out|
  slab = doc.view.slab.state
  centre = [20, 0, slab["reference"][2]] # on the wall of the cylinder, in the slab's plane
  soft.set(center: centre, r_in: r_in, r_out: r_out)
  @hash_before_preview = doc.state_hash
end

When("I start moving the selection along the frame's N axis") do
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

Then("the affected vertices should be drawn in the see-through highlight pass") do
  expect(@see_through["preview"]).not_to be_nil
  affected = @see_through["affected"].map { _1["element"] }
  expected = cylinder_points.select { |_, p| oracle_weight(p).positive? }.keys
  expect(expected).not_to be_empty
  expect(affected).to match_array(expected)
  # Some of them lie inside the slab, some outside (drawn dashed at reduced intensity).
  expect(@see_through["affected"].map { _1["inside"] }.uniq).to contain_exactly(true, false)
end

Then("their highlight should show their soft-selection weights") do
  state = soft.state
  normal = soft_axes(state)["n"].map(&:to_f)
  @see_through["affected"].each do |m|
    w = oracle_weight(m["point"], state).to_f
    expect(m["weight"]).to be_within(1e-9).of(w)
    expected = m["point"].zip(normal).map { |x, n| x + w * @preview_distance * n }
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

When("I turn the soft selection off") do
  soft.clear
end

Then("there should be no soft selection") do
  expect(soft.set?).to be(false)
  expect(soft.state).to be_nil
end

Then("the soft selection should have outer radius {float} mm") do |r|
  expect(soft.r_out).to be_within(1e-9).of(r)
end

# The ring the program draws, against [MATH-8.3] by the oracle on the active plane.
def soft_ring(which) = soft.rings[which == "inner" ? 0 : 1]

Then("the {word} ring should be drawn about {vector} where the falloff cuts the plane") do |which, centre|
  state = soft.state
  r = state[which == "inner" ? "r_in" : "r_out"]
  plane_point = doc.active_plane.origin
  expected = Oracle::Falloff.ring_in_plane(state["centre"], soft_axes(state), state["radii"], r, plane_point)
  ring = soft_ring(which)
  expect(ring["centre"]).to be_close_to_vector(centre, 1e-9)
  expect(ring["centre"]).to be_close_to_vector(expected[0].map(&:to_f), 1e-9)
  expect(ring["radius"]).to be_within(1e-9).of(expected[1].to_f)
end

Then("the {word} ring should be drawn about {vector} with radius {float} mm") do |which, centre, radius|
  ring = soft_ring(which)
  expect(ring["centre"]).to be_close_to_vector(centre, 1e-9)
  expect(ring["radius"]).to be_within(1e-9).of(radius)
end

Then("the {word} ring should not be drawn, for the plane only touches it") do |which|
  expect(soft_ring(which)).to be_nil
end

Then("no earlier slab should be shown as a ghost") do
  expect(doc.view.see_through["ghosts"]).to be_empty
end

When("I stop isolating the slab") do
  doc.view.slab.isolate = false
end
