# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "chunky_png"
require "fileutils"
require "tmpdir"

REFERENCE_DIR = File.expand_path("../reference", __dir__)

# Mean absolute difference per channel (0–255) between two PNG files of the same size.
def image_difference(actual_path, reference_path)
  a = ChunkyPNG::Image.from_file(actual_path)
  b = ChunkyPNG::Image.from_file(reference_path)
  return Float::INFINITY unless a.width == b.width && a.height == b.height

  total = 0
  a.pixels.zip(b.pixels).each do |p, q|
    %i[r g b].each { |c| total += (ChunkyPNG::Color.send(c, p) - ChunkyPNG::Color.send(c, q)).abs }
  end
  total.to_f / (a.width * a.height * 3)
end

# Renders the current view and compares it with a reference image (lavapipe in CI).
# Set SKETCHLINUX_UPDATE_REFERENCES=1 to (re)create references deliberately.
def expect_matches_reference(name)
  actual = File.join(Dir.tmpdir, "sketchlinux-#{name}")
  doc.view.screenshot(actual, width: 640, height: 400)
  reference = File.join(REFERENCE_DIR, name)
  if ENV["SKETCHLINUX_UPDATE_REFERENCES"] == "1"
    FileUtils.cp(actual, reference)
    log("reference updated: #{reference}")
  end
  expect(File).to exist(reference), "missing reference #{reference}"
  diff = image_difference(actual, reference)
  FileUtils.mkdir_p("artifacts") && FileUtils.cp(actual, "artifacts/#{name}") if diff > 2.0
  expect(diff).to be <= 2.0
end
