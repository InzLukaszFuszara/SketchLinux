# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The component library (ROADMAP §7 M2).
require "fileutils"
require "tmpdir"

def library = doc.library

def library_part(name)
  library[name] or raise "no library part #{name.inspect}"
end

def instances_of_library
  doc.elements.select { |e| e.kind == "instance" }.map { |e| SketchLinux::Component.new(SketchLinux.client, e.id) }
end

After do
  FileUtils.rm_rf(@own_folder) if @own_folder
end

Then("the library should list {int} bundled parts") do |n|
  expect(library.items.count(&:bundled?)).to eq(n)
end

Then("the library should have the categories {string}, {string}, {string}, {string}, {string}, {string} and {string}") do |*names|
  expect(library.categories.values).to eq(names.map { SketchLinux.t(_1) })
end

Then("the category {string} should hold {int} parts") do |name, n|
  key = library.categories.key(SketchLinux.t(name))
  expect(library.items(category: key).length).to eq(n)
end

When("I search the library for {string}") do |text|
  @found = library.search(query: text)
end

When("I search the library for the translated name of {string}") do |english|
  @found = library.search(query: SketchLinux.t(english))
end

Then("the library should show the part {string}") do |name|
  @found ||= library.items
  expect(@found.map(&:name)).to include(name)
end

Then("the library should show the part {string} with its translated name") do |name|
  part = @found.find { _1.name == name }
  expect(part).not_to be_nil
  expect(part.label).to eq(SketchLinux.t(name))
  expect(part.label).not_to eq(name) unless LOCALE == "en"
end

Then("the library should show {int} parts, all in the category {string}") do |n, category|
  expect(@found.length).to eq(n)
  expect(@found.map(&:category_label).uniq).to eq([SketchLinux.t(category)])
end

When("I insert the library part {string} at {vector}") do |name, at|
  @component = library.insert(library_part(name), at: at)
end

When("I insert the library part {string} at the plane's origin") do |name|
  @component = library.insert(library_part(name))
end

When("I try to insert the library part {string}") do |name|
  @error = capture_api_error { library.insert(library_part(name)) }
end

Given("the library part {string} stands on the floor plan at {vector}") do |name, at|
  @first = library.insert(library_part(name), at: at)
end

Then("the document should hold a component {string} from the library part {string}") do |name, id|
  expect(instances_of_library.length).to eq(1)
  component = instances_of_library.first
  expect(component.name).to eq(SketchLinux.t(name))
  expect(component.library).to eq(id)
end

Then("the component should stand on the active plane centred at {vector}") do |at|
  bounds = @component.bounds
  expect(bounds["min"][2]).to be_within(TOLERANCE).of(at[2])
  centre = [0, 1].map { |i| (bounds["min"][i] + bounds["max"][i]) / 2 }
  expect(centre).to be_close_to_vector(at.first(2), TOLERANCE)
  expect(@component.translation).to be_close_to_vector(at, TOLERANCE)
end

Then("the component should be selected") do
  expect(doc.selection.items).to eq([SketchLinux::Ref.object(@component.id)])
end

Then("the document should hold {int} instances of one definition from {string}") do |n, id|
  components = instances_of_library
  expect(components.length).to eq(n)
  expect(components.map(&:definition).uniq.length).to eq(1)
  expect(components.map(&:library).uniq).to eq([id])
end

# The first brick's box on the floor plan, turned into the plane's frame (U, W, N), must be the
# new brick's box (a brick is a box, so its bounding box is exact).
Then("the new brick should be the first brick turned into the plane {string}") do |name|
  plane = plane_named(name)
  floor = @first.bounds
  corners = [floor["min"], floor["max"]].then { |lo, hi| [lo[0], hi[0]].product([lo[1], hi[1]], [lo[2], hi[2]]) }
  turned = corners.map do |x, y, z|
    (0..2).map { |i| plane.origin[i] + (plane.u[i] * x) + (plane.w[i] * y) + (plane.normal[i] * z) }
  end
  bounds = @component.bounds
  expect(bounds["min"]).to be_close_to_vector(turned.transpose.map(&:min), TOLERANCE)
  expect(bounds["max"]).to be_close_to_vector(turned.transpose.map(&:max), TOLERANCE)
  expect(@component.definition).to eq(@first.definition)
end

Given("a folder of my own with a part {string}") do |relative|
  @own_folder = Dir.mktmpdir("sketchlinux-library")
  path = File.join(@own_folder, relative)
  FileUtils.mkdir_p(File.dirname(path))
  doc.add_box(size: [30, 20, 40], name: "House")
  doc.save(path)
  SketchLinux.reset!(locale: LOCALE)
  @initial_hash = doc.state_hash
end

Given("a folder of my own with a damaged part {string}") do |relative|
  @own_folder = Dir.mktmpdir("sketchlinux-library")
  File.write(File.join(@own_folder, relative), "not a zip file")
end

When("I add the folder to the library") do
  library.add_folder(@own_folder)
  expect(library.folders).to include(@own_folder)
end

When("I try to add the folder {string} to the library") do |path|
  @error = capture_api_error { library.add_folder(path) }
end

When("I remove the folder from the library") do
  library.remove_folder(@own_folder)
  expect(library.folders).not_to include(@own_folder)
  @found = nil
end

Then("the library should show the part {string} in the category {string}") do |name, category|
  part = library_part(name)
  expect(part.category_label).to eq(SketchLinux.t(category))
  expect(part.bundled?).to be(false)
  expect(part.path).to start_with(@own_folder)
end

Then("the document should hold a component {string} from my folder") do |name|
  component = instances_of_library.first
  expect(component.name).to eq(name)
  expect(component.library).to start_with(@own_folder)
  expect(component.bodies.length).to eq(1)
end

Then("the library should not show the part {string}") do |name|
  expect(library.items.map(&:name)).not_to include(name)
end

Then("the document should be empty") do
  expect(doc.elements).to be_empty
  expect(doc.state_hash).to eq(@initial_hash)
end
