# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Settings of the SketchLinux visual suite for VisualBDD_AI (wiki: Visual tests). Loaded by
# visual/features/support/env.rb and by the `visualbdd_ai` command (--config visual/visualbdd_ai.rb).
require "fileutils"
require "json"
require "visualbdd_ai"

module SketchLinuxVisual
  ROOT = File.expand_path("..", __dir__)
  # The id of the object of every sample (sketch_doc::samples::BODY).
  SAMPLE_BODY = 101
  START = Regexp.new('\ASketchLinux shows the sample "([^"]*)" on the "([^"]*)" tab(, selected)?' \
                     '(?:, in "([^"]*)")?(?:, with the section mode "([^"]*)")?\z')

  module_function

  # The window as text, from the accessibility report the window writes on request
  # (SKETCHLINUX_A11Y_WATCH): the title, the 3D view's description, the active plane, every
  # control with its value and state, and every text the window shows.
  def text_snapshot(app, timeout: 10)
    report = File.join(app.home, "a11y.json")
    FileUtils.rm_f(report)
    FileUtils.touch("#{report}.request")
    deadline = Time.now + timeout
    sleep(0.1) until File.exist?(report) || Time.now > deadline
    raise VisualBDD_AI::Error, "the window wrote no accessibility report" unless File.exist?(report)

    format(JSON.parse(File.read(report, encoding: "UTF-8")))
  end

  def format(report)
    planes = report.fetch("planes", {})
    active = planes.fetch("planes", []).find { |p| p["name"] == planes["active"] }
    lines = ["Window: #{report["title"]} — #{report["document"]}", "View: #{report["view_description"]}"]
    if active
      lines << "Active plane: #{active["name"]}, origin #{active["origin"].join("; ")}, " \
               "angles #{active["angles"].join("; ")}"
    end
    lines << "Modify tool: #{report["tool"]}" << "Controls:"
    lines.concat(report.fetch("controls", []).map { |c| "  #{control(c)}" })
    lines << "Texts:"
    # The renderer's frame time changes all the time; it is not part of what the window shows.
    texts = report.fetch("texts", []).reject { |t| t.start_with?("Renderer:") }
    lines.concat(texts.map { |t| "  #{t.gsub(/\s+/, " ")}" })
    lines.join("\n")
  end

  def control(entry)
    name = [entry["label"], entry["text"], entry["tooltip"]].find { |t| t && !t.strip.empty? }
    line = "#{entry["role"]} #{name.to_s.strip.inspect}"
    line += " = #{entry["value"].inspect}" if entry["value"]
    line += entry["active"] ? " [on]" : " [off]" unless entry["active"].nil?
    line
  end
end

VisualBDD_AI.configure do |c|
  root = SketchLinuxVisual::ROOT
  locale = ENV.fetch("SKETCHLINUX_LOCALE", "en")
  c.command = [ENV.fetch("SKETCHLINUX_BIN", File.join(root, "target/debug/sketchlinux")), "--locale=#{locale}"]
  c.size = [1440, 860]
  c.env = {
    "SKETCHLINUX_SIZE" => "1440x860", "SKETCHLINUX_NO_WELCOME" => "1", "SKETCHLINUX_NO_RECOVERY" => "1",
    "SKETCHLINUX_LOCALE" => locale, "LANGUAGE" => locale,
    # The text snapshots: the window writes its accessibility report when asked.
    "SKETCHLINUX_A11Y_WATCH" => "{home}/a11y.json", "GTK_A11Y" => "test",
    "VK_ICD_FILENAMES" => ENV.fetch("VK_ICD_FILENAMES") { Dir["/usr/share/vulkan/icd.d/lvp_icd*.json"].first }
  }.compact
  c.fresh_dirs = %w[XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME]
  c.startup_wait = 4.0
  c.targets = File.join(root, "visual/targets.yml")
  c.behaviours = File.join(root, "visual/preferred-behaviours.md")
  c.output = File.join(root, "artifacts/visual")
  c.text_probe = ->(app) { SketchLinuxVisual.text_snapshot(app) }
  # The start-up state, e.g. `SketchLinux shows the sample "box" on the "modify" tab`, with
  # optional parts in this order: `, selected`, `, in "cm"`, `, with the section mode "Cut"`.
  # Every part is an environment variable of the program (docs/building.md).
  c.start_step(SketchLinuxVisual::START) do |sample, tab, selected, unit, mode|
    { "SKETCHLINUX_SAMPLE" => sample, "SKETCHLINUX_TAB" => tab,
      "SKETCHLINUX_SELECT" => selected && SketchLinuxVisual::SAMPLE_BODY.to_s,
      "SKETCHLINUX_UNIT" => unit, "SKETCHLINUX_SECTION_MODE" => mode }.compact
  end
end
