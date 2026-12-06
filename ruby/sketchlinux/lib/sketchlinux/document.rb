# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # Tilt of a plane relative to the floor plan.
  Tilt = Struct.new(:angle_deg, :rising_towards)

  # Live proxy of the document's active sketch plane; every reader asks the program.
  class Plane
    def initialize(client)
      @client = client
    end

    def name = data["name"]
    def origin = data["origin"]
    # Percent-offset vector `[x, y, z]` (zero = floor plan).
    def pov = data["pov"]
    # Plane normal `N` (ROADMAP [MATH-2.1]).
    def normal = data["normal"]
    def u = data["u"]
    def w = data["w"]

    # @return [Tilt]
    def tilt
      t = data["tilt"]
      Tilt.new(t["angle_deg"], t["rising_towards"])
    end

    # Sets the vector from text typed on the keyboard, e.g. "0; 0; 100" or "12,5; 0; 0".
    def pov_text=(text)
      @client.call("plane.set_pov_text", { text: text })
    end

    # Sets the percent-offset vector; raises {ApiError} for invalid vectors (nothing changes).
    def pov=(value)
      @client.call("plane.set_pov", { pov: value.map(&:to_f) })
    end

    private

    def data = @client.call("plane.active")
  end

  # The open document.
  class Document
    def initialize(client)
      @client = client
    end

    # @return [Plane]
    def active_plane = Plane.new(@client)

    # @return [Camera]
    def camera = Camera.new(@client)

    # @return [View]
    def view = View.new(@client)

    # @return [Selection]
    def selection = Selection.new(@client)

    # @return [Timeline]
    def timeline = Timeline.new(@client)

    # Opens a built-in sample object (`"vase"`, `"torus"`, `"cylinder"`, `"box"`) as a new
    # document and frames it. The result has "body" (its id), "min", "max" and "triangles".
    def load_sample(name) = @client.call("scene.load_sample", { name: name })

    # @return [Hash] "units", "objects", "revision", "dirty", "path", "title", "parametric"
    def info = @client.call("document.info")
    def dirty? = info["dirty"]
    def title = info["title"]

    # Units of the document ("mm", "cm", "m", "in", "ft"), stored in the file.
    def units = info["units"]

    def units=(unit)
      @client.call("document.set_units", { unit: unit.to_s })
    end

    # Top-level bodies, groups and instances (or the children of `parent`).
    # @return [Array<Element>]
    def elements(parent: nil)
      @client.call("document.objects", { parent: parent }.compact).map { |o| element(o) }
    end

    # Every object, nested ones included.
    def all_elements = @client.call("document.objects", { all: true }).map { |o| element(o) }

    # @return [Element, Component]
    def find(id) = element(@client.call("document.find", { id: id }))

    # Elements matching a query, without changing the selection.
    def query(text) = @client.call("document.query", { text: text })

    # Adds a box body; returns it.
    def add_box(size:, min: [0, 0, 0], name: "Box", parent: nil)
      element(@client.call("document.add_box", { size: size, min: min, name: name, parent: parent }.compact))
    end

    # Moves elements (default: the selection) by `delta` mm. `at_ms` (a drag's clock in ms)
    # merges continuous moves into one undo step until #end_drag or a pause of 500 ms.
    def move(delta, elements: nil, at_ms: nil)
      @client.call("document.move", { delta: delta, elements: elements, at_ms: at_ms }.compact)
    end

    # Ends a drag (mouse release).
    def end_drag = @client.call("document.end_drag")

    # Deletes elements (default: the selection). Returns "vanished": selected elements gone.
    def delete(elements = nil) = @client.call("document.delete", { elements: elements }.compact)

    # Inserts a vertex into a mesh edge at `t` (0..1 from its first vertex).
    def split_edge(edge, t: 0.5) = @client.call("document.split_edge", { edge: edge, t: t })

    def merge_vertices(keep, remove) = @client.call("document.merge_vertices", { keep: keep, remove: remove })

    # Groups objects; returns the group.
    def group(elements, name: "Group")
      element(@client.call("document.group", { members: ids(elements), name: name }))
    end

    def ungroup(group) = @client.call("document.ungroup", { group: id_of(group) })

    # Makes a component of objects; returns its first instance.
    def make_component(elements, name: "Component")
      element(@client.call("component.make", { members: ids(elements), name: name }))
    end

    # @return [Tag]
    def create_tag(name) = Tag.new(@client, @client.call("tag.create", { name: name }))

    # @return [Array<Tag>]
    def tags = @client.call("tag.list").map { |t| Tag.new(@client, t["id"]) }

    # @return [Array<SelectionSet>]
    def selection_sets = @client.call("set.list").map { |s| SelectionSet.new(@client, s["id"]) }

    def create_selection_set(name, live: false, query: nil) = SelectionSet.create(name, live: live, query: query, client: @client)

    # Model undo; returns "label" (the undone action) and "vanished".
    def undo = @client.call("document.undo")
    def redo = @client.call("document.redo")

    # @return [Hash] "undo" (labels, oldest first), "redo" (next first), "bytes"
    def undo_stack = @client.call("document.undo_stack")

    # Saves to a `.skl` file (atomically).
    def save(path) = @client.call("document.save", { path: path.to_s })

    # Deterministic hash of the document state.
    def state_hash = @client.call("document.state_hash")

    private

    def element(data)
      klass = data["kind"] == "instance" ? Component : Element
      klass.new(@client, data["id"])
    end

    def id_of(e) = e.respond_to?(:id) ? e.id : e
    def ids(list) = Array(list).map { |e| id_of(e) }
  end
end
