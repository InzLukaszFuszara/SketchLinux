# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
require "base64"
require "fileutils"
require "open3"

module VisualBDD_AI
  # A PNG screenshot of the window.
  class Screenshot
    attr_reader :png, :width, :height

    def self.load(path) = new(File.binread(path))

    def initialize(png)
      @png = png.b
      @width, @height = Png.size(@png)
    end

    def save(path)
      FileUtils.mkdir_p(File.dirname(path))
      File.binwrite(path, png)
      path
    end

    # PNG bytes no larger than the Claude API accepts for a request with `images` images
    # (scaled with ImageMagick's convert when needed).
    def api_png(images: 1)
      size = Scaling.resized_size(width, height, images: images)
      return png if size == [width, height]

      out, err, status = Open3.capture3("convert", "png:-", "-resize", "#{size.join("x")}!", "png:-",
                                        stdin_data: png, binmode: true)
      raise Error, "could not scale the screenshot: #{err.strip}" unless status.success?

      out
    end

    # An image content block for the Messages API.
    def to_content(images: 1)
      data = Base64.strict_encode64(api_png(images: images))
      { type: "image", source: { type: "base64", media_type: "image/png", data: data } }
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
