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

    # Goes to a standard view; `progress` < 1 gives the animation state at that moment (slerp).
    def set_view(name, progress: 1.0)
      @client.call("camera.set_view", { view: name.to_s, progress: progress })
    end

    # Drags along pixel points `[[x, y], …]` in a viewport of `[width, height]`.
    def drag(path, viewport: [800, 600])
      @client.call("camera.drag", { path: path, viewport: viewport })
    end

    def orbit_step(horizontal:, degrees:)
      @client.call("camera.orbit_step", { horizontal: horizontal, degrees: degrees })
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

    def set_slab(height:, depth:)
      @client.call("view.set_section", { height: height, depth: depth })
    end

    # Style of elements in a region: "normal", "dimmed", "translucent", "highlighted" or "hidden".
    # @param region [:above, :inside, :below]
    def style_of(region) = @client.call("view.section_style", { region: region.to_s })

    # @return [Array<Hash>] polylines with "closed", "length", "points"
    def section_outline = @client.call("view.section_outline")

    # Renders the view without a window into a PNG file.
    def screenshot(path, width: 640, height: 400)
      @client.call("view.screenshot", { path: path, width: width, height: height })
    end
  end
end
