# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "base64"
require "digest"
require "fileutils"
require "open3"

module SketchLinux
  module Perception
    # The size an image is sent at. The model sees images whose long edge is at most
    # MAX_EDGE pixels and which cost at most MAX_TOKENS visual tokens (one per 28 x 28 tile);
    # a larger image is scaled down, so coordinates the model gives must be scaled back.
    module Scaling
      TILE = 28
      MAX_EDGE = 2576
      MAX_TOKENS = 4784

      module_function

      def tokens(width, height) = width.fdiv(TILE).ceil * height.fdiv(TILE).ceil

      # @return [Array(Integer, Integer)] the size the model will see the image at
      def resized_size(width, height)
        scale = [1.0, MAX_EDGE.fdiv([width, height].max)].min
        loop do
          w = [(width * scale).floor, 1].max
          h = [(height * scale).floor, 1].max
          return [w, h] if tokens(w, h) <= MAX_TOKENS

          scale *= 0.98
        end
      end
    end

    # A PNG screenshot of the program's window.
    class Screenshot
      attr_reader :png, :width, :height

      def initialize(png)
        @png = png.b
        @width, @height = Png.size(@png)
      end

      def digest = Digest::SHA256.hexdigest(png)

      def save(path)
        FileUtils.mkdir_p(File.dirname(path))
        File.binwrite(path, png)
        path
      end

      # The size the model sees this screenshot at.
      def model_size = Scaling.resized_size(width, height)

      def resized? = model_size != [width, height]

      # PNG bytes at the size the model sees. Scaling here (rather than on the server) keeps
      # the coordinates the model reports in a known frame.
      def model_png
        return png unless resized?

        out, err, status = Open3.capture3("convert", "png:-", "-resize", "#{model_size.join("x")}!", "png:-",
                                          stdin_data: png, binmode: true)
        raise Error, "could not scale the screenshot: #{err.strip}" unless status.success?

        out
      end

      # Turns a point the model gave on the model-sized image into window pixels.
      def from_model(x, y)
        mw, mh = model_size
        [(x * width.fdiv(mw)).round, (y * height.fdiv(mh)).round]
      end

      # An image content block for the Messages API.
      def to_content
        { type: "image", source: { type: "base64", media_type: "image/png", data: Base64.strict_encode64(model_png) } }
      end
    end

    # Takes screenshots of the window through a backend.
    class Screen
      attr_accessor :size

      # @param size [Array(Integer, Integer)] width and height of the window
      def initialize(backend, size:)
        @backend = backend
        @size = size
      end

      def capture = Screenshot.new(@backend.capture(0, 0, *size))
    end
  end
end
