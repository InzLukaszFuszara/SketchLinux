# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Autosave and crash recovery (ROADMAP §5.2): a second program with its own state directory.
require "tmpdir"

Given("a second SketchLinux that autosaves after every edit") do
  @state_dir = Dir.mktmpdir("sketchlinux-state")
  command = ENV.fetch("SKETCHLINUX_BIN", File.expand_path("../../target/debug/sketchlinux", __dir__)).split
  # `flatpak run` sets the app's own XDG_STATE_HOME inside the sandbox, after any --env, so the
  # program is started through `env` there: `--command=env <app> XDG_STATE_HOME=… sketchlinux`.
  if command.first == "flatpak" && (i = command.index { _1.start_with?("--command=") })
    program = command[i].delete_prefix("--command=")
    command[i] = "--command=env"
    command += ["XDG_STATE_HOME=#{@state_dir}", program]
  end
  @second = SketchLinux::Client.new(
    command, env: { "XDG_STATE_HOME" => @state_dir, "SKETCHLINUX_AUTOSAVE_EDITS" => "1" }
  )
  @second_doc = SketchLinux::Document.new(@second)
end

After do
  @second&.close
rescue StandardError
  nil
end

Given("in it a box is added and moved by {int} mm along X") do |mm|
  box = @second_doc.add_box(size: [10, 10, 10])
  box.move([mm, 0, 0])
  @second_hash = @second_doc.state_hash
end

When("that SketchLinux is killed") do
  Process.kill("KILL", @second.pid)
  @second.close
  @second = nil
end

Then("its autosave should be listed") do
  @autosaves = SketchLinux.autosaves(state_dir: @state_dir)
  expect(@autosaves.length).to eq(1)
end

Then("recovering it should give the same state hash with unsaved changes") do
  recovered = SketchLinux.recover(@autosaves.first["path"])
  expect(recovered.state_hash).to eq(@second_hash)
  expect(recovered).to be_dirty
  expect(SketchLinux.autosaves(state_dir: @state_dir)).to be_empty
end

When("it saves the document") do
  @second_doc.save(File.join(@state_dir, "saved.skl"))
end

Then("it should leave no autosave behind") do
  expect(SketchLinux.autosaves(state_dir: @state_dir)).to be_empty
end
