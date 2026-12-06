# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # Tilt of a plane relative to the floor plan.
  Tilt = Struct.new(:angle_deg, :rising_towards)

  # A percent-offset vector (POV): three percentages that tilt the reference axis away from the
  # floor plan's "up" (ROADMAP §3.1). A plain value; `Pov.new(0, 0, 100)` tilts 45° towards +X.
  class Pov
    attr_reader :x, :y, :z

    def initialize(x = 0, y = 0, z = 0)
      @x = Float(x)
      @y = Float(y)
      @z = Float(z)
      raise ArgumentError, "The coordinates must be finite numbers" unless to_a.all?(&:finite?)
    end

    # Parses text typed on the keyboard ("0; 0; 100", "12,5; 0; 0", "pov 0 0 100") with the
    # program's own parser; raises {ApiError} with a localised message.
    def self.parse(text, client: SketchLinux.client)
      raise ConnectionError, "call SketchLinux.connect first" unless client

      new(*client.call("pov.parse", { text: text })["pov"])
    end

    # The POV whose plane has the normal `m` (canonical, `[MATH-13.1]`).
    def self.canonical(normal)
      m = normal.map(&:to_f)
      return new(*Native::Pov.canonical(m)) if Native.available?

      len = Math.sqrt(m.sum { _1 * _1 })
      raise ArgumentError, "The vector has zero length" if len.zero?

      nx, ny, nz = m[2] / len, m[1] / len, -m[0] / len
      nx >= 0.5 ? new(0, 100 * ny / nx, 100 * nz / nx) : new(100 * (nx - 1), 100 * ny, 100 * nz)
    end

    def self.[](*values) = new(*values.flatten)

    def to_a = [x, y, z]

    # Unit normal of a plane with this POV (`[MATH-2.1]`); raises for the zero vector.
    def normal
      v = [-z / 100.0, y / 100.0, 1 + (x / 100.0)]
      len = Math.sqrt(v.sum { _1 * _1 })
      raise ArgumentError, "The vector has zero length" if len < 1e-12

      v.map { _1 / len }
    end

    # Plane frame `{"u"=>…, "w"=>…, "n"=>…}` (`[MATH-2.2]`, `[MATH-3.1]`).
    def frame
      return Native::Plane.frame(to_a) if Native.available?

      m = normal
      projected = [1 - (m[0] * m[0]), -m[0] * m[1], -m[0] * m[2]]
      len = Math.sqrt(projected.sum { _1 * _1 })
      u = len < 1e-12 ? [0.0, m[0].positive? ? 1.0 : -1.0, 0.0] : projected.map { _1 / len }
      w = [(m[1] * u[2]) - (m[2] * u[1]), (m[2] * u[0]) - (m[0] * u[2]), (m[0] * u[1]) - (m[1] * u[0])]
      { "u" => u, "w" => w, "n" => m }
    end

    # How the plane of this POV is tilted away from the floor plan.
    # @return [Tilt]
    def tilt
      m = normal
      angle = Math.acos(m[2].clamp(-1.0, 1.0)) * 180 / Math::PI
      h = Math.hypot(m[0], m[1])
      rising = m[2].abs < 1e-9 || h < 1e-9 ? nil : [-m[0] / h * (m[2] <=> 0), -m[1] / h * (m[2] <=> 0)]
      Tilt.new(angle, rising)
    end

    def zero? = to_a.all?(&:zero?)
    def ==(other) = other.is_a?(Pov) && to_a == other.to_a
    alias eql? ==
    def hash = to_a.hash
    def to_s = to_a.map { |v| "#{(v.round(6) + 0.0).to_s.delete_suffix('.0')} %" }.join("; ")
    def inspect = "#<SketchLinux::Pov #{self}>"
  end

  # A sketch plane of the document. Every reader asks the program, so a proxy stays current
  # after undo. `Plane.new(client)` follows whichever plane is active.
  class Plane
    def initialize(client, id = nil)
      @client = client
      @id = id
    end

    # Stable id (the floor plan is 1).
    def id = @id || data["id"]
    def name = data["name"]
    def active? = data["active"]
    def floor_plan? = id == 1
    # Origin in mm.
    def origin = data["origin"]
    # Percent-offset vector `[x, y, z]` (zero = floor plan); see also #to_pov.
    def pov = data["pov"]
    # @return [Pov]
    def to_pov = Pov.new(*pov)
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
      @client.call("plane.set_pov_text", target.merge(text: text))
    end

    # Sets the percent-offset vector (an array or a {Pov}); raises {ApiError} for invalid
    # vectors (nothing changes).
    def pov=(value)
      @client.call("plane.set_pov", target.merge(pov: value.to_a.map(&:to_f)))
    end

    # Moves the origin (mm). `at_ms` merges a drag into one undo step, like Document#move.
    def set_origin(xyz, at_ms: nil)
      @client.call("plane.set_origin", target.merge({ origin: xyz.map(&:to_f), at_ms: at_ms }.compact))
    end

    def origin=(xyz)
      set_origin(xyz)
    end

    def name=(text)
      @client.call("document.rename", { element: { plane: id }, name: text })
    end

    # Makes this plane the active sketch plane.
    def activate
      @client.call("plane.set_active", { plane: id })
      self
    end

    # Deletes the plane; the floor plan cannot be deleted. If it was active, the floor plan
    # becomes active.
    def delete = @client.call("document.delete", { elements: [{ plane: id }] })

    def ==(other) = other.is_a?(Plane) && other.id == id
    alias eql? ==
    def hash = id.hash
    def inspect = "#<SketchLinux::Plane #{id} #{name.inspect}>"

    private

    def target = @id ? { plane: @id } : {}

    def data = @id ? @client.call("plane.get", { plane: @id }) : @client.call("plane.active")
  end

  # The document's sketch planes (the floor plan first).
  class Planes
    include Enumerable

    def initialize(client)
      @client = client
    end

    def each(&)
      @client.call("plane.list").map { |p| Plane.new(@client, p["id"]) }.each(&)
    end

    def size = @client.call("plane.list").size

    # The plane named `name`, or nil.
    def [](name) = find { |p| p.name == name }

    def floor_plan = Plane.new(@client, 1)

    # The active plane (fixed to the plane active now; see Document#active_plane for a proxy
    # that follows activation).
    def active = Plane.new(@client, @client.call("plane.active")["id"])

    def active=(plane)
      @client.call("plane.set_active", { plane: plane.is_a?(Plane) ? plane.id : plane })
    end

    # Adds a plane. `pov` is an array, a {Pov} or text ("0; 0; 100"); `origin` in mm.
    def add(name:, pov: [0, 0, 0], origin: [0, 0, 0])
      params = { name: name, origin: origin.map(&:to_f) }
      if pov.is_a?(String)
        params[:text] = pov
      else
        params[:pov] = pov.to_a.map(&:to_f)
      end
      Plane.new(@client, @client.call("plane.add", params)["id"])
    end
  end

  # The open document.
  class Document
    def initialize(client)
      @client = client
    end

    # @return [Plane] proxy that follows whichever plane is active
    def active_plane = Plane.new(@client)

    # @return [Planes]
    def planes = Planes.new(@client)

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
