# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# Accessibility checks on the real window (GTK's test AT context, ROADMAP §5.5).

def open_window(locale: LOCALE, size: [1280, 860], env: {}, args: [], settings: {})
  env = { "SKETCHLINUX_SAMPLE" => "torus" }.merge(env)
  @report = SketchLinux::Testing.a11y_report(locale: locale, size: size, env: env, args: args,
                                             settings: settings)
  expect(@report["at_context"]).to eq("test")
  expect(@report["controls"]).not_to be_empty
end

When("the main window opens in {string} at {int} × {int} px") do |locale, w, h|
  open_window(locale: locale, size: [w, h])
end

When("the main window opens at {int} × {int} px") do |w, h|
  open_window(size: [w, h])
end

When("the main window opens on the {string} tab") do |tab|
  open_window(env: { "SKETCHLINUX_TAB" => tab })
end

When("the main window opens on the {string} tab and the buttons {string} are pressed") do |tab, buttons|
  # `select` presses the chosen tool again, which releases it.
  open_window(env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_TOOL" => buttons.delete(" ") })
end

Then("the chosen tool should be {string}") do |tool|
  expect(@report["tool"]).to eq(tool)
end

When("the main window opens on the {string} tab with the plane {string} and the actions {string}") do |tab, plane, actions|
  open_window(env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_PLANE" => plane,
                     "SKETCHLINUX_ACTION" => actions.split(",").map { "win.#{_1.strip}" }.join(",") })
end

Then("the planes should be {string} with {string} active") do |names, active|
  # A saved plane is named "Plane <number>" in the window's language.
  name = ->(n) { n.sub(/\APlane (\d+)\z/) { "#{SketchLinux.t("Plane")} #{Regexp.last_match(1)}" } }
  expect(@report["planes"]["planes"].map { _1["name"] }).to eq(names.split(", ").map(&name))
  expect(@report["planes"]["active"]).to eq(name.call(active))
end

Then("the section plane {string} should have the vector {string}") do |plane, vector|
  section_name = plane.sub(/\ASection plane/, SketchLinux.t("Section plane"))
  found = @report["planes"]["section_planes"].find { _1["name"] == section_name }
  expect(found).not_to be_nil, "no section plane #{section_name.inspect}"
  expect(found["pov"]).to eq(vector.split(";").map { Float(_1) })
end

When("the main window opens with the action {string}") do |action|
  open_window(env: { "SKETCHLINUX_ACTION" => action })
end

When("the main window opens with the action {string} in {string}") do |action, locale|
  open_window(locale: locale, env: { "SKETCHLINUX_ACTION" => action })
  SketchLinux.reset!(locale: locale)
end

When("the main window opens the reference file {string} in {string}") do |name, locale|
  open_window(locale: locale, env: { "SKETCHLINUX_SAMPLE" => "" },
              args: [File.expand_path("../reference/files/#{name}", __dir__)])
end

When("the main window opens the reference file {string} on the {string} panel with the timeline") do |name, panel|
  open_window(env: { "SKETCHLINUX_SAMPLE" => "", "SKETCHLINUX_PANEL" => panel,
                     "SKETCHLINUX_ACTION" => "win.parametric,win.select-all" },
              args: [File.expand_path("../reference/files/#{name}", __dir__)])
end

Then("the captions of the ribbon buttons should make one line") do
  captions = @report["ribbon_captions"]
  expect(captions.size).to be > 2
  lines = captions.group_by { _1["bottom"].round }
  expect(lines.size).to eq(1), "captions on several lines: " \
                               "#{lines.transform_values { |c| c.map { _1["text"] } }.inspect}"
end

Then("the ribbon button {string} should stand right after {string}") do |button, before|
  texts = @report["ribbon_captions"].map { _1["text"] }
  at = texts.index(SketchLinux.t(before))
  expect(at).not_to be_nil, "no caption #{before.inspect} in #{texts.inspect}"
  expect(texts[at + 1]).to eq(SketchLinux.t(button))
end

Then("the timeline should show the newest feature first") do
  pattern = /\A#{Regexp.escape(SketchLinux.t("Feature"))} (\d+):/
  numbers = @report["controls"].filter_map { _1["tooltip"].to_s[pattern, 1]&.to_i }
  expect(numbers.size).to be > 1
  expect(numbers).to eq(numbers.sort.reverse)
end

When("the main window opens without a document") do
  open_window(locale: "en", env: { "SKETCHLINUX_SAMPLE" => "" })
end

def describe_control(c) = "#{c["type"]} #{c["text"].inspect} (tooltip #{c["tooltip"].inspect})"

Then("every control should have an accessible name") do
  unnamed = @report["controls"].select { %w[none placeholder].include?(_1["name_source"]) }
  expect(unnamed).to be_empty, "controls without a name: #{unnamed.map { describe_control(_1) }.join("; ")}"
end

Then("every control should be reachable with the keyboard") do
  unreachable = @report["controls"].reject { _1["keyboard"] }
  expect(unreachable).to be_empty, "not reachable with Tab: #{unreachable.map { describe_control(_1) }.join("; ")}"
end

Then("every ribbon button should have a tooltip") do
  buttons = @report["controls"].select { _1["role"] == "Button" && _1["text"] != "" && _1["type"] == "GtkButton" }
  without = buttons.select { _1["tooltip"].to_s.strip == "" }
  # The stack switcher's tabs name themselves; every other text button explains itself.
  expect(without).to be_empty, "buttons without a tooltip: #{without.map { describe_control(_1) }.join("; ")}"
end

Then("there should be controls named {string}, {string} and {string}") do |*names|
  texts = @report["controls"].map { _1["text"] }
  names.each { |n| expect(texts).to include(a_string_including(SketchLinux.t(n))) }
end

Then("there should be controls labelled {string} and {string}") do |*names|
  labels = @report["controls"].map { _1["label"] }
  names.each do |n|
    expect(labels).to include(SketchLinux.t(n)), "no control labelled #{n.inspect} among #{labels.compact.inspect}"
  end
end

Then("there should be controls labelled {string}, {string} and {string}") do |*names|
  labels = @report["controls"].map { _1["label"] }
  names.each do |n|
    expect(labels).to include(SketchLinux.t(n)), "no control labelled #{n.inspect} among #{labels.compact.inspect}"
  end
end

Then("the window title should name the document {string}") do |name|
  expect(@report["document"]).to eq(name)
end

Then("there should be a control named {string}") do |name|
  texts = @report["controls"].map { _1["text"] }
  expect(texts).to include(a_string_including(name)), "no control named #{name.inspect} among #{texts.inspect}"
end

When("the main window opens on the {string} tab in {string}") do |tab, locale|
  open_window(locale: locale, env: { "SKETCHLINUX_TAB" => tab })
  # Translate the expected names into the window's language.
  SketchLinux.reset!(locale: locale)
end

Then("the 3D view should describe the plane gizmo and its keyboard keys") do
  t = ->(id) { SketchLinux.t(id) }
  description = @report["view_description"]
  gizmo_keys = "Plane gizmo: Shift+arrows move the origin along U and W, Shift+Page Up and Page Down along the normal"
  expect(description).to include(t.call(gizmo_keys))
  ["Move origin along U", "Move origin along W", "Tilt about U", "Tilt about W",
   "Turn about the normal"].each do |id|
    expect(description).to include(t.call(id))
  end
end

When("the main window opens on the {string} tab in {string} with the section mode {string}") do |tab, locale, mode|
  open_window(locale: locale, env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_SAMPLE" => "cylinder",
                                     "SKETCHLINUX_SECTION_MODE" => mode })
  SketchLinux.reset!(locale: locale)
end

Then("the 3D view should announce the section mode {string} and the slab keys") do |mode|
  t = ->(id) { SketchLinux.t(id) }
  description = @report["view_description"]
  expect(description).to include("#{t.call("Section view")}: #{t.call(mode)}")
  expect(description).to include(t.call("[ and ] step the slab through the model, Ctrl+wheel changes its depth"))
  expect(description).to include(t.call("slab centred on the plane"))
  gizmo_keys = "Slab gizmo: Shift+arrows move the plane and its slab along U and W, " \
               "Shift+Page Up and Page Down by the slab's depth"
  expect(description).to include(t.call(gizmo_keys))
end

Then("the 3D view should announce the section mode {string} with the slab isolated") do |mode|
  t = ->(id) { SketchLinux.t(id) }
  description = @report["view_description"]
  expect(description).to start_with("#{t.call("Section view")}: #{t.call(mode)} — ")
  expect(description).to include(", #{t.call("isolated")}.")
end

Then("there should be controls labelled {string}, {string}, {string} and {string}") do |*names|
  labels = @report["controls"].map { _1["label"] }
  names.each do |n|
    expect(labels).to include(SketchLinux.t(n)), "no control labelled #{n.inspect} among #{labels.compact.inspect}"
  end
end

Then("there should be controls named {string}") do |name|
  texts = @report["controls"].map { _1["text"] }
  expect(texts).to include(a_string_including(SketchLinux.t(name)))
end

Then("the ribbon tabs should be a menu naming the {string} tab") do |tab|
  menu = @report["controls"].find { _1["tooltip"] == SketchLinux.t("Choose a ribbon tab") }
  expect(menu).not_to be_nil, "no menu of ribbon tabs"
  expect(menu["type"]).to eq("GtkMenuButton")
  expect(menu["text"]).to start_with(SketchLinux.t("_#{tab}").delete("_"))
  # The tabs side by side are hidden; only the menu offers them.
  expect(@report["controls"].map { _1["type"] }).not_to include("GtkStackSwitcher")
end

Then("the ribbon should offer the arrow {string} but not {string}") do |shown, hidden|
  tips = @report["controls"].map { _1["tooltip"].to_s }
  expect(tips).to include(a_string_starting_with(SketchLinux.t(shown)))
  expect(tips).not_to include(a_string_starting_with(SketchLinux.t(hidden)))
end

Then("the tool frame should have position fields for X, Y and Z") do
  labels = @report["controls"].map { _1["label"] }
  %w[X Y Z].each do |axis|
    label = "#{SketchLinux.t("Tool frame position")} #{axis}"
    expect(labels).to include(label), "no control labelled #{label.inspect}"
  end
end

# A description such as "Frame: Active plane (0 mm; …)" is compared after translating the words
# before the parenthesis (the message ids) and the decimal marks of the window's language.
Then("the tool frame source should be described as {string}") do |text|
  control = @report["controls"].find { _1["label"] == SketchLinux.t("Tool frame source") }
  expect(control).not_to be_nil
  head, numbers = text.split(" (", 2)
  words = head.split(": ").map { SketchLinux.t(_1) }.join(": ")
  expect(control["description"]).to eq("#{words} (#{numbers}")
end

When("the main window opens the {string} sample in {string} with the object {int} open") do |sample, locale, id|
  open_window(locale: locale, env: { "SKETCHLINUX_SAMPLE" => sample, "SKETCHLINUX_OPEN" => id.to_s })
  SketchLinux.reset!(locale: locale)
end

Then("the 3D view should announce that {string} is open and how to close it") do |crumbs|
  t = ->(id) { SketchLinux.t(id) }
  description = @report["view_description"]
  expect(description).to include("#{t.call("Editing")}: #{crumbs}")
  expect(description).to include(t.call("Everything else is dimmed and cannot be picked; Esc closes it"))
end

When("the main window opens the {string} sample in {string} with the object {int} selected") do |sample, locale, id|
  open_window(locale: locale, env: { "SKETCHLINUX_SAMPLE" => sample, "SKETCHLINUX_SELECT" => id.to_s })
  SketchLinux.reset!(locale: locale)
end

# The plane's origin fields are lengths in the document's unit (ROADMAP §3.1).
When("the main window opens on the {string} tab in {string} with the plane {string}") do |tab, locale, plane|
  open_window(locale: locale, env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_PLANE" => plane })
  SketchLinux.reset!(locale: locale)
end

When("the main window opens on the {string} tab after {string} was chosen as the unit") do |tab, unit|
  open_window(env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_SAMPLE" => "" }, settings: { "unit" => unit })
end

Then("the position fields of the plane should show {string}, {string} and {string}") do |*texts|
  fields = %w[X Y Z].map do |axis|
    label = "#{SketchLinux.t("Position")} #{axis}"
    control = @report["controls"].find { _1["label"] == label }
    expect(control).not_to be_nil, "no control labelled #{label.inspect}"
    control["value"]
  end
  expect(fields).to eq(texts)
end

Then("the units should be {string}") do |symbol|
  control = @report["controls"].find { _1["label"] == SketchLinux.t("Units") }
  expect(control).not_to be_nil
  expect(control["value"]).to start_with("#{symbol} ")
end

Then("the window should list section planes from {string} on") do |first|
  names = @report["planes"]["section_planes"].map { _1["name"] }
  expect(names.size).to be > 1
  expect(names.first).to eq(first.sub(/\ASection plane/, SketchLinux.t("Section plane")))
end

Then("the tool frame should have no angle fields") do
  prefix = SketchLinux.t("Tool frame angle")
  expect(@report["controls"].map { _1["label"].to_s }).not_to include(a_string_starting_with(prefix))
end

Then("there should be no control labelled {string}") do |name|
  labels = @report["controls"].map { _1["label"] }
  expect(labels).not_to include(SketchLinux.t(name))
end

Then("there should be no control named {string}") do |name|
  texts = @report["controls"].map { _1["text"] }
  expect(texts).not_to include(SketchLinux.t(name))
end

When("the main window opens on the {string} tab in {string} with the plane {string} after {string} was chosen as the angle unit") do |tab, locale, plane, unit|
  open_window(locale: locale, env: { "SKETCHLINUX_TAB" => tab, "SKETCHLINUX_PLANE" => plane },
              settings: { "angle-unit" => unit })
  SketchLinux.reset!(locale: locale)
end

Then("the plane should have no angle fields") do
  # The only fields for X, Y and Z are the three position fields.
  axes = @report["controls"].map { _1["label"].to_s }.grep(/ [XYZ]\z/)
  expect(axes).to match_array(%w[X Y Z].map { "#{SketchLinux.t("Position")} #{_1}" })
end

Then("the angle unit should be {string}") do |symbol|
  controls = @report["controls"].select { _1["label"] == SketchLinux.t("Angle unit") }
  expect(controls).not_to be_empty
  controls.each { expect(_1["value"]).to start_with("#{symbol} ") }
end

Then("every toggle in the report should say whether it is on") do
  toggles = @report["controls"].select { |c| c["type"].match?(/ToggleButton|CheckButton|Switch/) }
  expect(toggles).not_to be_empty
  states = toggles.map { |c| c["active"] }
  expect(states).to all(be(true).or(be(false))), toggles.map { |c| describe_control(c) }.join("\n")
  others = @report["controls"] - toggles
  expect(others.map { |c| c["active"] }).to all(be_nil)
end

Then("every control of the ribbon should have its place inside the window") do
  # The visual tests point at controls by these places (visual/targets.yml).
  ribbon = @report["controls"].select { |c| c["bounds"] && c["bounds"][1].between?(90, 140) }
  expect(ribbon.size).to be >= 5
  ribbon.each do |c|
    x, y, w, h = c["bounds"]
    expect([x, y, w, h]).to all(be >= 0), describe_control(c)
    expect(x + w).to be <= 1280
    expect(y + h).to be <= 860
    expect(w * h).to be > 0
  end
end

Then("the texts of the report should include {string} and {string}") do |*texts|
  expect(@report["texts"]).to include(*texts), @report["texts"].join(" | ")
end

# The visual tests ask a running window for its report after every operation
# (SKETCHLINUX_A11Y_WATCH): the window deletes FILE.request and writes FILE.
def watch_window(env)
  @watch_dir = Dir.mktmpdir("sketchlinux-watch")
  @watch = File.join(@watch_dir, "report.json")
  vars = { "GTK_A11Y" => "test", "SKETCHLINUX_A11Y_WATCH" => @watch, "SKETCHLINUX_NO_WELCOME" => "1",
           "SKETCHLINUX_SIZE" => "1280x860", "SKETCHLINUX_SAMPLE" => "torus",
           "GSK_RENDERER" => "cairo", "XDG_CONFIG_HOME" => @watch_dir, "XDG_STATE_HOME" => @watch_dir,
           "XDG_DATA_HOME" => @watch_dir }.merge(env)
  command = [*SKETCHLINUX_BIN.split, "--locale=en"]
  command = ["xvfb-run", "-a", *command] unless ENV["DISPLAY"] || ENV["WAYLAND_DISPLAY"]
  @watch_pid = Process.spawn(vars, *command, out: File::NULL, err: File::NULL, pgroup: true)
end

def ask_for_report
  FileUtils.rm_f(@watch)
  FileUtils.touch("#{@watch}.request")
  deadline = Time.now + 30
  sleep 0.1 until File.exist?(@watch) || Time.now > deadline
  raise "the window wrote no report within 30 s" unless File.exist?(@watch)

  expect(File).not_to exist("#{@watch}.request")
  JSON.parse(File.read(@watch))
end

When("the main window runs on the {string} tab and writes the report on request") do |tab|
  watch_window("SKETCHLINUX_TAB" => tab)
end

# The inspector fills its rows once the window is up, so these checks ask a running window.
When("the main window shows the {string} sample and is asked for its report") do |sample|
  watch_window("SKETCHLINUX_SAMPLE" => sample)
  @report = ask_for_report
end

When("the report is asked for twice") do
  @answers = Array.new(2) { ask_for_report }
end

Then("each answer should be a complete report of the window") do
  @answers.each do |report|
    expect(report["at_context"]).to eq("test")
    expect(report["controls"]).not_to be_empty
    expect(report["texts"]).to include("Position")
  end
end

After do
  next unless @watch_pid

  Process.kill("TERM", -@watch_pid)
  Process.wait(@watch_pid)
  FileUtils.rm_rf(@watch_dir)
rescue Errno::ESRCH, Errno::ECHILD
  FileUtils.rm_rf(@watch_dir)
end
