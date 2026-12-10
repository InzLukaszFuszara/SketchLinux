# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: LGPL-3.0-or-later
module VisualBDD_AI
  # A line diff of two text snapshots by their longest common subsequence, so that a changed
  # line is shown even when the same text appears elsewhere in the window.
  module Diff
    module_function

    # @return [Array<Array(String, String)>] ["-", line], ["+", line] and [" ", line] in order
    def edits(old, new)
      lengths = common_lengths(old, new)
      out = []
      i = j = 0
      while i < old.size || j < new.size
        op = next_op(old, new, i, j, lengths)
        out << [op, op == "+" ? new[j] : old[i]]
        i += 1 unless op == "+"
        j += 1 unless op == "-"
      end
      out
    end

    def next_op(old, new, i, j, lengths)
      return "+" if i == old.size
      return "-" if j == new.size
      return " " if old[i] == new[j]

      lengths[i][j + 1] > lengths[i + 1][j] ? "+" : "-"
    end

    # lengths[i][j]: the length of the longest common subsequence of old[i..] and new[j..].
    def common_lengths(old, new)
      lengths = Array.new(old.size + 1) { Array.new(new.size + 1, 0) }
      (old.size - 1).downto(0) do |i|
        (new.size - 1).downto(0) do |j|
          lengths[i][j] = old[i] == new[j] ? lengths[i + 1][j + 1] + 1 : [lengths[i + 1][j], lengths[i][j + 1]].max
        end
      end
      lengths
    end

    # The changed lines, each run after the unchanged line before it.
    def hunks(edits)
      shown = -1
      edits.each_with_index.flat_map do |(op, line), k|
        next [] if op == " "

        lines = context(edits, k - 1, shown)
        shown = k
        lines << "#{op} #{line}"
      end
    end

    # The unchanged line before a change, after "…" when lines were left out since the last one.
    def context(edits, at, shown)
      return [] unless at > shown && edits[at][0] == " "

      [*("  …" if shown >= 0 && at > shown + 1), "  #{edits[at][1]}"]
    end
  end
end
