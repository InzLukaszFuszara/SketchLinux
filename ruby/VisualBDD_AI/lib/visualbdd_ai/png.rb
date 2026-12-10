# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Reads the size of a PNG image from its IHDR chunk, without an image library.
  module Png
    SIGNATURE = "\x89PNG\r\n\x1A\n".b.freeze

    module_function

    # @return [Array(Integer, Integer)] width and height in pixels
    def size(bytes)
      bytes = bytes.b
      raise Error, "not a PNG image" unless bytes.start_with?(SIGNATURE) && bytes[12, 4] == "IHDR"

      bytes[16, 8].unpack("NN")
    end
  end

  # The size an image is sent to the Claude API at. The model sees images whose long edge is at
  # most MAX_EDGE pixels (MANY_IMAGES_EDGE when a request has more than MANY_IMAGES of them) and
  # which cost at most MAX_TOKENS visual tokens, one per 28 x 28 tile.
  module Scaling
    TILE = 28
    MAX_EDGE = 2576
    MAX_TOKENS = 4784
    MANY_IMAGES = 20
    MANY_IMAGES_EDGE = 2000

    module_function

    def tokens(width, height) = width.fdiv(TILE).ceil * height.fdiv(TILE).ceil

    # @param images [Integer] how many images the request carries
    # @return [Array(Integer, Integer)]
    def resized_size(width, height, images: 1)
      edge = images > MANY_IMAGES ? MANY_IMAGES_EDGE : MAX_EDGE
      scale = [1.0, edge.fdiv([width, height].max)].min
      loop do
        w = [(width * scale).floor, 1].max
        h = [(height * scale).floor, 1].max
        return [w, h] if tokens(w, h) <= MAX_TOKENS

        scale *= 0.98
      end
    end
  end
end
