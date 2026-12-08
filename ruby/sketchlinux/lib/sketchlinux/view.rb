# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  # The 3D view's camera: unit-quaternion orientation `[w, x, y, z]` (ROADMAP §3.14).
  class Camera
    def initialize(client)
      @client = client
    end

    # @return [Hash] orientation, pivot, distance, mode, right/up/back axes
    def state = @client.call("camera.state")
    def orientation = state["orientation"]
    def up = state["up"]
    def right = state["right"]
    def back = state["back"]

    # :trackball or :turntable
    def mode=(mode)
      @client.call("camera.set_mode", { mode: mode.to_s })
    end

    # Goes to one of the 26 views of the navigation cube ([MATH-14.6]): a face ("Top"), an edge
    # ("Top Front") or a corner ("Top Front Right", "Iso"), in any word order. `progress` < 1
    # gives the animation state at that moment (slerp). The result has `transition_ms`, the
    # length of the animation (0 with reduced motion).
    def set_view(name, progress: 1.0)
      @client.call("camera.set_view", { view: name.to_s, progress: progress })
    end

    # Looks straight at a plane (the active one by default) from the side the camera is on: in
    # front of the plane the back axis becomes the plane normal and U points right; behind it,
    # the camera stays behind (back axis = −normal, U to the left). W points up and the plane's
    # origin is centred ([MATH-14.9]). The result
    # has `transition_ms`, as for #set_view.
    def look_at_plane(plane = nil, progress: 1.0)
      params = { progress: progress }
      params[:plane] = plane.is_a?(Plane) ? plane.id : plane if plane
      @client.call("camera.look_at_plane", params)
    end

    # @return [Array<Hash>] the 26 views with "name" and "direction" ([x, y, z] in −1, 0, 1)
    def cube_views = @client.call("camera.cube_views")

    # Drags along pixel points `[[x, y], …]` in a viewport of `[width, height]`.
    # `about: :cursor` orbits about the surface point under the press point ([MATH-14.7]); the
    # result's "orbit_centre" is that point (nil over the background, which orbits the pivot).
    def drag(path, viewport: [800, 600], about: :pivot)
      @client.call("camera.drag", { path: path, viewport: viewport, about: about.to_s })
    end

    # Zooms by `factor` (> 1 closer) towards pixel `at` ([MATH-14.5]).
    def zoom(factor, at: nil, viewport: [800, 600])
      params = { factor: factor, viewport: viewport }
      params[:at] = at if at
      @client.call("camera.zoom", params)
    end

    # Pixel position `[x, y]` of a world point.
    def project(point, viewport: [800, 600]) = @client.call("camera.project", { point: point, viewport: viewport })

    def orbit_step(horizontal:, degrees:)
      @client.call("camera.orbit_step", { horizontal: horizontal, degrees: degrees })
    end
  end

  # Metric and US customary lengths (ROADMAP §3.16); model space is millimetres.
  module Units
    module_function

    # Parses e.g. "2,5 cm", "3' 6\"" or "1 1/2 in"; bare numbers use `unit` (default: the
    # document's units). "50 %" is a percent length of `scale` (mm; default: the active
    # plane's scale of 100 %). Returns millimetres.
    def parse(text, unit: nil, scale: nil)
      SketchLinux.client.call("units.parse", { text: text, unit: unit, scale: scale }.compact)
    end

    # Formats millimetres in `unit` ("mm", "cm", "m", "in", "ft"); locale "pl" uses a decimal comma.
    def format(mm, unit: "mm", decimals: 2, locale: nil)
      params = { mm: mm, unit: unit, decimals: decimals }
      params[:locale] = locale if locale
      SketchLinux.client.call("units.format", params)
    end
  end

  # Section display and screenshots of the 3D view (ROADMAP §3.15).
  class View
    MODES = %w[off highlight x-ray cut slab].freeze

    def initialize(client)
      @client = client
    end

    def section_mode=(mode)
      @client.call("view.set_section", { mode: mode.to_s })
    end

    # Places the slab; every argument is optional. Lengths are mm or text ("4 mm", "50 %").
    # `pov:` (a {Pov} or [x, y, z]) or `text:` ("-100; -100; 0") turns the slab about its
    # reference point; `follow_view: true` turns it to face the camera.
    def set_slab(height: nil, depth: nil, origin: nil, pov: nil, text: nil, mode: nil, isolate: nil,
                 follow_view: nil)
      pov = pov.to_a if pov
      @client.call("view.set_section", { height: height, depth: depth, origin: origin, pov: pov, text: text,
                                         placement: mode&.to_s, isolate: isolate,
                                         follow_view: follow_view }.compact)
    end

    # The section slab of the view (ROADMAP §3.4, §7 M3.5).
    def slab = SectionSlab.new(@client)

    # Style of elements in a region: "normal", "dimmed", "translucent", "highlighted" or "hidden".
    # @param region [:above, :inside, :below]
    def style_of(region) = @client.call("view.section_style", { region: region.to_s })

    # @return [Array<Hash>] polylines with "closed", "length", "points"
    def section_outline = @client.call("view.section_outline")

    # Total length of the section outline from the GPU compute shader the view draws with and
    # from the CPU reference: Hash with "gpu", "cpu" (mm) and "segments".
    def section_outline_length = @client.call("view.section_outline_length")

    # Look of the view: `theme` :light or :dark, `horizon` true/false, `reduced_motion` true/false
    # (view changes jump instead of animating), `plane_grid` (the grid of the active plane) and
    # `gizmo` (the plane gizmo) true/false. Returns the current style with "background".
    # `heat_map` shows or hides the soft selection's heat map and radius rings.
    def style(theme: nil, horizon: nil, reduced_motion: nil, plane_grid: nil, gizmo: nil, heat_map: nil)
      params = { theme: theme&.to_s, horizon: horizon, reduced_motion: reduced_motion,
                 plane_grid: plane_grid, gizmo: gizmo, heat_map: heat_map }.compact
      @client.call("view.set_style", params)
    end

    # The element under pixel `at` (GPU picking): Hash with "kind" ("vertex", "edge", "face"),
    # "element" (its stable reference, see {Ref}), "object" (the top-level object id) and
    # "point" (the surface point in mm), or nil over the background.
    def pick(at, viewport: [800, 600], radius: 6)
      @client.call("view.pick", { at: at, viewport: viewport, radius: radius })
    end

    # Replaces the selection with `elements` (references, see {Ref}); without arguments returns
    # the selected references.
    def select(elements = nil)
      @client.call("view.select", elements ? { elements: elements } : {})
    end

    def selection = select

    # Switches the active tool (:select, :pen, :move, :orbit); the selection is kept.
    def tool=(tool)
      @client.call("view.set_tool", { tool: tool.to_s })
    end

    # Previews a move of the selection without applying it: `along` is :u, :w or :n of the
    # soft selection's frame (the tool frame's without one) or a direction [x, y, z];
    # `distance` is mm or a text such as "5 mm" or "10 %". Returns {#see_through}.
    def preview_move(along:, distance: 1.0)
      along = along.to_s if along.is_a?(Symbol)
      @client.call("view.preview_move", { along: along, distance: distance })
    end

    # Ends a move preview.
    def cancel_preview = @client.call("view.preview_move", {})

    # What the see-through pass draws on top of the outer surfaces (ROADMAP §3.15): Hash with
    # "selected" (selection inside the slab), "elsewhere" (selected outside it), "affected"
    # (points a tool works on, with "weight" and "moved"), "ghosts" (earlier slab positions)
    # and "preview" (the previewed move or nil). Marks have "element", "point" and "inside".
    def see_through = @client.call("view.see_through")

    # Renders the view without a window into a PNG file.
    def screenshot(path, width: 640, height: 400)
      @client.call("view.screenshot", { path: path, width: width, height: height })
    end
  end

  # The section slab: a layer of space of given depth, oriented by a POV, that picks the
  # elements inside it (ROADMAP §3.4). Every change is one step of undo and is saved with the
  # document.
  class SectionSlab
    def initialize(client)
      @client = client
    end

    def state = @client.call("view.slab")

    # The point the slab's plane passes through before the height offset ([x, y, z] mm).
    def origin = state["origin"]

    def origin=(xyz)
      @client.call("view.set_section", { origin: xyz })
    end

    # Offset of the slab's plane from #origin along its normal (mm).
    def height = state["height"]

    def height=(value)
      @client.call("view.set_section", { height: value })
    end

    # The point on the slab's plane (#origin + #height · #normal) and the unit normal.
    def reference = state["reference"]
    def normal = state["normal"]

    # The plane vector as a {Pov}; setting it turns the slab about #reference.
    def pov = Pov.new(*state["pov"])

    def pov=(value)
      params = value.is_a?(String) ? { text: value } : { pov: value.to_a }
      @client.call("view.set_section", params)
    end

    def depth = state["depth"]

    def depth=(value)
      @client.call("view.set_section", { depth: value })
    end

    # :centred (−D/2 … D/2 about the plane) or :in_front (0 … D).
    def mode = state["placement"].to_sym

    def mode=(value)
      @client.call("view.set_section", { placement: value.to_s })
    end

    # Isolate: draw only what is inside the slab.
    def isolate? = state["isolate"]

    def isolate=(on)
      @client.call("view.set_section", { isolate: on })
    end

    # Turns the slab to face the camera.
    def follow_view = @client.call("view.set_section", { follow_view: true })

    # Steps the slab through the model by its depth (`steps` may be negative).
    def slice_through(steps = 1) = @client.call("view.slice_through", { steps: steps })

    # Picks everything inside the slab with the selection filter: all vertices inside (window)
    # or any (`crossing: true`). Without an operator the slab adds to the selection.
    def select(operator: nil, crossing: false)
      @client.call("selection.slab", { operator: operator&.to_s, crossing: crossing }.compact)
    end
  end
end
