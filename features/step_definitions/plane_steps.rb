# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
TOLERANCE = 1e-4

Given("a new empty document") do
  SketchLinux.reset!(locale: LOCALE)
  @initial_hash = doc.state_hash
end

When("I set the sketch plane vector to {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @error = capture_api_error { doc.active_plane.pov = [x, y, z] }
end

Then("the active sketch plane vector should be {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  expect(doc.active_plane.pov).to be_close_to_vector([x, y, z], TOLERANCE)
end

Then("the sketch plane normal should be approximately {vector}") do |expected|
  expect(doc.active_plane.normal).to be_close_to_vector(expected, TOLERANCE)
end

Then("the plane axes u and w should be the world X and Y axes") do
  plane = doc.active_plane
  expect(plane.u).to be_close_to_vector([1, 0, 0], TOLERANCE)
  expect(plane.w).to be_close_to_vector([0, 1, 0], TOLERANCE)
end

Then("the plane axis w should point up along {axis}") do |axis|
  expect(doc.active_plane.w).to be_close_to_vector(axis, TOLERANCE)
end

Then("the vector readout should show a tilt of {float}° rising towards {axis}") do |angle, axis|
  tilt = doc.active_plane.tilt
  expect(tilt.angle_deg).to be_within(TOLERANCE).of(angle)
  expect(tilt.rising_towards).to be_close_to_vector(axis.first(2), TOLERANCE)
end

Then("the sketch plane should be unchanged") do
  expect(doc.state_hash).to eq(@initial_hash)
end

Then("I should see the message {string}") do |english|
  expect(@error).not_to be_nil
  expect(@error.message_id).to eq(english)
  expect(@error.localized_message).to eq(SketchLinux.t(english))
  # @i18n: in another language the text must really be translated.
  expect(@error.localized_message).not_to eq(english) unless LOCALE == "en"
end
