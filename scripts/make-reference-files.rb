# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Writes the `.skl` reference files of features/reference/files/ with the program built from
# this checkout. Run once per new format version; files that exist are never rewritten (a
# reference file of an older version must stay exactly as that version wrote it):
#   cargo build -p sketch-app && ruby -Iruby/sketchlinux/lib scripts/make-reference-files.rb
require "sketchlinux"

out = File.expand_path("../features/reference/files", __dir__)
SketchLinux.connect(command: [File.expand_path("../target/debug/sketchlinux", __dir__)])
version = SketchLinux.version["version"]

REFERENCE_FILES = {
  # Format 0: a table, four instances of one leg component and a top, tagged, with a live set.
  "v0-table.skl" => lambda do |doc|
    leg = doc.add_box(size: [4, 4, 40], name: "Leg")
    first = doc.make_component([leg], name: "Leg")
    [[60, 0, 0], [0, 40, 0], [60, 40, 0]].each { |t| first.place(translation: t) }
    top = doc.add_box(min: [-5, -5, 40], size: [74, 54, 4], name: "Top")
    tag = doc.create_tag("Furniture")
    top.tags = [tag]
    doc.create_selection_set("Upward faces", query: "face.normal.z > 0.9")
    doc.units = "cm"
  end,
  # Format 1 adds the scale of 100 %: a document default of 1 m and a roof plane of 2 m.
  "v1-roof.skl" => lambda do |doc|
    doc.units = "cm"
    doc.pov_scale = "1 m"
    doc.add_box(size: [4000, 3000, 2500], name: "House")
    roof = doc.planes.add(name: "Roof", pov: SketchLinux::Pov.new(0, 0, 100, scale: 2000), origin: [0, 0, 3000])
    roof.activate
  end,
  # Format 2 turns planes by angles about the world axes: a wall 1 m up, stood up about X and
  # turned 30° about Z (a turn a percent-offset vector cannot hold).
  "v2-wall.skl" => lambda do |doc|
    doc.add_box(size: [2000, 2000, 2000], name: "Block")
    wall = doc.planes.add(name: "Wall", origin: [0, 0, 1000], angles: [90, 0, 30])
    wall.activate
  end,
  # Format 3 gives planes a size: a panel plane 0.5 m up, 1.2 m wide and 0.8 m high.
  "v3-panel.skl" => lambda do |doc|
    doc.add_box(size: [2000, 2000, 1000], name: "Cabinet")
    panel = doc.planes.add(name: "Panel", origin: [0, 0, 500])
    panel.activate
    panel.size = [1200, 800]
  end
}.freeze

REFERENCE_FILES.each do |name, build|
  path = File.join(out, name)
  next puts("#{name} exists, kept") if File.exist?(path)

  SketchLinux.reset!
  doc = SketchLinux.active_document
  build.call(doc)
  doc.save(path)
  puts "#{name} written by SketchLinux #{version}"
end
SketchLinux.disconnect
