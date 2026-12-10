# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "yaml"

module VisualBDD_AI
  # Named points of the window, so that steps can say "the Modify tab" instead of pixels. The
  # file maps a name to window pixels, for the window size and start-up state the scenarios use:
  #
  #   the Modify tab: [986, 68]
  #   the middle of the 3D view: [550, 490]
  #
  # A step may also give the pixels themselves: "640, 400".
  class Targets
    POINT = /\A\s*(-?\d+)\s*,\s*(-?\d+)\s*\z/

    def self.load(path) = new(YAML.safe_load_file(path) || {})

    def initialize(points = {})
      @points = points.to_h do |name, point|
        unless point.is_a?(Array) && point.size == 2 && point.all?(Integer)
          raise Error, "target #{name.inspect} must be [x, y] in whole pixels, not #{point.inspect}"
        end

        [key(name), point.freeze]
      end
    end

    # @return [Array(Integer, Integer)]
    def resolve(name)
      if (m = POINT.match(name))
        return [m[1].to_i, m[2].to_i]
      end

      @points.fetch(key(name)) do
        raise UnknownTarget, "no target named #{name.inspect}; give \"x, y\" or add it to the targets " \
                             "file (known: #{@points.keys.join("; ")})"
      end
    end

    def names = @points.keys

    private

    def key(name) = name.to_s.strip.downcase.squeeze(" ")
  end
end
