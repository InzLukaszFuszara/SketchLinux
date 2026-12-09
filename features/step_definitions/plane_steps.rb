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

When("I place the plane origin at {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @error = capture_api_error { doc.active_plane.origin_percent = [x, y, z] }
end

Given("the plane origin is at {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  doc.active_plane.origin_percent = [x, y, z]
end

When("I turn the plane by {float}° X, {float}° Y, {float}° Z") do |x, y, z|
  @error = capture_api_error { doc.active_plane.angles = [x, y, z] }
end

When("I type the angles {string}") do |text|
  @initial_hash ||= doc.state_hash
  @error = capture_api_error { doc.active_plane.angles = text }
end

Then("the active plane should be turned by {float}° X, {float}° Y, {float}° Z") do |x, y, z|
  expect(doc.active_plane.angles).to be_close_to_vector([x, y, z], TOLERANCE)
end

Then("the plane axis u should be approximately {vector}") do |expected|
  expect(doc.active_plane.u).to be_close_to_vector(expected, TOLERANCE)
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

def plane_named(name)
  doc.planes[name] or raise "no plane #{name.inspect} (have #{doc.planes.map(&:name).inspect})"
end

When("I add a plane {string} with vector {float} % X, {float} % Y, {float} % Z at {vector}") do |name, x, y, z, origin|
  doc.planes.add(name: name, pov: SketchLinux::Pov.new(x, y, z), origin: origin)
end

Given("a plane {string} with vector {float} % X, {float} % Y, {float} % Z") do |name, x, y, z|
  doc.planes.add(name: name, pov: [x, y, z])
end

When("I make the plane {string} active") do |name|
  plane_named(name).activate
end

Given("the plane {string} is active") do |name|
  doc.planes.active = plane_named(name)
end

When("I delete the plane {string}") do |name|
  @error = capture_api_error { plane_named(name).delete }
end

When("I rename the plane {string} to {string}") do |name, new_name|
  plane_named(name).name = new_name
end

When("I drag the origin of the plane {string} up to {float} mm in {int} steps") do |name, height, steps|
  plane = plane_named(name)
  (1..steps).each { |i| plane.set_origin([0, 0, height * i / steps], at_ms: 1000 + (i * 16)) }
  doc.end_drag
end

Then("the active sketch plane should be {string} with its origin at {vector}") do |name, origin|
  active = doc.active_plane
  expect(active.name).to eq(name)
  expect(active).to be_active
  expect(active.origin).to be_close_to_vector(origin, TOLERANCE)
  expect(doc.planes.active).to eq(plane_named(name))
end

Then("the document should have {int} sketch plane(s)") do |count|
  expect(doc.planes.size).to eq(count)
  expect(doc.planes.first).to be_floor_plan
end

Then("the document should have a plane {string}") do |name|
  expect(doc.planes[name]).not_to be_nil
end

When("I parse {string} as a vector") do |text|
  @parsed = SketchLinux::Pov.parse(text)
end

Then("the parsed vector should be {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  expect(@parsed).to eq(SketchLinux::Pov.new(x, y, z))
  expect(@parsed.normal).to be_close_to_vector(SketchLinux::Native::Plane.frame(@parsed.to_a)["n"], TOLERANCE)
end

Then("the parsed vector should tilt the plane by {float}° rising towards {axis}") do |angle, axis|
  tilt = @parsed.tilt
  expect(tilt.angle_deg).to be_within(TOLERANCE).of(angle)
  expect(tilt.rising_towards).to be_close_to_vector(axis.first(2), TOLERANCE)
  expect(@parsed.frame["w"]).to be_close_to_vector(SketchLinux::Native::Plane.frame(@parsed.to_a)["w"], TOLERANCE)
end

# Scale of 100 % (ROADMAP §3.1)

Given("the sketch plane vector is {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  doc.active_plane.pov = [x, y, z]
end

When("I set the scale of 100 % to {string}") do |text|
  if text.include?("%")
    doc.active_plane.pov_text = text
  else
    doc.active_plane.pov_scale = text
  end
end

Given("the scale of 100 % of the active plane is {string}") do |text|
  doc.active_plane.pov_scale = text
end

When("I set the default scale of 100 % to {string}") do |text|
  doc.pov_scale = text
end

When("I choose the metre preset {string}") do |label|
  doc.active_plane.pov_scale = doc.pov_scale_presets.fetch(label)
end

Then("the scale of 100 % of the active plane should be {float} mm") do |mm|
  expect(doc.active_plane.pov_scale).to be_within(1e-9).of(mm)
  expect(doc.active_plane.to_pov.scale).to be_within(1e-9).of(mm)
end

Then("the default scale of 100 % should be {float} mm") do |mm|
  expect(doc.pov_scale).to be_within(1e-9).of(mm)
end

Then("the POV vector should have length {float} mm") do |length|
  plane = doc.active_plane
  expect(plane.vector_length).to be_within(TOLERANCE).of(length)
  expect(plane.to_pov.vector).to be_close_to_vector(plane.vector, TOLERANCE)
end

Then("the POV vector should be {vector} with length {float} mm") do |vector, length|
  expect(doc.active_plane.vector).to be_close_to_vector(vector, TOLERANCE)
  step "the POV vector should have length #{length} mm"
end

When("I enter the length {string} in a length field") do |text|
  @error = capture_api_error { @mm = SketchLinux::Units.parse(text) }
end

Then("the metre presets should be labelled in the UI language") do
  labels = doc.pov_scale_presets.keys
  expect(labels).to eq(LOCALE == "pl" ? ["0,1 m", "1 m", "10 m", "100 m"] : ["0.1 m", "1 m", "10 m", "100 m"])
end

# Size of the active plane

When("I set the size of the active plane to {string}") do |text|
  @error = capture_api_error { doc.active_plane.size = text }
end

Given("the size of the active plane is {string}") do |text|
  doc.active_plane.size = text
end

Then("the active plane should be {float} mm wide and {float} mm high") do |width, height|
  expect(doc.active_plane.size).to be_close_to_vector([width, height], 1e-9)
end

Then("the active plane should be sized to the model") do
  expect(doc.active_plane.size).to be_nil
end
