# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
# A backend that pretends a window appeared.
class WindowBackend < VisualBDD_AI::RecordingBackend
  def display = ":42"

  def window_of(pid)
    events << [:window_of, pid]
    "77"
  end

  def place(window)
    events << [:place, window]
    [800, 600]
  end
end

RSpec.describe VisualBDD_AI::Application do
  it "starts any command with its environment, fresh folders and the window's size" do
    backend = WindowBackend.new
    app = described_class.new(command: "true", env: { "APP_MODE" => "demo" }, fresh_dirs: %w[XDG_CONFIG_HOME],
                              backend: backend, startup_wait: 0).start
    expect(backend.events.map(&:first)).to eq(%i[window_of place pause])
    expect(app.screen.size).to eq([800, 600])
    vars = app.variables
    expect(vars).to include("APP_MODE" => "demo", "DISPLAY" => ":42")
    expect(File).to be_directory(vars["XDG_CONFIG_HOME"])
    app.stop
    expect(app.pid).to be_nil
    expect(File).not_to exist(vars["XDG_CONFIG_HOME"])
  end

  it "keeps a configured window size" do
    app = described_class.new(command: ["true"], size: [640, 480], backend: WindowBackend.new, startup_wait: 0)
    expect(app.start.screen.size).to eq([640, 480])
    app.stop
  end
end
