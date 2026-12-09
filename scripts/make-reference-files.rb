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
  end,
  # Format 3 with a section plane on a 45° vector, added in the timeline with a 50 mm section
  # (a version 3 build wrote it; version 4 gives it the angles of its vector and that depth).
  "v3-cut.skl" => lambda do |doc|
    doc.add_box(size: [600, 400, 300], name: "Crate")
    doc.view.section_mode = "cut"
    doc.view.slab.depth = 50
    doc.add_section_plane(name: "Lid cut", origin: [0, 0, 250], pov: [0, 100, 0])
  end,
  # Format 4 records with each section plane its plane's angles and size and the depth: a
  # series of five vertical cuts 100 mm apart through a crate, on a plane 800 × 500 mm.
  "v4-slices.skl" => lambda do |doc|
    doc.add_box(size: [600, 400, 300], name: "Crate")
    plane = doc.active_plane
    plane.origin = [300, 200, 150]
    plane.angles = [90, 0, 0]
    plane.size = [800, 500]
    doc.view.slab.depth = 100
    doc.slice_into_section_planes(name: "Slice")
  end,
  # Format 5 lets a transform cut the section slab out first: the middle 100 mm of a column,
  # moved 500 mm along X in the section scope, leaving the column's foot and head in place.
  "v5-lift.skl" => lambda do |doc|
    column = doc.add_box(size: [200, 200, 1000], name: "Column")
    doc.active_plane.origin = [0, 0, 500]
    doc.view.slab.depth = 100
    doc.selection.scope = "in_section"
    doc.view.select([column.ref])
    doc.transform.move(by: [500, 0, 0])
  end,
  # Format 5 also stores Cut out: the middle 100 mm of a column taken out as a child body, the
  # column becoming a group of its rest and the slice; and the band of one side face of a
  # second column cut out open.
  "v5-cut-out.skl" => lambda do |doc|
    column = doc.add_box(size: [200, 200, 1000], name: "Column")
    side = doc.add_box(min: [500, 0, 0], size: [200, 200, 1000], name: "Wall")
    doc.active_plane.origin = [0, 0, 500]
    doc.view.slab.depth = 100
    doc.selection.scope = "in_section"
    doc.view.select([column.ref])
    doc.transform.cut_out
    mesh = side.mesh
    x = mesh["vertices"].to_h { [_1["id"], _1["position"][0]] }
    face = mesh["faces"].find { |f| f["vertices"].all? { (x[_1] - 500).abs < 1e-9 } }
    doc.view.select([SketchLinux::Ref.face(side.id, face["id"])])
    doc.transform.cut_out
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
