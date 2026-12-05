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

    # Opens a built-in sample object (`"vase"`, `"torus"`, `"cylinder"`) and frames it.
    def load_sample(name) = @client.call("scene.load_sample", { name: name })

    def undo = @client.call("document.undo")
    def redo = @client.call("document.redo")

    # Deterministic hash of the document state.
    def state_hash = @client.call("document.state_hash")
  end
end
