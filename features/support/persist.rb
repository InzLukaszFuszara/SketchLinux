# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# `@persist` (ROADMAP §6.1): after the scenario passes, the document is saved as `.skl`,
# reopened, and must have the same state hash. Reopening starts a new undo history, so for
# `@undoable @persist` scenarios `undoable.rb` runs this check after its own.
require "tmpdir"

module PersistHelpers
  def check_persistence!
    hash = doc.state_hash
    Dir.mktmpdir("sketchlinux-persist") do |dir|
      path = File.join(dir, "persist.skl")
      doc.save(path)
      SketchLinux.open(path)
      expect(doc.state_hash).to eq(hash), "@persist: the reopened file has a different state"
    end
  end
end
World(PersistHelpers)

After("@persist and not @undoable") do |scenario|
  check_persistence! if scenario.passed?
end
