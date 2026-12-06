# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Writes the `.skl` reference files of features/reference/files/ with the program built from
# this checkout. Run once per new format version (the files of older versions never change):
#   cargo build -p sketch-app && ruby -Iruby/sketchlinux/lib scripts/make-reference-files.rb
require "sketchlinux"

out = File.expand_path("../features/reference/files", __dir__)
SketchLinux.connect(command: [File.expand_path("../target/debug/sketchlinux", __dir__)])
SketchLinux.reset!
doc = SketchLinux.active_document
version = SketchLinux.version["version"]

# A table: four instances of one leg component and a top, tagged, with a live set.
leg = doc.add_box(size: [4, 4, 40], name: "Leg")
first = doc.make_component([leg], name: "Leg")
[[60, 0, 0], [0, 40, 0], [60, 40, 0]].each { |t| first.place(translation: t) }
top = doc.add_box(min: [-5, -5, 40], size: [74, 54, 4], name: "Top")
tag = doc.create_tag("Furniture")
top.tags = [tag]
doc.create_selection_set("Upward faces", query: "face.normal.z > 0.9")
doc.units = "cm"
doc.save(File.join(out, "v0-table.skl"))
puts "v0-table.skl written by SketchLinux #{version}"
SketchLinux.disconnect
