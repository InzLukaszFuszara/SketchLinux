# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The Modify tab changes the selection as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/transform_tools.feature,
  features/transform_gizmo.feature, features/tool_frame.feature, features/cut_out.feature,
  features/delete_selection.feature, features/section_transforms.feature, features/undo.feature,
  features/accessibility.feature): the same behaviour, clicked and typed in the window. Each
  scenario starts with the box selected and names the BDD scenario it was translated from.

  Where the box and its copies end up is seen (@visual); the inspector states the selection,
  the counts of vertices, edges and faces, and every message (@text).

  @visual
  Scenario: The gizmo sits at the centre of the selection
    Translated from features/transform_gizmo.feature: The gizmo sits at the centre of the selection
    Translated from features/section_transforms.feature: The transform gizmo sits in the middle of what lies in the section

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    Then the screen should show "the box highlighted as selected, with the transform gizmo in its middle"

  @visual @text
  Scenario: The tool buttons choose a tool
    Translated from features/accessibility.feature: The tool buttons of the Modify tab choose a tool without stopping the program

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Move button"
    Then the screen should show "the Move button pressed and the gizmo with arrows"
    When I click "the Scale button"
    Then the screen should show "the Scale button pressed instead of Move, and the window still working"

  @visual @text
  Scenario: A typed distance moves the box along N
    Translated from features/transform_tools.feature: Values typed in the Measurements box for each tool

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Move button"
    And I type "0; 0; 10 mm" into "the Measurements box"
    Then the screen should show "the box moved straight up by 10 mm, still one box with 8 vertices"

  @visual @text
  Scenario: Moving a copy keeps the original
    Translated from features/transform_tools.feature: Moving a copy keeps the original
    Translated from features/transform_gizmo.feature: Moving a copy with the gizmo keeps the original

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Copy button"
    And I click "the Move button"
    And I type "0; 0; 30 mm" into "the Measurements box"
    Then the screen should show "two boxes: the original where it was and a copy 30 mm above it"

  @visual @text
  Scenario: Mirroring across the plane of the tool frame
    Translated from features/transform_tools.feature: Mirroring without a copy

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Mirror button"
    Then the screen should show "the box mirrored to the other side of the tool frame's mirror plane, still one box"
    When I click "the Undo button"
    Then the screen should show "the box back where it was"

  @visual @text
  Scenario: An array of the box
    Translated from features/transform_tools.feature: A linear array along W

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Array button"
    Then the screen should show "five boxes in a row, 100 mm apart, as the Array button says (5; 100 mm)"

  @visual @text
  Scenario: Deleting the selected box, and undoing it
    Translated from features/delete_selection.feature: Objects and faces of other objects go in one undoable step
    Translated from features/undo.feature: Undo names what it undid, and redo brings it back

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Delete button"
    Then the screen should show "the box gone from the 3D view and Nothing selected"
    When I click "the Undo button"
    Then the screen should show "the box back"
    When I click "the Redo button"
    Then the screen should show "the box gone again"

  @text
  Scenario: Without the section there is nothing to cut out
    Translated from features/cut_out.feature: Without the section there is nothing to cut with
    Translated from features/cut_out.feature: Cut is on the Modify tab

    Given SketchLinux shows the sample "box" on the "modify" tab, selected
    When I click "the Cut out button"
    Then the screen should show "a message that there is nothing to cut with because the section is off, and the box unchanged with 8 vertices"

  @visual @text
  Scenario: Cutting out the slab of the selected box
    Translated from features/cut_out.feature: Cutting a selected object closes both the rest and the slice

    Given SketchLinux shows the sample "box" on the "modify" tab, selected, with the section mode "Cut"
    When I click "the Cut out button"
    Then the screen should show "the box cut into the rest and the slice inside the slab, both closed, and more vertices and faces than 8 and 6"

  @visual @text
  Scenario: Moving in the section moves only the slice
    Translated from features/section_transforms.feature: Moving in the section cuts the slice out of the box and moves it

    Given SketchLinux shows the sample "box" on the "modify" tab, selected, with the section mode "Highlight"
    When I click "the Move button"
    And I type "0; 0; 30 mm" into "the Measurements box"
    Then the screen should show "only the slice of the box inside the slab moved up, the rest of the box where it was"

