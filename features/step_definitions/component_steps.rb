# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Groups, components and tags (ROADMAP §7 M2).
require "tmpdir"

def top_z(body) = body.mesh["vertices"].map { |v| v["position"][2] }.max

Given("a leg body of {int} × {int} × {int} mm") do |x, y, z|
  @leg = doc.add_box(size: [x, y, z], name: "Leg")
end

Given("a second body of {int} × {int} × {int} mm") do |x, y, z|
  @second = doc.add_box(min: [20, 0, 0], size: [x, y, z], name: "Second")
end

Given("the leg is made into a component {string}") do |name|
  @instances = [doc.make_component([@leg], name: name)]
  expect(@instances.first).to be_a(SketchLinux::Component)
end

Given("{int} more instances of {string} are placed") do |n, _name|
  n.times { |i| @instances << @instances.first.place(translation: [(i + 1) * 30, 0, 0]) }
  expect(@instances.first.instances.length).to eq(n + 1)
end

def move_top_face_of(instance, mm)
  body = instance.bodies.first
  mesh = body.mesh
  z = mesh["vertices"].to_h { |v| [v["id"], v["position"][2]] }
  top_id = mesh["faces"].max_by { |f| f["vertices"].sum { |v| z[v] } / f["vertices"].size }["id"]
  top = SketchLinux::Ref.face(body.id, top_id)
  doc.move([0, 0, mm], elements: [top])
end

When("I move a face of the leg through one instance by {int} mm along Z") do |mm|
  move_top_face_of(@instances[1], mm)
end

Then("every instance of {string} should have the moved face") do |_name|
  @instances.each { |i| expect(top_z(i.bodies.first)).to eq(45.0) }
end

When("I make the last instance unique") do
  @instances.last.make_unique
end

When("I move a face of the leg through the last instance by {int} mm along Z") do |mm|
  move_top_face_of(@instances.last, mm)
end

Then("only the last instance should have the moved face") do
  expect(top_z(@instances.last.bodies.first)).to eq(45.0)
  @instances[0..-2].each { |i| expect(top_z(i.bodies.first)).to eq(40.0) }
end

Then("the other {int} instances should still share one definition") do |n|
  definitions = @instances[0..-2].map(&:definition).uniq
  expect(definitions.length).to eq(1)
  expect(@instances.first.instances.length).to eq(n)
  expect(@instances.last.definition).not_to eq(definitions.first)
end

When("I group both bodies as {string}") do |name|
  @groups ||= {}
  @groups[name] = doc.group([@leg, @second], name: name)
end

Then("the document should show {int} top-level element, a group with {int} bodies") do |n, m|
  top = doc.elements
  expect(top.length).to eq(n)
  expect(top.first.kind).to eq("group")
  expect(doc.elements(parent: top.first.id).map(&:kind)).to eq(["body"] * m)
end

When("I ungroup {string}") do |name|
  doc.ungroup(@groups.fetch(name))
end

Then("the document should show {int} top-level elements") do |n|
  expect(doc.elements.length).to eq(n)
end

When("I save the document and open it again") do
  @hash_before = doc.state_hash
  @file = File.join(Dir.mktmpdir("sketchlinux-files"), "table.skl")
  doc.save(@file)
  SketchLinux.reset!(locale: LOCALE)
  SketchLinux.open(@file)
end

Then("the state hash should be the same as before saving") do
  expect(doc.state_hash).to eq(@hash_before)
end

Then("the file should store {int} mesh(es)") do |n|
  expect(File.binread(@file).scan(%r{meshes/\h+\.cbor}).uniq.length).to eq(n)
end

# --- Tags ---------------------------------------------------------------------------------------

Given("two boxes {string} and {string}") do |a, b|
  @named = { a => doc.add_box(size: [10, 10, 10], name: a),
             b => doc.add_box(min: [0, 0, 20], size: [10, 10, 5], name: b) }
end

Given("a tag {string} on {string}") do |tag, name|
  @tags ||= {}
  @tags[tag] = doc.create_tag(tag)
  @named.fetch(name).tags = [@tags[tag]]
  expect(@named[name].tags.map(&:name)).to eq([tag])
end

When("I hide the tag {string}") do |tag|
  @tags.fetch(tag).visible = false
end

When("I lock the tag {string}") do |tag|
  @tags.fetch(tag).locked = true
end

Then("{string} should be hidden") do |name|
  expect(@named.fetch(name)).not_to be_visible
end

Then("only {string} and its elements should be selected") do |name|
  owners = doc.selection.items.map { |r| SketchLinux::Ref.owner(r) }.uniq
  expect(owners).to eq([@named.fetch(name).id])
end

When("I try to move {string} by {int} mm along X") do |name, mm|
  @before = @named.fetch(name).translation
  @error = capture_api_error { @named[name].move([mm, 0, 0]) }
end

Then("{string} should not have moved") do |name|
  expect(@named.fetch(name).translation).to eq(@before)
end

# --- Editing in place (ROADMAP §7 M3.12) ---------------------------------------------------

EDIT_VIEWPORT = [800, 600].freeze

Given("{int} more instance of {string} is placed") do |n, name|
  step("#{n} more instances of \"#{name}\" are placed")
end

Given("both instances are grouped as {string}") do |name|
  @groups ||= {}
  @groups[name] = doc.group(@instances, name: name)
end

Given("the view looks down on the legs") do
  doc.camera.set_view("Top")
end

def instance_named(which)
  { "first" => @instances.first, "second" => @instances[1], "last" => @instances.last }.fetch(which)
end

When("I open the {word} instance") do |which|
  instance_named(which).open
end

# The leg's top face, found in the definition of the open instance (or of the first one).
def leg_top_face
  holder = doc.editing.last || @instances.first
  body = SketchLinux::Component.new(SketchLinux.client, holder.id).bodies.first
  mesh = body.mesh
  z = mesh["vertices"].to_h { |v| [v["id"], v["position"][2]] }
  top = mesh["faces"].max_by { |f| f["vertices"].sum { |v| z[v] } / f["vertices"].size }
  SketchLinux::Ref.face(body.id, top["id"])
end

When("I move the top face of the open leg by {int} mm along Z") do |mm|
  doc.selection.pick([leg_top_face]) unless doc.selection.items == [leg_top_face]
  doc.move([0, 0, mm])
end

Then("the breadcrumbs should read {string}") do |text|
  expect(doc.breadcrumbs).to eq(text)
end

When("I close the open instance") do
  @closed = doc.close_editing
end

When("I close everything that is open") do
  @closed = doc.close_editing(all: true)
end

Then("nothing should be open") do
  expect(doc.editing).to be_empty
  expect(doc.breadcrumbs).to eq("")
end

Then("the {word} instance should be selected") do |which|
  expect(doc.selection.items).to eq([instance_named(which).ref])
end

Then("the group {string} should be selected") do |name|
  expect(doc.selection.items).to eq([@groups.fetch(name).ref])
end

Then("the editing path should be {string}, {string}") do |a, b|
  expect(doc.editing.map(&:name)).to eq([a, b])
  expect(doc.editing.last).to be_open
end

# Clicks the middle of an instance's top in the 3D view and selects what the click picks.
When("I click the top of the {word} instance") do |which|
  bounds = instance_named(which).bounds
  centre = [0, 1].map { |i| (bounds["min"][i] + bounds["max"][i]) / 2.0 } + [bounds["max"][2]]
  pixel = doc.camera.project(centre, viewport: EDIT_VIEWPORT)
  @picked = doc.view.pick(pixel.map(&:round), viewport: EDIT_VIEWPORT, radius: 0)
  expect(@picked).not_to be_nil, "nothing under the top of the #{which} instance"
  target = @picked["target"]
  target ? doc.selection.pick([target]) : doc.selection.clear
end

Then("the top face of the leg should be selected") do
  expect(@picked["inside"]).to be(true)
  expect(doc.selection.items).to eq([leg_top_face])
end

Then("the click should pick nothing, because the second instance is outside") do
  expect(@picked["inside"]).to be(false)
  expect(@picked["target"]).to be_nil
  expect(doc.selection.items).to be_empty
end

When("I try to open the leg body") do
  @error = capture_api_error { SketchLinux::Element.new(SketchLinux.client, @leg.id).open }
end
