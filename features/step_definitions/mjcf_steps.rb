# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Physics tags and export to MuJoCo (MJCF).
require "tmpdir"

def hinge(name, axis: [0, 0, 1], range: nil)
  { name: name, kind: "hinge", axis: axis, range: range }.compact
end

# The `<tag …>` elements of the exported XML, as attribute Hashes.
def xml_elements(tag) = @xml.scan(%r{<#{tag}\s([^>]*?)/?>}).map { |(a)| a.scan(/(\w+)="([^"]*)"/).to_h }

# Height along Z of a binary STL file: 80 header bytes, a count, then 50 bytes per triangle.
def stl_height(path)
  data = File.binread(path)
  count = data.byteslice(80, 4).unpack1("V")
  z = (0...count).flat_map { |i| (0...3).map { |v| data.byteslice(84 + (i * 50) + 12 + (v * 12) + 8, 4).unpack1("e") } }
  z.max - z.min
end

When("I give the leg a density of {int} kg\\/m³ and a hinge joint {string} about Y from {int} to {int} degrees") \
do |density, name, low, high|
  @leg.update_mjcf(density: density, joints: [hinge(name, axis: [0, 1, 0], range: [low, high])])
end

Given("the leg has a hinge joint {string}") do |name|
  @leg.update_mjcf(joints: [hinge(name)])
end

Then("the leg should have a density of {int} kg\\/m³") do |density|
  expect(@leg.mjcf["density"]).to eq(density)
end

Then("the leg should have a joint {string} of type {string}") do |name, kind|
  joint = @leg.mjcf["joints"].find { _1["name"] == name }
  expect(joint).not_to be_nil
  expect(joint["kind"]).to eq(kind)
end

When("I set the time step to {float} s and add a position actuator {string} for {string}") do |step, name, joint|
  actuator = { name: name, kind: { position: { kp: 10 } }, object: @leg.id, joint: joint }
  doc.mjcf_model = doc.mjcf_model.merge("timestep" => step, "actuators" => [actuator])
end

Given("the simulation has a motor actuator {string} for {string} on every instance") do |name, joint|
  actuator = { name: name, kind: "motor", object: @leg.id, joint: joint }
  doc.mjcf_model = doc.mjcf_model.merge("actuators" => [actuator])
end

Then("the simulation time step should be {float} s") do |step|
  expect(doc.mjcf_model["timestep"]).to eq(step)
end

Then("the simulation should have an actuator {string}") do |name|
  expect(doc.mjcf_model["actuators"].map { _1["name"] }).to eq([name])
end

When("I export the document to MuJoCo") do
  @mjcf_path = File.join(Dir.mktmpdir("sketchlinux-mjcf"), "legs.xml")
  @mjcf = doc.export_mjcf(@mjcf_path)
  @xml = File.read(@mjcf_path)
end

Then("the MuJoCo model should have {int} bodies, {int} of them with a mesh in metres") do |bodies, meshes|
  expect(xml_elements("body").length).to eq(bodies)
  expect(xml_elements("geom").count { _1["type"] == "mesh" }).to eq(meshes)
  expect(xml_elements("compiler").first["angle"]).to eq("degree")
  # The STL files are in metres: the leg is 0.1 m long.
  heights = @mjcf["meshes"].map { |path| stl_height(path) }
  expect(heights).to all(be_within(1e-6).of(0.1))
end

Then("the MuJoCo model should have the joints {string} and {string}") do |a, b|
  expect(xml_elements("joint").map { _1["name"] }).to contain_exactly(a, b)
end

Then("the MuJoCo model should have the actuators {string} and {string}") do |a, b|
  expect(xml_elements("motor").map { _1["name"] }).to eq([a, b])
end

Then("the instances should share {int} exported mesh file(s)") do |n|
  expect(@mjcf["meshes"].length).to eq(n)
  @mjcf["meshes"].each { |path| expect(File.size(path)).to be > 84 }
end

When("I try to give the leg both a mass and a density") do
  @error = capture_api_error { @leg.update_mjcf(mass: 1.0, density: 1000) }
end

Then("the leg should have no physics tags") do
  expect(@leg.mjcf).to eq({})
end
