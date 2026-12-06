# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Documents are saved as .skl files
  As a designer
  I want my work saved safely in an open, versioned format
  So that I can reopen it in any later version of SketchLinux

  Scenario: Saving and reopening gives the same document
    Given a box with 6 faces and no selection
    And the box is moved by 10 mm along X and then renamed "Crate"
    When I save the document and open it again
    Then the state hash should be the same as before saving
    And the timeline should list "move, rename"
    And the document title should be "table.skl" with no unsaved changes

  @i18n
  Scenario: A new document is untitled and tracks unsaved changes
    Given a new empty document
    Then the document should be untitled with no unsaved changes
    When I add a box of 10 mm
    Then the document should have unsaved changes

  @i18n
  Scenario: A file from a newer SketchLinux is refused
    Given a new empty document
    When I open the reference file "future.skl"
    Then I should see the message "The file was made with a newer version of SketchLinux. Update SketchLinux to open it."
    And the document should be untitled with no unsaved changes

  Scenario: The format version 0 reference file opens and migrates
    When I open the reference file "v0-table.skl"
    Then the document should hold a component "Leg" with 4 instances
    And the document units should be "cm"
    When I migrate the reference file "v0-table.skl" to a new file
    Then the migrated file should be at the current format version
    And the migrated file should open with the same state hash
