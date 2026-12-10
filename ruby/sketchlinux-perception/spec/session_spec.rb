# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "spec_helper"

# A backend that pretends a window appeared, for testing how the session starts the program.
class WindowBackend < SketchLinux::Perception::RecordingBackend
  def display = ":42"
  def window_of(pid) = (events << [:window_of, pid]) && "77"
  def place(window) = (events << [:place, window]) && [800, 600]
end

RSpec.describe SketchLinux::Perception::Session do
  it "starts the program with fresh preferences and the window's real size" do
    backend = WindowBackend.new
    session = described_class.new(binary: "true", size: [800, 600], env: { "SKETCHLINUX_TAB" => "plane" },
                                  backend: backend, settle: 0)
    session.start
    expect(backend.events.map(&:first)).to eq(%i[window_of place pause])
    expect(session.screen.size).to eq([800, 600])
    vars = session.send(:variables)
    expect(vars).to include("SKETCHLINUX_SIZE" => "800x600", "SKETCHLINUX_NO_WELCOME" => "1",
                            "SKETCHLINUX_TAB" => "plane", "DISPLAY" => ":42")
    session.stop
    expect(session.pid).to be_nil
  end
end
