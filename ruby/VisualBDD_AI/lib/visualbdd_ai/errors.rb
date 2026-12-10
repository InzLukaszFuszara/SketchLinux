# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # Base class of the errors this gem raises.
  class Error < StandardError; end

  # A key that is not needed to type a value into the application's fields.
  class ForbiddenKey < Error; end

  # A step names a point that is neither "x, y" nor in the targets file.
  class UnknownTarget < Error; end

  # The review is missing, empty or not in the [INFO]/[WARNING]/[ERROR] format.
  class ReviewError < Error; end

  # Replay mode found no recorded answer for a request.
  class CacheMiss < Error; end
end
