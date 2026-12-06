# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Soft-selection falloff (ROADMAP §3.8, §7 M3.9). The expected weights are computed here with
# the oracle ([MATH-8.1], [MATH-8.2]) from the vertex positions, not by the program.
require "oracle"

module SoftHelpers
  def soft = doc.selection.soft

  # Weights by the program, keyed by the vertex reference.
  def soft_weights = soft.weights(all: true)

  def soft_distance(point, state = soft.state)
    Oracle::Falloff.soft_distance(state["centre"], state["pov"], state["radii"], point)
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

When("I tilt the falloff frame to vector {float} % X, {float} % Y, {float} % Z with axis factors {vector}") do |x, y, z, radii|
  soft.set(pov: [x, y, z], radii: radii)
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
  frame = Oracle::Plane.frame(state["pov"])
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
