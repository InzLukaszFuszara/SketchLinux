# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # References to document elements by stable ids (ROADMAP §3.4). They are plain Hashes, the
  # same as the JSON-RPC protocol uses, e.g. `{ "face" => { "body" => 101, "f" => 3 } }`.
  module Ref
    module_function

    def face(body, f) = { "face" => { "body" => body, "f" => f } }
    def vertex(body, v) = { "vertex" => { "body" => body, "v" => v } }
    def edge(body, a, b) = { "edge" => { "body" => body, "a" => [a, b].min, "b" => [a, b].max } }
    def object(id) = { "object" => id }
    def tag(id) = { "tag" => id }
    def set(id) = { "set" => id }

    # Kind of a reference: "face", "edge", "vertex", "object", …
    def kind(ref) = ref.keys.first

    # Object id of a reference (the body of a mesh element).
    def owner(ref)
      value = ref.values.first
      value.is_a?(Hash) ? value["body"] : value
    end
  end

  # The selection (ROADMAP §3.4): one model for the viewport, the outliner and scripts.
  # Operators: :replace, :add, :subtract, :toggle, :intersect.
  class Selection
    OPERATORS = %i[replace add subtract toggle intersect].freeze

    def initialize(client)
      @client = client
    end

    # @return [Array<Hash>] selected element references in a stable order
    def items = state["items"]
    alias to_a items
    def count = state["count"]
    def empty? = count.zero?

    # @return [Hash{String => Integer}] e.g. {"face" => 2}
    def count_by_kind = state["count_by_kind"]

    # Picks explicit elements and combines them with the selection.
    def pick(elements, operator: nil)
      call("selection.pick", { elements: Array(elements), operator: operator&.to_s })
    end

    # Picks with a method: :all, :none, :invert, :connected, :grow, :shrink.
    def select(method, operator: nil) = call("selection.pick", { method: method.to_s, operator: operator&.to_s })

    def all(operator: nil) = select(:all, operator: operator)
    def invert = select(:invert)
    def connected(operator: nil) = select(:connected, operator: operator)
    def grow = select(:grow)
    def shrink = select(:shrink)

    # The edge loop (or ring) through an edge of a quad mesh.
    def edge_loop(edge, operator: nil) = method_pick({ loop: { edge: edge } }, operator)
    def edge_ring(edge, operator: nil) = method_pick({ ring: { edge: edge } }, operator)

    # Faces connected to `face` whose normals are within `degrees` of it.
    def within_angle(face, degrees, operator: nil) = method_pick({ angle: { face: face, degrees: degrees } }, operator)

    # Elements similar to `seed` by :kind, :tag, :material, :definition or :size.
    def similar(seed, by:, tolerance: 0.01, operator: nil)
      method_pick({ similar: { seed: seed, by: by.to_s, tolerance: tolerance } }, operator)
    end

    # Selects by a query such as `face.area < 1 mm²` (see docs/selection-queries.md).
    def query(text, operator: nil) = call("selection.query", { text: text, operator: operator&.to_s })

    # Region pick in screen pixels, like dragging in the viewport:
    # - `rect: [[x0, y0], [x1, y1]]` — left→right window, right→left crossing;
    # - `lasso: [[x, y], …]` (with `crossing:`), `touch: [[x, y], …]`, `paint: [[x, y], …]`
    #   with `radius:`.
    def region(rect: nil, lasso: nil, touch: nil, paint: nil, crossing: false, radius: 10,
               operator: nil, viewport: [800, 600])
      region =
        if rect then { rect: { from: rect[0], to: rect[1] } }
        elsif lasso then { lasso: { points: lasso, crossing: crossing } }
        elsif touch then { touch: { points: touch } }
        elsif paint then { paint: { points: paint, radius: radius } }
        else raise ArgumentError, "give rect:, lasso:, touch: or paint:"
        end
      call("selection.region", { region: region, viewport: viewport, operator: operator&.to_s })
    end

    def clear = call("selection.clear")

    # Kinds that can be picked, e.g. [:face, :edge]; [] allows every kind.
    def filter = state["filter"]

    def filter=(kinds)
      call("selection.set_filter", { kinds: Array(kinds).map(&:to_s) })
    end

    # Operator used when a pick names none (sticky mode); nil returns to replace.
    def sticky = state["sticky"]

    def sticky=(operator)
      call("selection.set_sticky", { operator: operator&.to_s })
    end

    # Where clicks and region picks reach: :free, or :in_section (only elements reaching into
    # the section slab on the active plane; choosing it shows the slab).
    def scope = state["scope"].to_sym

    def scope=(value)
      call("selection.set_scope", { scope: value.to_s })
    end

    # @return [Array<Hash>] steps with "method", "operator", "filter", "count", "enabled"
    def history = @client.call("selection.history")

    # Selection undo (Ctrl+Alt+Z), separate from model undo.
    def undo_step = call("selection.undo_step")
    def redo_step = call("selection.redo_step")

    # Disables (or enables) a history step; the selection is recomputed from the history.
    def disable_step(index) = call("selection.edit_step", { index: index, enabled: false })
    def enable_step(index) = call("selection.edit_step", { index: index, enabled: true })
    def set_step_operator(index, operator) = call("selection.edit_step", { index: index, operator: operator.to_s })

    def state = @client.call("selection.get")

    # @return [SoftFalloff] the soft-selection falloff of the document
    def soft = SoftFalloff.new(@client)

    private

    def method_pick(method, operator) = call("selection.pick", { method: method, operator: operator&.to_s })

    def call(method, params = nil) = @client.call(method, params&.compact)
  end

  # Soft-selection falloff (ROADMAP §3.8): full strength within the inner radius of the centre,
  # fading to nothing at the outer radius, with optional ellipsoid factors along the U, W and N
  # axes of the active plane (turn the plane to turn the falloff). Changing it is one undoable
  # step on the timeline.
  class SoftFalloff
    PROFILES = %i[smoothstep cosine gaussian linear constant].freeze

    def initialize(client)
      @client = client
    end

    # Changes the given settings and keeps the others. Radii are millimetres or texts such as
    # "2 cm" or "50 %" (of the active plane's 100 %); the centre is a point, a text such as
    # "0; 0; 3 m", or :selection (the mean of the selected vertices).
    # @return [Hash] the new settings
    def set(center: nil, r_in: nil, r_out: nil, profile: nil, radii: nil)
      centre = center == :selection ? "selection" : center
      @client.call("selection.set_soft",
                   { centre: centre, r_in: r_in, r_out: r_out, profile: profile&.to_s, radii: radii }.compact)
    end

    # Turns the soft selection off (one undoable step): moves are rigid again. Setting any
    # value turns it on again.
    def clear = @client.call("selection.clear_soft")

    # @return [Hash, nil] "centre", "r_in", "r_out", "profile", "radii", and the active plane's
    #   "angles" and axes "u", "w", "n" the falloff is measured along (nil until set)
    def state = @client.call("selection.soft")
    def set? = !state.nil?
    def center = state&.fetch("centre")
    def r_in = state&.fetch("r_in")
    def r_out = state&.fetch("r_out")
    def profile = state&.fetch("profile")&.to_sym
    def axes = state&.values_at("u", "w", "n")
    def radii = state&.fetch("radii")

    # @return [Array<Hash, nil>, nil] the drawn inner and outer rings, each "centre" and
    #   "radius" (in the first axis' units): through the centre, or while a section is shown
    #   where the falloff cuts the active plane (nil where the plane misses it)
    def rings = state&.fetch("rings")

    # Weights of the vertices of the bodies holding the selection (every body when nothing is
    # selected, or with all: true), zero weights included.
    # @return [Hash{Hash => Float}] vertex reference → weight
    def weights(all: false)
      @client.call("selection.soft_weights", { all: all }).to_h { [_1["element"], _1["weight"]] }
    end
  end

  # A named selection set: static ids or a live recipe (ROADMAP §3.4).
  class SelectionSet
    attr_reader :id

    def initialize(client, id)
      @client = client
      @id = id
    end

    # Creates a set from the current selection (`live: true` keeps its history as a recipe) or
    # from a query (always live).
    def self.create(name, live: false, query: nil, client: SketchLinux.client)
      new(client, client.call("set.create", { name: name, live: live, query: query }.compact))
    end

    def data = @client.call("set.list").find { |s| s["id"] == @id }
    def name = data["name"]
    def live? = data["live"]

    # @return [Array<Hash>] the elements, recomputed for live sets
    def elements = @client.call("set.elements", { set: @id })

    # Combines the set with the selection.
    def apply(operator: :replace) = @client.call("set.apply", { set: @id, operator: operator.to_s })

    def delete = @client.call("set.delete", { set: @id })
  end

  # One feature of the timeline (ROADMAP §3.9).
  Feature = Struct.new(:id, :label, :name, :params, :suppressed, :error, :active, keyword_init: true)

  # The history of operations that produces the document.
  class Timeline
    def initialize(client)
      @client = client
    end

    # @return [Array<Feature>]
    def features
      data["features"].map do |f|
        Feature.new(id: f["id"], label: f["label"], name: f["name"], params: f["params"],
                    suppressed: f["suppressed"], error: f["error"], active: f["active"])
      end
    end

    # Number of active features (the roll-back marker).
    def marker = data["marker"]

    # Moves the roll-back marker so that `count` features are active.
    def rollback_to(count) = @client.call("timeline.rollback_to", { count: count })

    def suppress(feature, suppressed: true)
      @client.call("timeline.suppress", { feature: id_of(feature), suppressed: suppressed })
    end

    # Changes parameters of a feature, e.g. `edit(move, delta: [0, 0, 5])`.
    def edit(feature, **params) = @client.call("timeline.edit", { feature: id_of(feature), params: params })

    def delete(feature) = @client.call("timeline.delete", { feature: id_of(feature) })

    def parametric? = data["parametric"]

    def parametric=(on)
      @client.call("timeline.set_parametric", { parametric: on })
    end

    private

    def data = @client.call("timeline.features")
    def id_of(feature) = feature.respond_to?(:id) ? feature.id : feature
  end

  # A tag (SketchUp-style layer): visibility and lock for the objects carrying it.
  class Tag
    attr_reader :id

    def initialize(client, id)
      @client = client
      @id = id
    end

    def data = @client.call("tag.list").find { |t| t["id"] == @id }
    def name = data["name"]
    def visible? = data["visible"]
    def locked? = data["locked"]

    def visible=(on)
      @client.call("tag.set_visible", { tag: @id, visible: on })
    end

    def locked=(on)
      @client.call("tag.set_locked", { tag: @id, locked: on })
    end
  end

  # A body, group or component instance of the document.
  class Element
    attr_reader :id

    def initialize(client, id)
      @client = client
      @id = id
    end

    def data = @client.call("document.find", { id: @id })
    def name = data["name"]
    def kind = data["kind"]
    def parent = data["parent"]
    def translation = data["translation"]
    def visible? = data["visible"]
    def locked? = data["locked"]
    def ref = Ref.object(@id)

    # Mesh of a body in world coordinates: "vertices" (id, position) and "faces" (id, vertex ids).
    def mesh = @client.call("document.mesh", { id: @id })

    # Stable ids of the faces of a body.
    def face_ids = data["face_ids"]
    def faces = face_ids.map { |f| Ref.face(@id, f) }

    def name=(name)
      @client.call("document.rename", { element: ref, name: name })
    end

    # @return [Array<Tag>]
    def tags = data["tags"].map { |t| Tag.new(@client, t) }

    def tags=(tags)
      @client.call("tag.assign", { objects: [@id], tags: Array(tags).map { |t| t.respond_to?(:id) ? t.id : t } })
    end

    def move(delta) = @client.call("document.move", { elements: [ref], delta: delta })

    # Opens a group or component instance to edit it in place (ROADMAP §7 M3.12): its faces,
    # edges and vertices can be picked, everything else is dimmed and cannot be picked, and an
    # edit through an instance changes every instance. Groups and instances that hold it are
    # opened too. Returns self.
    def open
      @client.call("editing.open", { id: @id })
      self
    end

    # Whether this group or instance is open (on the editing path).
    def open? = data["open"]

    # Physics tags for MuJoCo (MJCF) as a Hash with string keys: "mass" (kg) or "density"
    # (kg/m³), "friction", "contype", "conaffinity", "condim", "rgba" (bodies only),
    # "inertial", "joints" and "sites". Lengths are mm in the object's frame, angles degrees.
    # Tags that are not set are left out; an untagged object gives {}.
    def mjcf = @client.call("mjcf.get", { id: @id })

    # Replaces the physics tags (nil or {} removes them). Keys may be symbols.
    def mjcf=(tags)
      @client.call("mjcf.set", { id: @id, tags: tags.nil? || tags.empty? ? nil : tags })
    end

    # Changes some physics tags and keeps the others; a nil value removes that tag.
    # @return [Hash] the new tags
    def update_mjcf(**changes)
      tags = mjcf.merge(changes.transform_keys(&:to_s)).compact
      @client.call("mjcf.set", { id: @id, tags: tags.empty? ? nil : tags })
    end

    def ==(other) = other.is_a?(Element) && other.id == id
    alias eql? ==
    def hash = id.hash
  end

  # A component instance (ROADMAP §7 M2): shares its definition with the other instances.
  class Component < Element
    def definition = data["definition"]

    # Id of the library part this component was inserted from ("furniture/chair"), or nil.
    def library = data["library"]

    # World bounding box: { "min" => [x, y, z], "max" => [x, y, z] } in mm.
    def bounds = data["bounds"]

    # @return [Array<Component>] every instance of the same definition
    def instances
      @client.call("component.instances", { definition: definition })["instances"].map { |i| Component.new(@client, i) }
    end

    # Bodies of the shared definition (editing one edits every instance).
    def bodies
      children = @client.call("component.instances", { definition: definition })["children"]
      children.map { |c| Element.new(@client, c["id"]) }
    end

    # Splits this instance off into its own definition.
    def make_unique
      @client.call("component.make_unique", { instance: @id })
      self
    end

    # Places another instance of the definition.
    def place(translation: [0, 0, 0])
      id = @client.call("component.place", { definition: definition, translation: translation })["id"]
      Component.new(@client, id)
    end
  end
end
