# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "oracle" # expected values come from the independent oracle (ROADMAP §6.1)

VIEWPORT = [800, 600].freeze

Given("the sample torus is open") do
  doc.load_sample("torus")
end

Given("the camera looks at the origin from the Front view") do
  doc.camera.set_view("Front")
  @before = doc.camera.orientation
end

Then("the viewport should match the reference image {string}") do |name|
  expect_matches_reference(name)
end

When("I drag from the viewport centre horizontally by {float} % of the trackball radius") do |pct|
  w, h = VIEWPORT
  radius_px = 0.9 * [w, h].min / 2.0
  cx = w / 2.0
  cy = h / 2.0
  doc.camera.drag([[cx, cy], [cx + radius_px * pct / 100.0, cy]], viewport: VIEWPORT)
end

Then("the camera should have orbited by {float}° about the view's vertical axis") do |deg|
  after = doc.camera.orientation
  # 70.71 % is 1/√2 rounded to four digits, so allow 0.01°.
  expect(Quat.angle_between(@before, after)).to be_within(0.01).of(deg)
  axis = Quat.relative_axis(@before, after)
  expect(axis[1].abs).to be_within(1e-9).of(1.0)
end

When("I drag in a circle and release at the point where I pressed") do
  start = [300.0, 260.0]
  circle = (0..48).map { |i| a = 2 * Math::PI * i / 48; [400 + 150 * Math.cos(a), 300 + 150 * Math.sin(a)] }
  doc.camera.drag([start, *circle, start], viewport: VIEWPORT)
end

Then("the camera orientation should equal the orientation before the drag") do
  expect(Quat.dot(doc.camera.orientation, @before).abs).to be_within(1e-12).of(1.0)
end

When("I orbit upwards in {int} keyboard steps of {float}°") do |steps, deg|
  @ups = [doc.camera.up]
  steps.times do
    doc.camera.orbit_step(horizontal: false, degrees: -deg)
    @ups << doc.camera.up
  end
end

Then("the camera orientation should equal the starting orientation within {word}") do |tol|
  expect(1.0 - Quat.dot(doc.camera.orientation, @before).abs).to be <= Float(tol)
end

Then("the view's up axis should never change by more than {float}° between two steps") do |deg|
  @ups.each_cons(2) { |a, b| expect(vector_angle_deg(a, b)).to be <= deg }
end

When("I perform {int} random trackball drags") do |count|
  rng = Random.new(20_261_205)
  count.times do
    doc.camera.drag([[rng.rand(800.0), rng.rand(600.0)], [rng.rand(800.0), rng.rand(600.0)]], viewport: VIEWPORT)
  end
end

Then("the camera quaternion length should be {int} within {word}") do |one, tol|
  expect(Quat.length(doc.camera.orientation)).to be_within(Float(tol)).of(one)
end

When("I click the {string} face of the navigation cube") do |view|
  @halfway = doc.camera.set_view(view, progress: 0.5)["orientation"]
  @target_view = view
  doc.camera.set_view(view)
end

Then("halfway through the animation the camera orientation should equal slerp\\(Front, Top, {float})") do |t|
  front = Oracle::Camera.standard("Front")
  top = Oracle::Camera.standard("Top")
  expected = Oracle::Camera.slerp(front, top, t).map(&:to_f)
  expect(Quat.dot(@halfway, expected).abs).to be_within(1e-9).of(1.0)
end

Then("at the end the camera should look straight down at the floor plan") do
  expect(doc.camera.back).to be_close_to_vector([0, 0, 1], 1e-9)
end

Given("the orbit mode is {string}") do |mode|
  doc.camera.mode = mode
end

Then("the view's up axis should stay in the plane spanned by the world Z axis and the view direction") do
  expect(doc.camera.right[2].abs).to be <= 1e-9
end
