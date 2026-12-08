# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe "Editing groups and components in place" do
  let(:table) { { "id" => 300, "name" => "Table", "kind" => "group", "open" => true } }
  let(:leg) { { "id" => 202, "name" => "Leg", "kind" => "instance", "open" => true } }
  let(:path) { { "path" => [table, leg], "names" => %w[Table Leg], "breadcrumbs" => "Table › Leg", "open" => true } }
  let(:client) do
    FakeClient.new(
      "editing.open" => ->(_) { path },
      "editing.get" => path,
      "editing.close" => ->(params) { path.merge("closed" => params[:all] ? 300 : 202) },
      "document.find" => ->(params) { [table, leg].find { _1["id"] == params[:id] } }
    )
  end
  let(:document) { SketchLinux::Document.new(client) }

  it "opens an element and returns it" do
    instance = SketchLinux::Component.new(client, 202)
    expect(instance.open).to be(instance)
    expect(client.calls.first).to eq(["editing.open", { id: 202 }])
    expect(instance).to be_open
  end

  it "reads the path as elements, outermost first, and the breadcrumbs" do
    expect(document.editing.map(&:id)).to eq([300, 202])
    expect(document.editing.map(&:class)).to eq([SketchLinux::Element, SketchLinux::Component])
    expect(document.breadcrumbs).to eq("Table › Leg")
  end

  it "closes one level or everything and returns what was closed" do
    expect(document.close_editing.id).to eq(202)
    expect(document.close_editing(all: true).id).to eq(300)
    expect(client.calls.select { _1.first == "editing.close" }.map(&:last)).to eq([{ all: false }, { all: true }])
  end

  it "returns nil when nothing was open" do
    nothing = FakeClient.new("editing.close" => { "path" => [], "closed" => nil })
    expect(SketchLinux::Document.new(nothing).close_editing).to be_nil
  end
end
