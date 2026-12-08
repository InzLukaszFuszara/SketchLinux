# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
require "spec_helper"

RSpec.describe SketchLinux::Library do
  let(:chair) do
    { "id" => "furniture/chair", "name" => "Chair", "label" => "Krzesło", "category" => "furniture",
      "category_label" => "Meble", "source" => "bundled", "path" => nil }
  end
  let(:own) do
    { "id" => "/parts/garden/bird_house.skl", "name" => "Bird house", "label" => "Bird house",
      "category" => "garden", "category_label" => "Ogród i przyroda", "source" => "file",
      "path" => "/parts/garden/bird_house.skl" }
  end
  let(:categories) { [{ "key" => "furniture", "label" => "Meble" }, { "key" => "garden", "label" => "Ogród" }] }
  let(:client) do
    FakeClient.new(
      "library.list" => ->(_) { { "items" => [chair, own], "categories" => categories } },
      "library.folders" => [{ "path" => "/parts", "exists" => true }],
      "library.add_folder" => [],
      "library.remove_folder" => [],
      "library.insert" => { "id" => 205, "definition" => 204 }
    )
  end
  let(:library) { described_class.new(client) }

  it "reads parts as LibraryItem values" do
    items = library.items
    expect(items.map(&:id)).to eq(["furniture/chair", "/parts/garden/bird_house.skl"])
    expect(items.first).to have_attributes(name: "Chair", label: "Krzesło", category_label: "Meble")
    expect(items.map(&:bundled?)).to eq([true, false])
    expect(items.last.path).to eq("/parts/garden/bird_house.skl")
    expect(client.calls).to eq([["library.list", { query: "" }]])
  end

  it "passes the query and the category, and leaves out a missing category" do
    library.search(query: "krze", category: "furniture")
    library.items(query: "bird")
    expect(client.calls).to eq([["library.list", { query: "krze", category: "furniture" }],
                                ["library.list", { query: "bird" }]])
  end

  it "is enumerable and finds a part by id, English name or translated name" do
    expect(library.size).to eq(2)
    expect(library.map(&:name)).to eq(["Chair", "Bird house"])
    expect(library["furniture/chair"]).to eq(library["Chair"])
    expect(library["Krzesło"].id).to eq("furniture/chair")
    expect(library["Unicorn"]).to be_nil
  end

  it "maps category keys to their labels" do
    expect(library.categories).to eq("furniture" => "Meble", "garden" => "Ogród")
  end

  it "lists, adds and removes folders by path" do
    expect(library.folders).to eq(["/parts"])
    expect(library.add_folder(Pathname("/more"))).to be(library)
    expect(library.remove_folder("/more")).to be(library)
    expect(client.calls.drop(1)).to eq([["library.add_folder", { path: "/more" }],
                                        ["library.remove_folder", { path: "/more" }]])
  end

  it "inserts an item, an id or a path and returns the component" do
    component = library.insert(library.items.first, at: [100, 50, 0], name: "Seat")
    expect(component).to be_a(SketchLinux::Component)
    expect(component.id).to eq(205)
    library.insert("kitchen/mug")
    library.insert(Pathname("/parts/x.skl"), at: "0; 0; 10 cm")
    inserts = client.calls.filter_map { |m, params| params if m == "library.insert" }
    expect(inserts).to eq([{ item: "furniture/chair", at: [100, 50, 0], name: "Seat" },
                           { item: "kitchen/mug" },
                           { item: "/parts/x.skl", at: "0; 0; 10 cm" }])
  end

  it "is reached from the document" do
    expect(SketchLinux::Document.new(client).library).to be_a(described_class)
  end
end

RSpec.describe SketchLinux::Component do
  it "reports the library part and the world bounds of the instance" do
    data = { "id" => 205, "kind" => "instance", "definition" => 204, "library" => "furniture/chair",
             "bounds" => { "min" => [-12, -12, 0], "max" => [12, 12, 45.5] } }
    client = FakeClient.new("document.find" => data)
    component = described_class.new(client, 205)
    expect(component.library).to eq("furniture/chair")
    expect(component.bounds).to eq(data["bounds"])
    expect(component.definition).to eq(204)
    expect(client.calls.first).to eq(["document.find", { id: 205 }])
  end
end
