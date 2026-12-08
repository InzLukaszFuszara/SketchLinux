# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "oracle" # expected values come from the independent oracle (ROADMAP §6.1)

VIEWPORT = [800, 600].freeze

Given("the sample torus is open") do
  @bounds = doc.load_sample("torus")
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
  circle = (0..48).map do |i|
    a = 2 * Math::PI * i / 48
    [400 + 150 * Math.cos(a), 300 + 150 * Math.sin(a)]
  end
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
  @transition = doc.camera.set_view(view)["transition_ms"]
end

Given("the system asks for reduced motion") do
  doc.view.style(reduced_motion: true)
end

Then("the camera should look straight down at the floor plan immediately") do
  expect(@transition).to eq(0)
  expect(doc.camera.back).to be_close_to_vector([0, 0, 1], 1e-9)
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

When("I zoom in by a factor of {float} at pixel \\({int}, {int})") do |factor, x, y|
  state = doc.camera.state
  @distance_before ||= state["distance"]
  # The world point under the cursor at the pivot's depth (independent formula, ROADMAP [MATH-14.5]).
  w, h = VIEWPORT
  half = state["distance"] * Math.tan(state["fov_y_deg"] * Math::PI / 360)
  xn = 2.0 * x / w - 1
  yn = 1 - 2.0 * y / h
  @under_cursor ||= state["pivot"].each_index.map do |i|
    state["pivot"][i] + state["right"][i] * xn * half * w / h + state["up"][i] * yn * half
  end
  doc.camera.zoom(factor, at: [x, y], viewport: VIEWPORT)
end

Then("the point that was under the cursor should still be at pixel \\({int}, {int})") do |x, y|
  expect(doc.camera.project(@under_cursor, viewport: VIEWPORT)).to be_close_to_vector([x, y], 1e-6)
end

Then("the camera distance should be within {float} % of the distance before zooming") do |pct|
  expect((doc.camera.state["distance"] - @distance_before).abs / @distance_before * 100).to be <= pct
end

# --- Orbit about the point under the cursor ([MATH-14.7]) -----------------------------------

# Pixel of the torus ring's front surface: the tube centre on the +X side, seen from the Front.
def torus_ring_pixel
  lo = @bounds["min"]
  hi = @bounds["max"]
  centre_z = (lo[2] + hi[2]) / 2.0
  doc.camera.project([40.0, 0.0, centre_z], viewport: VIEWPORT)
end

When("I press the middle button over the top of the torus and drag") do
  x, y = torus_ring_pixel
  @press = [x, y - 8.0] # towards the top of the tube
  @drag = doc.camera.drag([@press, [x + 60, y + 20], [x + 140, y + 55]], viewport: VIEWPORT, about: :cursor)
end

Then("the point of the torus under the cursor should stay at the same place on screen") do
  centre = @drag["orbit_centre"]
  expect(centre).not_to be_nil, "the press point should have hit the torus"
  expect(Quat.angle_between(@before, doc.camera.orientation)).to be > 5.0
  expect(doc.camera.project(centre, viewport: VIEWPORT)).to be_close_to_vector(@press, 1e-6)
end

When("I press the middle button over the background and drag") do
  @pivot_before = doc.camera.state["pivot"]
  @drag = doc.camera.drag([[20, 20], [120, 60]], viewport: VIEWPORT, about: :cursor)
end

Then("the camera should have orbited about the pivot") do
  expect(@drag["orbit_centre"]).to be_nil
  expect(Quat.angle_between(@before, doc.camera.orientation)).to be > 5.0
  expect(doc.camera.state["pivot"]).to be_close_to_vector(@pivot_before, 1e-9)
end

# --- Navigation cube ([MATH-14.6]) ----------------------------------------------------------

Then("the navigation cube should offer {int} different views") do |count|
  @views = doc.camera.cube_views
  expect(@views.size).to eq(count)
  expect(@views.map { _1["direction"] }.uniq.size).to eq(count)
  expect(@views.map { _1["name"] }.uniq.size).to eq(count)
end

Then("every view should look along the oracle's direction for its faces, edges and corners") do
  @views.each do |v|
    expected = Oracle::Camera.cube_view(*v["direction"]).map(&:to_f)
    actual = doc.camera.set_view(v["name"])["orientation"]
    expect(Quat.dot(actual, expected).abs).to be_within(1e-12).of(1.0), v["name"]
  end
end

Then("the camera should look along {vector}") do |direction|
  n = Math.sqrt(direction.sum { _1 * _1 })
  expect(doc.camera.back.map(&:-@)).to be_close_to_vector(direction.map { _1 / n }, 1e-9)
end

Then("the view's up axis should be upright") do
  expect(doc.camera.up[2]).to be_positive
  expect(doc.camera.right[2].abs).to be <= 1e-9
end

Then("the view's up axis should be the Z axis") do
  expect(doc.camera.up).to be_close_to_vector([0, 0, 1], 1e-9)
end

Then("the view's up axis should be the Y axis") do
  expect(doc.camera.up).to be_close_to_vector([0, 1, 0], 1e-9)
end

# --- Picking and selection --------------------------------------------------------------------

When("I pick at the centre of the torus ring in the Front view") do
  @pick_at = torus_ring_pixel
  @picked = doc.view.pick(@pick_at, viewport: VIEWPORT, radius: 0)
end

When("I pick at pixel \\({int}, {int})") do |x, y|
  @picked = doc.view.pick([x, y], viewport: VIEWPORT)
end

Then("a face should be picked") do
  expect(@picked).not_to be_nil
  expect(@picked["kind"]).to eq("face")
end

Then("nothing should be picked") do
  expect(@picked).to be_nil
end

Then("the picked point should lie on the screen under the cursor within {float} px") do |tol|
  expect(doc.camera.project(@picked["point"], viewport: VIEWPORT)).to be_close_to_vector(@pick_at, tol)
end

Then("the picked point should lie on the torus within {float} mm") do |tol|
  x, y, z = @picked["point"]
  centre_z = (@bounds["min"][2] + @bounds["max"][2]) / 2.0
  rho = Math.hypot(x, y)
  expect((Math.hypot(rho - 40.0, z - centre_z) - 14.0).abs).to be <= tol
end

When("I select the picked element") do
  doc.view.select([@picked["element"]])
end

Then("the selection should hold exactly the picked element") do
  expect(doc.view.selection).to eq([@picked["element"]])
  expect(doc.selection.count_by_kind).to eq({ @picked["kind"] => 1 })
end

Given("the dark theme") do
  doc.view.style(theme: :dark)
end
