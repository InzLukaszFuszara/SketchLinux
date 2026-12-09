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

  Scenario: A format version 0 file gets the default scale of 100 % of its unit
    When I open the reference file "v0-table.skl"
    Then the document units should be "cm"
    And the default scale of 100 % should be 1000 mm
    And the scale of 100 % of the active plane should be 1000 mm
    When I migrate the reference file "v0-table.skl" to a new file
    Then the migrated file should be at format version 5
    And the migrated file should open with the same state hash

  Scenario: The format version 1 reference file keeps its scales and its plane's place
    When I open the reference file "v1-roof.skl"
    Then the active sketch plane should be "Roof" with its origin at (0, 0, 3000)
    And the scale of 100 % of the active plane should be 2000 mm
    And the default scale of 100 % should be 1000 mm
    And the POV vector should be (-2000, 0, 2000) with length 2828.4271 mm
    And the active plane should be turned by 0° X, -45° Y, 0° Z
    And the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)

  Scenario: The format version 2 reference file keeps its turned plane
    When I open the reference file "v2-wall.skl"
    Then the active sketch plane should be "Wall" with its origin at (0, 0, 1000)
    And the active plane should be turned by 90° X, 0° Y, 30° Z
    And the plane axis u should be approximately (0.8660, 0.5, 0.0)
    And the active plane should be sized to the model

  Scenario: The format version 3 reference file keeps its plane's size
    When I open the reference file "v3-panel.skl"
    Then the active sketch plane should be "Panel" with its origin at (0, 0, 500)
    And the active plane should be 1200.0 mm wide and 800.0 mm high

  Scenario: A section plane of a format version 3 file gets the turn of its vector
    When I open the reference file "v3-cut.skl"
    Then the section plane "Lid cut" should pass through (0, 0, 250)
    And the section plane "Lid cut" should record the angles -45°, 0°, 0°, no size and the depth 50 mm

  Scenario: The format version 4 reference file keeps its series of section planes
    When I open the reference file "v4-slices.skl"
    Then there should be 5 section planes named "Slice 1" to "Slice 5"
    And the section plane "Slice 3" should pass through (300, 200, 150)
    And the section plane "Slice 3" should record the angles 90°, 0°, 0°, the size 800 mm × 500 mm and the depth 100 mm

  Scenario: The soft selection of a format version 4 file is dropped when it is opened
    When I open the reference file "v4-soft.skl"
    Then the timeline should list "add_body, set_plane_origin"
    And the active sketch plane should be "Floor plan" with its origin at (0, 0, 200)
    And there should be 1 box

  Scenario: The format version 5 reference file keeps the slice its section transform cut out
    When I open the reference file "v5-lift.skl"
    Then there should be 2 boxes
    And "Column" should be closed and keep only what lies below 450 mm and above 550 mm
    And the slice "Column slice" should be closed and reach from (500, 0, 450) to (700, 200, 550)
    And the timeline should list "add_body, set_plane_origin, set_section, set_section, transform"

  Scenario: The format version 5 reference file keeps what Cut out took out of the columns
    When I open the reference file "v5-cut-out.skl"
    Then "Column" should be a group holding the bodies "Column" and "Column slice"
    And "Column" should be closed and keep only what lies below 450 mm and above 550 mm
    And the slice "Column slice" should be closed and reach from (0, 0, 450) to (200, 200, 550)
    And "Wall" should be a group holding the bodies "Wall" and "Wall slice"
    And the slice "Wall slice" should be one open face from (500, 0, 450) to (500, 200, 550)
    And the timeline should list "add_body, add_body, set_plane_origin, set_section, set_section, cut_out, cut_out"
