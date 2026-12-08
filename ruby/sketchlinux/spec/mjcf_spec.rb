# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe "Physics tags for MuJoCo (MJCF)" do
  let(:stored) { { "mass" => 2.0, "friction" => [1.0, 0.005, 0.0001] } }
  let(:client) do
    FakeClient.new(
      "mjcf.get" => ->(_) { stored },
      "mjcf.set" => ->(params) { params[:tags] || {} },
      "mjcf.model" => { "gravity" => [0, 0, -9.81], "timestep" => 0.002, "meshdir" => "meshes" },
      "mjcf.set_model" => ->(params) { params[:model] },
      "mjcf.export" => ->(params) { { "path" => params[:path], "meshes" => [], "xml" => "<mujoco/>" } }
    )
  end
  let(:element) { SketchLinux::Element.new(client, 101) }
  let(:document) { SketchLinux::Document.new(client) }

  it "reads and replaces an object's tags" do
    expect(element.mjcf).to eq(stored)
    element.mjcf = { density: 2700 }
    expect(client.calls.last).to eq(["mjcf.set", { id: 101, tags: { density: 2700 } }])
  end

  it "removes the tags with nil or an empty Hash" do
    element.mjcf = nil
    element.mjcf = {}
    expect(client.calls.map(&:last)).to eq([{ id: 101, tags: nil }, { id: 101, tags: nil }])
  end

  it "changes some tags, keeps the others and drops those set to nil" do
    tags = element.update_mjcf(mass: nil, density: 1000, condim: 4)
    expect(tags).to eq("friction" => [1.0, 0.005, 0.0001], "density" => 1000, "condim" => 4)
  end

  it "reads and sets the model settings" do
    expect(document.mjcf_model["timestep"]).to eq(0.002)
    document.mjcf_model = { timestep: 0.001 }
    expect(client.calls.last).to eq(["mjcf.set_model", { model: { timestep: 0.001 } }])
  end

  it "exports to an absolute path" do
    out = document.export_mjcf("robot.xml")
    expect(out["path"]).to eq(File.expand_path("robot.xml"))
    expect(out["xml"]).to eq("<mujoco/>")
  end
end
