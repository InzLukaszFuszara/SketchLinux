# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # Reads the size of a PNG image from its IHDR chunk, without an image library.
    module Png
      SIGNATURE = "\x89PNG\r\n\x1A\n".b.freeze

      module_function

      # @param bytes [String] the PNG file
      # @return [Array(Integer, Integer)] width and height in pixels
      def size(bytes)
        bytes = bytes.b
        raise Error, "not a PNG image" unless bytes.start_with?(SIGNATURE) && bytes[12, 4] == "IHDR"

        bytes[16, 8].unpack("NN")
      end
    end
  end
end
