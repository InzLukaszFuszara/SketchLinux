# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The .skl format (docs/file-format.md).
require "tmpdir"

REFERENCE_FILES = File.expand_path("../reference/files", __dir__)

Then("the document title should be {string} with no unsaved changes") do |title|
  expect(doc.title).to eq(title)
  expect(doc).not_to be_dirty
end

Then("the document should be untitled with no unsaved changes") do
  expect(doc.title).to eq(SketchLinux.t("Untitled"))
  expect(doc).not_to be_dirty
end

When("I add a box of {int} mm") do |mm|
  doc.add_box(size: [mm, mm, mm])
end

Then("the document should have unsaved changes") do
  expect(doc).to be_dirty
end

When("I open the reference file {string}") do |name|
  @error = capture_api_error { SketchLinux.open(File.join(REFERENCE_FILES, name)) }
end

Then("the document should hold a component {string} with {int} instances") do |name, n|
  instances = doc.elements.select { |e| e.kind == "instance" }
  expect(instances.length).to eq(n)
  expect(instances.map { |i| i.data["definition_name"] }.uniq).to eq([name])
  expect(instances.first.instances).to match_array(instances)
end

When("I migrate the reference file {string} to a new file") do |name|
  @hash_before = doc.state_hash
  @migrated = File.join(Dir.mktmpdir("sketchlinux-migrate"), name)
  @migration = SketchLinux.migrate(File.join(REFERENCE_FILES, name), @migrated)
end

Then("the migrated file should be at the current format version") do
  expect(@migration["from"]).to be <= @migration["to"]
  expect(SketchLinux.version["protocol"]).to eq(2)
end

Then("the migrated file should open with the same state hash") do
  SketchLinux.open(@migrated)
  expect(doc.state_hash).to eq(@hash_before)
end

Then("the migrated file should be at format version {int}") do |version|
  expect(@migration["to"]).to eq(version)
end
