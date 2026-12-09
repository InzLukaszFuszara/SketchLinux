# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # Tilt of a plane relative to the floor plan.
  Tilt = Struct.new(:angle_deg, :rising_towards)

  # A percent-offset vector (POV): three percentages that tilt the reference axis away from the
  # floor plan's "up" (ROADMAP §3.1). A plain value; `Pov.new(0, 0, 100)` tilts 45° towards +X.
  class Pov
    attr_reader :x, :y, :z, :scale

    # `scale:` is the scale of 100 % in mm (ROADMAP §3.1); nil leaves it to the plane or
    # document the POV is used with.
    def initialize(x = 0, y = 0, z = 0, scale: nil)
      @x = Float(x)
      @y = Float(y)
      @z = Float(z)
      raise ArgumentError, "The coordinates must be finite numbers" unless to_a.all?(&:finite?)

      @scale = scale && Pov.check_scale(Float(scale))
    end

    # Returns `mm` if it is a valid scale of 100 % (positive and finite); raises otherwise.
    def self.check_scale(mm)
      return mm if mm.is_a?(Numeric) && mm.finite? && mm.positive?

      raise ArgumentError, "The scale of 100 % must be a positive length, e.g. 100 mm"
    end

    # Parses text typed on the keyboard ("0; 0; 100", "12,5; 0; 0", "pov 0 0 100") with the
    # program's own parser; raises {ApiError} with a localised message.
    def self.parse(text, client: SketchLinux.client)
      raise ConnectionError, "call SketchLinux.connect first" unless client

      r = client.call("pov.parse", { text: text })
      raise ArgumentError, "#{text.inspect} gives only a scale, no vector" unless r["pov"]

      new(*r["pov"], scale: r["scale"])
    end

    # The POV whose plane has the normal `m` (canonical, `[MATH-13.1]`).
    def self.canonical(normal)
      m = normal.map(&:to_f)
      return new(*Native::Pov.canonical(m)) if Native.available?

      len = Math.sqrt(m.sum { _1 * _1 })
      raise ArgumentError, "The vector has zero length" if len.zero?

      nx = m[2] / len
      ny = m[1] / len
      nz = -m[0] / len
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
      u = if len < 1e-12
            [0.0, m[0].positive? ? 1.0 : -1.0, 0.0]
          else
            projected.map { _1 / len }
          end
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

    # POV vector `V(p, s) = s · (−p_z/100, p_y/100, 1 + pₓ/100)` in mm (`[MATH-1.3]`).
    def vector(scale: self.scale)
      s = Pov.check_scale(scale || raise(ArgumentError, "no scale of 100 % given"))
      [s * -z / 100.0, s * y / 100.0, s * (1 + (x / 100.0))]
    end

    # Percent length `ℓ = s · q / 100` in mm (`[MATH-1.4]`), e.g. `length(50)` is half the scale.
    def length(percent, scale: self.scale)
      Pov.check_scale(scale || raise(ArgumentError, "no scale of 100 % given")) * Float(percent) / 100.0
    end

    # The same POV with another scale.
    def with_scale(scale) = Pov.new(x, y, z, scale: scale)

    def zero? = to_a.all?(&:zero?)
    def ==(other) = other.is_a?(Pov) && to_a == other.to_a && scale == other.scale
    alias eql? ==
    def hash = [*to_a, scale].hash

    def to_s
      text = to_a.map { |v| "#{(v.round(6) + 0.0).to_s.delete_suffix(".0")} %" }.join("; ")
      scale ? "#{text}; #{(scale.round(6) + 0.0).to_s.delete_suffix(".0")} mm" : text
    end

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
    # Origin in percent of the scale of 100 % along the world axes: `[0, 0, 100]` is 100 mm
    # above the world origin when 100 % = 100 mm.
    def origin_percent = data["origin_percent"]
    # Angles about the world X, Y and Z axes in degrees, applied in that order to the floor
    # plan about the origin ([MATH-2.9]); zero = floor plan.
    def angles = data["angles"]
    # The canonical percent-offset vector of the plane's normal `[x, y, z]` ([MATH-13.1]); see
    # also #to_pov.
    def pov = data["pov"]

    # @return [Pov] with the plane's scale
    def to_pov
      d = data
      Pov.new(*d["pov"], scale: d["scale"])
    end

    # The scale of 100 % in mm.
    def pov_scale = data["scale"]
    # POV vector `V` (mm) and its length `|V|` (`[MATH-1.3]`).
    def vector = data["vector"]
    def vector_length = data["vector_length"]

    # Sets the scale of 100 %: mm as a number, or text in any unit ("2 m", "3' 6\"").
    def pov_scale=(value)
      params = value.is_a?(String) ? { text: value } : { scale: Float(value) }
      @client.call("plane.set_scale", target.merge(params))
    end

    # Drawn size `[width, height]` in mm (along U and W, centred on the origin), or nil when
    # the plane is sized to the model.
    def size = data["size"]

    # Sets the drawn size: `[width, height]` in mm, text such as "2 m; 1 m", "50 %; 50 %" or
    # "1 m" (a square), or nil (or "auto") to size the plane to the model.
    def size=(value)
      params = value.is_a?(String) ? { text: value } : { size: value&.map { Float(_1) } }
      @client.call("plane.set_size", target.merge(params))
    end

    # Plane normal `N` (ROADMAP [MATH-2.1]).
    def normal = data["normal"]
    def u = data["u"]
    def w = data["w"]

    # @return [Tilt]
    def tilt
      t = data["tilt"]
      Tilt.new(t["angle_deg"], t["rising_towards"])
    end

    # Sets the vector from text typed on the keyboard, e.g. "0; 0; 100" or "12,5; 0; 0"; also
    # "0; 0; 100; 2 m" (with the scale of 100 %) and "100 % = 2 m" (the scale only).
    def pov_text=(text)
      @client.call("plane.set_pov_text", target.merge(text: text))
    end

    # Turns the plane: angles about the world X, Y and Z axes in degrees (an array, or text
    # such as "0; 45; 0" or "0°; 45°; 0°"); one undoable step ([MATH-2.9]).
    def angles=(value)
      @client.call("plane.set_angles", target.merge(angles: value.is_a?(String) ? value : value.map(&:to_f)))
    end

    # Moves the origin to percentages of the scale of 100 % along the world axes.
    def origin_percent=(xyz)
      @client.call("plane.set_origin_percent", target.merge(percent: xyz.map(&:to_f)))
    end

    # Sets the plane's normal from a percent-offset vector (an array or a {Pov}): the plane
    # gets the angles of that vector's frame ([MATH-2.2]); raises {ApiError} for invalid
    # vectors (nothing changes).
    def pov=(value)
      @client.call("plane.set_pov", target.merge(pov: value.to_a.map(&:to_f)))
      self.pov_scale = value.scale if value.is_a?(Pov) && value.scale
    end

    # Moves the origin (mm). `at_ms` merges a drag into one undo step, like Document#move.
    def set_origin(xyz, at_ms: nil)
      @client.call("plane.set_origin", target.merge({ origin: xyz.map(&:to_f), at_ms: at_ms }.compact))
    end

    def origin=(xyz)
      set_origin(xyz)
    end

    # Types the origin as text, e.g. "0; 0; 3 m" (bare numbers in the document's unit).
    def origin_text=(text)
      @client.call("plane.set_pov_text", target.merge(text: "origin #{text}"))
    end

    # Puts the origin where a click at pixel `at` lands: a vertex under the pointer snaps to its
    # position, a face gives the surface point, empty space the point on the plane. Returns what
    # it snapped to (:vertex, :face or :plane).
    def pick_origin(at, viewport: [800, 600])
      r = @client.call("plane.pick_origin", target.merge(at: at, viewport: viewport))
      r["snapped"].to_sym
    end

    # Drags a gizmo handle (:u, :w, :n move the origin along an axis — [MATH-3.2]; :tilt_u and
    # :tilt_w turn the plane about an axis — [MATH-3.3]) along pixel points `[[x, y], …]`. One
    # drag is one undo step.
    def drag_gizmo(handle, path, viewport: [800, 600])
      @client.call("plane.drag_gizmo", target.merge(handle: handle.to_s, path: path, viewport: viewport))
    end

    # Moves the origin one step (10 % of the scale of 100 %, or `step`: mm or text such as
    # "5 %") along :u, :"-u", :w, :"-w", :n or :"-n", as the arrow keys on the gizmo do.
    def nudge(direction, step: nil)
      @client.call("plane.nudge", target.merge({ direction: direction.to_s, step: step }.compact))
    end

    # Saves the plane under a new name (a named plane with the same origin, vector and scale)
    # and makes the copy active unless `activate: false`.
    def save_as(name, activate: true)
      raise ArgumentError, "only the active plane can be saved" unless active?

      Plane.new(@client, @client.call("plane.save_as", { name: name, activate: activate })["id"])
    end

    # How a construction plane is built ({"kind" => "offset", "label" => …, "params" => …}), or
    # nil for a free plane.
    def construction = data["construction"]
    def construction? = !construction.nil?
    # Why a construction plane cannot follow its inputs (translated), or nil.
    def broken = data["broken"]
    def broken? = !broken.nil?

    # Changes the construction of a construction plane (e.g. a new angle or distance); see
    # Planes#construct for the arguments.
    def construction=(spec)
      kind, params = spec.first
      @client.call("plane.set_construction", target.merge(construction: Planes.spec(kind, params)))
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
  # One part of the component library.
  LibraryItem = Struct.new(:id, :name, :label, :category, :category_label, :source, :path, keyword_init: true) do
    def bundled? = source == "bundled"
  end

  # The component library (ROADMAP §7 M2): a bundled CC BY-SA set and the user's folders of
  # `.skl` files. Inserting a part places an instance of a component; a part inserted again
  # reuses its definition.
  class Library
    include Enumerable

    def initialize(client)
      @client = client
    end

    # Parts whose name or category matches `query` (in English or the UI language), optionally
    # only from the category `category` (a key, e.g. "furniture").
    # @return [Array<LibraryItem>]
    def items(query: "", category: nil)
      @client.call("library.list", { query: query, category: category }.compact)["items"].map do |i|
        LibraryItem.new(**i.transform_keys(&:to_sym))
      end
    end
    alias search items

    def each(&) = items.each(&)

    def size = items.size

    # The part with the id or (translated) name `key`, or nil.
    def [](key) = items.find { |i| i.id == key || i.name == key || i.label == key }

    # Category key → label in the UI language.
    def categories = @client.call("library.list")["categories"].to_h { [_1["key"], _1["label"]] }

    # The user's library folders.
    # @return [Array<String>]
    def folders = @client.call("library.folders").map { _1["path"] }

    def add_folder(path)
      @client.call("library.add_folder", { path: path.to_s })
      self
    end

    def remove_folder(path)
      @client.call("library.remove_folder", { path: path.to_s })
      self
    end

    # Inserts `item` (a {LibraryItem}, its id or a path to a `.skl` file) standing on the active
    # plane at `at` (default: the plane's origin), and selects it. `name` names the component
    # the first time a part is inserted; later instances carry the component's name.
    # @return [Component]
    def insert(item, at: nil, name: nil)
      id = item.respond_to?(:id) ? item.id : item.to_s
      Component.new(@client, @client.call("library.insert", { item: id, at: at, name: name }.compact)["id"])
    end
  end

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

    # Adds a plane. `origin` in mm; `angles` about the world axes in degrees ([MATH-2.9]), or
    # else `pov`, an array, a {Pov} or text ("0; 0; 100"), for its normal.
    def add(name:, pov: [0, 0, 0], origin: [0, 0, 0], angles: nil)
      params = { name: name, origin: origin.map(&:to_f) }.merge(Planes.pov_params(pov))
      params[:angles] = angles.is_a?(String) ? angles : angles.map(&:to_f) if angles
      Plane.new(@client, @client.call("plane.add", params)["id"])
    end

    # The "pov"/"text" and "scale" parameters of a plane added with `pov`.
    def self.pov_params(pov)
      return { text: pov } if pov.is_a?(String)

      params = { pov: pov.to_a.map(&:to_f) }
      params[:scale] = pov.scale if pov.is_a?(Pov) && pov.scale
      params
    end

    # Adds a construction plane that follows its inputs (ROADMAP §7 M3.4). Inputs are points
    # (`[x, y, z]` or "0; 0; 3 m"), mesh elements (`{ vertex: { body: 101, v: 3 } }`, `{ face: …
    # }`, `{ edge: { body:, a:, b: } }`) or planes. Kinds:
    #
    # - `:three_points, points: [p, q, r]` — [MATH-2.4]
    # - `:tangent, face:, point:` — [MATH-2.5]
    # - `:angle_to_edge, edge:, angle:` (degrees from the edge's first face) — [MATH-2.6]
    # - `:mid_plane, a:, b:` (two points or two parallel faces) — [MATH-2.7]
    # - `:offset, base:, distance:` (a plane or face; mm, "2 m" or "50 %") — [MATH-2.8]
    def construct(kind, name: nil, activate: false, **params)
      call = { construction: Planes.spec(kind, params), activate: activate }
      call[:name] = name if name
      Plane.new(@client, @client.call("plane.construct", call)["id"])
    end

    # @api private
    def self.spec(kind, params)
      conv = lambda do |v|
        case v
        when Plane then { plane: v.id }
        when Array then v.map(&:to_f)
        else v
        end
      end
      out = { kind: kind.to_s }
      params.each { |k, v| out[k] = k.to_s == "points" ? v.map(&conv) : conv.call(v) }
      out
    end
  end

  # A section plane (ROADMAP §7 M3.8): a saved cut through the model, toggled on and off from
  # the outliner. While one is active and no section mode is on, the view hides what lies in
  # front of it. Its outline (where it cuts the meshes) can be exported to SVG in millimetres.
  class SectionPlane
    attr_reader :id

    def initialize(client, id)
      @client = client
      @id = id
    end

    def data = @client.call("section_plane.list").find { |s| s["id"] == @id }
    def name = data["name"]
    def origin = data["origin"]
    def pov = data["pov"]

    # What the plane was made with: the full turn of the plane it lay on (degrees about X, Y,
    # Z), that plane's [width, height] in mm (nil: sized to the model) and the section depth.
    def angles = data["angles"]
    def size = data["size"]
    def depth = data["depth"]
    def normal = data["normal"]
    def active? = data["active"]

    # Moves the plane: a point in mm or a text such as "0; 0; 30 mm".
    def origin=(point)
      @client.call("section_plane.edit", { plane: @id, origin: point })
    end

    def pov=(vector)
      @client.call("section_plane.edit", { plane: @id, pov: vector })
    end

    # Turns the plane on (true) or off (false); only one plane is active at a time.
    def active=(on)
      @client.call("section_plane.set_active", { plane: on ? @id : nil })
    end

    # @return [Array<Hash>] polylines with "points" (world mm), "plane_points" (U, W in mm),
    #   "closed" and "length" (mm)
    def outline = @client.call("section_plane.outline", { plane: @id })

    # Writes the outline as an SVG file in millimetres.
    def export_svg(path) = @client.call("section_plane.export_svg", { plane: @id, path: path.to_s })

    def remove = @client.call("section_plane.remove", { plane: @id })

    def ==(other) = other.is_a?(SectionPlane) && other.id == id
    alias eql? ==
    def hash = id.hash
  end

  # The tool frame of the modelling tools (ROADMAP §3.13): origin, POV and scale of 100 % with
  # their source (:plane, :typed, :picked, :view, :world). Every change is one undoable step.
  # A locked frame keeps its values and scale when the tool changes; an unlocked one returns to
  # the active plane.
  class ToolFrame
    SOURCES = %i[plane selection typed picked view world].freeze

    def initialize(client)
      @client = client
    end

    def state = @client.call("tool_frame.get")
    def origin = state["origin"]
    def pov = state["pov"]
    def scale = state["scale"]
    # The frame's turn about the world X, Y and Z axes in degrees, as a plane's.
    def angles = state["angles"]
    def source = state["source"].to_sym
    def locked? = state["locked"]
    def u = state["u"]
    def w = state["w"]
    def normal = state["n"]

    # Sets the frame: a source and optionally `angles` (degrees about the world X, Y and Z
    # axes, as a plane's), `pov`, `origin` (point or text), `scale` (mm or text such as "1 m")
    # and `locked`. `pick:` takes a face, an edge, two or three points or vertices (references,
    # see {Ref}, or points); two points also set the scale to their distance. The picked
    # direction becomes the canonical POV. The source :selection puts the origin at the centre
    # of the selection, with the active plane's turn.
    # @return [Hash] the new frame
    def set(source: nil, angles: nil, pov: nil, origin: nil, scale: nil, pick: nil, locked: nil)
      source = :picked if pick && source.nil?
      @client.call("tool_frame.set",
                   { source: source&.to_s, angles: angles, pov: pov, origin: origin, scale: scale,
                     pick: pick && Array(pick), locked: locked }.compact)
    end

    def angles=(angles)
      set(source: :typed, angles: angles)
    end

    def pick(*elements) = set(pick: elements)
    def lock = set(locked: true)
    def unlock = set(locked: false)

    def pov=(vector)
      set(source: :typed, pov: vector)
    end

    def scale=(value)
      set(scale: value)
    end

    def origin=(point)
      set(origin: point)
    end

    # What the Measurements box takes for the frame: "u; w; n" (also "50 %; 0; 25 %"),
    # "pov 0 0 100", "100 % = 2 m" or "origin 0; 0; 3 m". With `origin: true` frame
    # coordinates move the frame's origin there.
    # @return [Hash] "frame" and, for coordinates, "point" with "local" and "world"
    def input(text, origin: false) = @client.call("tool_frame.input", { text: text, origin: origin })

    # Frame coordinates (mm) → world, and back.
    def to_world(point) = @client.call("tool_frame.to_world", { point: point })
    def to_local(point) = @client.call("tool_frame.to_local", { point: point })
  end

  # Move, Rotate, Scale, Mirror and Array in the tool frame (ROADMAP §3.13). Each works on
  # `elements` (references, default: the selection) in `frame:` (a Hash with `pov`, `origin`,
  # `scale`; default: the document's tool frame). Each call is one undoable feature on the
  # timeline; calls with the same `at_ms` clock of a drag merge into one step. `copy: true`
  # transforms copies (new objects with new ids) and keeps the originals. The selection follows:
  # the copies, or for an array the originals and the copies.
  # In the section scope (`doc.selection.scope = :in_section`) Move, Rotate, Scale and Mirror
  # without `copy:` cut the section slab out of the selected bodies first and change only the
  # slices: new objects named "<body> slice", returned in "copies" and then selected.
  # `preview: true` only shows the result in the see-through pass and returns {View#see_through}.
  class Transform
    def initialize(client)
      @client = client
    end

    # Moves by `by` ([u, w, n] mm, a text such as "50 %; 0; 10 mm", or :pov for the frame's POV
    # vector V), or `along:` an axis (:u, :w, :n) by `distance` (mm or text).
    def move(by: nil, along: nil, distance: nil, **options)
      by = "pov" if by == :pov
      call("transform.move", { by: by, along: along&.to_s, distance: distance }, options)
    end

    # Rotates by `angle` degrees about :u, :w or :n through the frame's origin (right hand);
    # `snap:` rounds a dragged angle to a multiple of that many degrees.
    def rotate(angle:, axis: :n, snap: nil, **options)
      call("transform.rotate", { angle: angle, axis: axis.to_s, snap: snap }, options)
    end

    # Scales about the frame's origin by one factor or by [u, w, n] factors.
    def scale(factor:, **options) = call("transform.scale", { factor: factor }, options)

    # Mirrors across the frame's U–W plane; `copy: true` keeps the original.
    def mirror(**options) = call("transform.mirror", {}, options)

    # An array of `count` items including the original: :linear along `axis` with `spacing`
    # (mm or text such as "50 %"), or :circular about N over `angle` degrees.
    def array(count:, kind: :linear, axis: :u, spacing: nil, angle: 360, **options)
      params = { count: count, kind: kind.to_s }
      params.merge!(kind.to_sym == :linear ? { axis: axis.to_s, spacing: spacing } : { angle: angle })
      call("transform.array", params, options)
    end

    # Runs `tool` (:move, :rotate, :scale, :mirror, :array) with what the Measurements box
    # would hold, e.g. typed(:move, "0; 0; 50 mm"), typed(:rotate, "u 45"), typed(:array, "6; 360°").
    # A bare angle is in degrees, or in radians with `angle_unit: "rad"`.
    def typed(tool, text, angle_unit: nil, **options)
      call("transform.#{tool}", { text: text, angle_unit: angle_unit }.compact, options)
    end

    # Cut out (ROADMAP §3.15): takes what lies in the section slab out of the selected bodies
    # (both parts closed) or faces (both open; a selected edge or vertex counts for the faces
    # all of whose edges or corners are selected). Each body cut becomes a group of its name
    # holding the body and the slice "<body> slice"; `copy: true` keeps the body whole. Needs
    # the section in use; returns the slices in "copies" and selects them.
    def cut_out(**options) = call("transform.cut_out", {}, options)

    # Where the transform gizmo of the Modify tab sits: Hash with "origin" (the centre of the
    # selection), the axes "u", "w", "n" and the arrows' "size" (mm).
    def gizmo(**options) = call("transform.gizmo", {}, options)

    # Drags a handle of the transform gizmo (:u, :w, :n arrows; :tilt_u, :tilt_w, :turn_n rings)
    # along `path` ([x, y] pixels in `viewport`) with `tool` (:move, :rotate or :scale), as in
    # the window: arrows move (or scale), rings rotate. One undo step.
    def drag_gizmo(tool, handle, path, viewport: [800, 600], **options)
      call("transform.drag_gizmo", { tool: tool.to_s, handle: handle.to_s, path: path, viewport: viewport }, options)
    end

    private

    def call(method, params, options)
      frame = options[:frame]
      frame = frame.to_h { |k, v| [k.to_s, v] } if frame
      @client.call(method, params.merge(options.slice(:elements, :copy, :preview, :at_ms)).merge(frame: frame).compact)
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

    # Scale of 100 % (mm) given to new planes and tool frames.
    def pov_scale = info["pov_scale"]

    # Metre presets of the scale of 100 %: label (in the UI language, e.g. "0,1 m") → mm.
    def pov_scale_presets = @client.call("plane.scale_presets").to_h { [_1["label"], _1["mm"]] }

    # Sets the default scale of 100 %: mm as a number, or text in any unit ("1 m").
    def pov_scale=(value)
      @client.call("document.set_pov_scale", value.is_a?(String) ? { text: value } : { scale: Float(value) })
    end

    # @return [ToolFrame]
    def tool_frame = ToolFrame.new(@client)

    # MuJoCo settings as a Hash: "gravity" (m/s²), "timestep" (s), "meshdir" and "actuators"
    # (each with "name", "kind" ("motor", {"position" => {"kp" => …}} or
    # {"velocity" => {"kv" => …}}), "object", "joint", optional "gear" and "ctrlrange").
    def mjcf_model = @client.call("mjcf.model")

    # Replaces the MuJoCo settings (nil returns to the defaults).
    def mjcf_model=(model)
      @client.call("mjcf.set_model", { model: model })
    end

    # Exports the document as a MuJoCo model: `path` is the .xml file, the meshes are written
    # as binary STL into the model's "meshdir" next to it. Lengths become metres.
    # @return [Hash] "path", "meshes" (the files written) and "xml"
    def export_mjcf(path) = @client.call("mjcf.export", { path: File.expand_path(path) })

    # @return [Transform] Move, Rotate, Scale, Mirror and Array in the tool frame
    def transform = Transform.new(@client)

    # @return [Array<SectionPlane>]
    def section_planes = @client.call("section_plane.list").map { |s| SectionPlane.new(@client, s["id"]) }

    # Adds section planes through the whole model in one step: parallel to the active plane,
    # `depth` apart (mm or text; default: the section's depth) and in step with it. None of
    # them is switched on.
    # @return [Array<SectionPlane>] the new planes, from one end of the model to the other
    def slice_into_section_planes(depth: nil, name: nil)
      @client.call("section_plane.series", { depth: depth, name: name }.compact)
             .map { |s| SectionPlane.new(@client, s["id"]) }
    end

    # Adds a section plane through `origin` (default: the active plane's origin) with the vector
    # `pov` (default: the active plane's) and makes it the active one.
    # @return [SectionPlane]
    def add_section_plane(name: nil, origin: nil, pov: nil)
      id = @client.call("section_plane.add", { name: name, origin: origin, pov: pov }.compact)["id"]
      SectionPlane.new(@client, id)
    end

    # @return [SectionPlane, nil]
    def active_section_plane = section_planes.find(&:active?)

    # @return [Camera]
    def camera = Camera.new(@client)

    # @return [View]
    def view = View.new(@client)

    # @return [Library] the component library: bundled parts and the user's folders
    def library = Library.new(@client)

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

    # The open groups and instances, outermost first; empty when nothing is open
    # (ROADMAP §7 M3.12).
    # @return [Array<Element, Component>]
    def editing = @client.call("editing.get")["path"].map { |o| element(o) }

    # The breadcrumbs of the context bar, e.g. "Table › Leg" ("" when nothing is open).
    def breadcrumbs = @client.call("editing.get")["breadcrumbs"]

    # Closes the innermost open group or instance and selects it (Esc); with `all: true`
    # closes everything open and selects the outermost. Returns the closed element, or nil
    # when nothing was open.
    def close_editing(all: false)
      closed = @client.call("editing.close", { all: all })["closed"]
      closed && find(closed)
    end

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

    def create_selection_set(name, live: false, query: nil)
      SelectionSet.create(name, live: live, query: query, client: @client)
    end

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
