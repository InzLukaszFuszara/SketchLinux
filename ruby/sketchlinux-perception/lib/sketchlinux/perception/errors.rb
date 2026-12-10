# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module SketchLinux
  module Perception
    # Base class of the errors this gem raises.
    class Error < StandardError; end

    # A key that is not needed to type a value into the program's fields.
    class ForbiddenKey < Error; end

    # The judge found no element that matches a description on the screenshot.
    class NotFound < Error; end

    # The model declined to answer, or answered something the gem could not read.
    class JudgeError < Error; end

    # Replay mode found no recorded answer for a request.
    class CacheMiss < Error; end
  end
end
