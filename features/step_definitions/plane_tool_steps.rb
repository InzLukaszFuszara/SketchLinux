# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Placing, viewing and saving sketch planes (ROADMAP §7 M3.3). Clicks and drags use pixels of an
# 800 × 600 view, as the picking scenarios do.
PLANE_VIEWPORT = [800, 600].freeze

def add_v(a, b) = a.zip(b).map { |x, y| x + y }
def scale_v(a, k) = a.map { _1 * k }
def px(point) = doc.camera.project(point, viewport: PLANE_VIEWPORT)

Given("a box of {int} mm seen from the Iso view") do |mm|
  SketchLinux.reset!(locale: LOCALE)
  @box = doc.add_box(size: [mm, mm, mm], name: "Box")
  doc.camera.set_view("Iso")
  inside = lambda do
    corners([0, 0, 0], [mm, mm, mm]).all? do |c|
      x, y = px(c)
      x.between?(100, PLANE_VIEWPORT[0] - 100) && y.between?(100, PLANE_VIEWPORT[1] - 100)
    end
  end
  20.times { inside.call ? break : doc.camera.zoom(0.7, viewport: PLANE_VIEWPORT) }
  expect(inside.call).to be(true)
  @initial_hash = doc.state_hash
end

When("I click the corner {vector} to place the origin") do |point|
  @snapped = doc.active_plane.pick_origin(px(point), viewport: PLANE_VIEWPORT)
end

When("I click the point {vector} to place the origin") do |point|
  @snapped = doc.active_plane.pick_origin(px(point), viewport: PLANE_VIEWPORT)
end

Then("the origin should have snapped to a vertex") { expect(@snapped).to eq(:vertex) }
Then("the origin should have snapped to a face") { expect(@snapped).to eq(:face) }
Then("the origin should have snapped to the plane") { expect(@snapped).to eq(:plane) }

Then("the plane origin should be within {float} mm of {vector}") do |tolerance, point|
  expect(doc.active_plane.origin).to be_close_to_vector(point, tolerance)
end

When("I drag the U arrow of the gizmo by {float} mm") do |mm|
  plane = doc.active_plane
  o = plane.origin
  path = [px(o), px(add_v(o, scale_v(plane.u, mm / 2.0))), px(add_v(o, scale_v(plane.u, mm)))]
  plane.drag_gizmo(:u, path, viewport: PLANE_VIEWPORT)
end

When("I drag the ring about U of the gizmo by {float}°") do |degrees|
  plane = doc.active_plane
  o = plane.origin
  w = plane.w
  n = plane.normal
  ring = lambda do |deg|
    t = deg * Math::PI / 180
    px(add_v(o, add_v(scale_v(w, 400 * Math.cos(t)), scale_v(n, 400 * Math.sin(t)))))
  end
  plane.drag_gizmo(:tilt_u, [0, degrees / 3, 2 * degrees / 3, degrees].map(&ring), viewport: PLANE_VIEWPORT)
end

When("I drag the ring about N of the gizmo by {float}°") do |degrees|
  plane = doc.active_plane
  o = plane.origin
  u = plane.u
  w = plane.w
  ring = lambda do |deg|
    t = deg * Math::PI / 180
    px(add_v(o, add_v(scale_v(u, 400 * Math.cos(t)), scale_v(w, 400 * Math.sin(t)))))
  end
  plane.drag_gizmo(:turn_n, [0, degrees / 3, 2 * degrees / 3, degrees].map(&ring), viewport: PLANE_VIEWPORT)
end

NUDGE_KEYS = { "Right" => :u, "Left" => :"-u", "Up" => :w, "Down" => :"-w",
               "Page Up" => :n, "Page Down" => :"-n" }.freeze

When(/^I press Shift\+(Right|Left|Up|Down|Page Up|Page Down) on the gizmo (once|\d+ times)$/) do |key, times|
  count = times == "once" ? 1 : times.to_i
  count.times { doc.active_plane.nudge(NUDGE_KEYS.fetch(key)) }
end

When("I switch off the plane grid") { doc.view.style(plane_grid: false) }
When("I switch on the plane grid") { doc.view.style(plane_grid: true) }

Then("the view should not draw the plane grid") do
  expect(doc.view.style["plane_grid"]).to be(false)
end

Then("the view should draw the plane grid") do
  expect(doc.view.style["plane_grid"]).to be(true)
end

When("I look at the plane {string}") do |name|
  @looked_at = plane_named(name)
  @look = doc.camera.look_at_plane(@looked_at)
end

Then("the camera's back axis should be the normal of the plane {string}") do |name|
  expect(doc.camera.back).to be_close_to_vector(plane_named(name).normal, 1e-9)
end

Then("the camera's right axis should be the U axis of the plane {string}") do |name|
  expect(doc.camera.right).to be_close_to_vector(plane_named(name).u, 1e-9)
end

Given("the camera looks from the {string}") do |view|
  doc.camera.set_view(view)
end

Then("the camera's back axis should be opposite to the normal of the plane {string}") do |name|
  expect(doc.camera.back).to be_close_to_vector(plane_named(name).normal.map(&:-@), 1e-9)
end

Then("the camera's up axis should be the W axis of the plane {string}") do |name|
  expect(doc.camera.up).to be_close_to_vector(plane_named(name).w, 1e-9)
end

Then("the camera's right axis should point against the U axis of the plane {string}") do |name|
  expect(doc.camera.right).to be_close_to_vector(plane_named(name).u.map(&:-@), 1e-9)
end

Then("the camera should turn in an animation") do
  expect(@look["transition_ms"]).to be_positive
  expect(doc.camera.state["pivot"]).to be_close_to_vector(@looked_at.origin, 1e-9)
end

When("I save the active plane as {string}") do |name|
  doc.active_plane.save_as(name)
end

Then("the last undo step should be {string}") do |label|
  expect(doc.undo_stack["undo"].last).to eq(label)
end
