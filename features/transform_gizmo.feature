# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Transforming the selection with the gizmo
  As a designer
  I want to drag the gizmo of the Modify tab to move, turn and scale what I selected
  So that I can shape the model by hand, not only with typed values

  Background:
    Given a box "Block" of 10 mm at the origin, selected
    And the camera looks at the box from the Iso view

  Scenario: The gizmo sits at the centre of the selection
    Then the transform gizmo should be at (5, 5, 5)

  @undoable
  Scenario: Dragging the N arrow with Move moves the selection
    When I drag the N arrow of the transform gizmo by 10 mm with the move tool
    Then the corner of "Block" that was at (0, 0, 0) should be at (0, 0, 10)
    And the transform gizmo should be at (5, 5, 15)
    And the undo stack should have grown by 1 step

  @undoable
  Scenario: Dragging the ring about N with Rotate turns the selection about its centre
    When I drag the ring about N of the transform gizmo by 90° with the rotate tool
    Then the corner of "Block" that was at (0, 0, 0) should be at (10, 0, 0)
    And the transform gizmo should be at (5, 5, 5)

  @undoable
  Scenario: Dragging the U arrow with Scale scales along U about the centre
    When I drag the U arrow of the transform gizmo by half its length with the scale tool
    Then the corner of "Block" that was at (0, 0, 0) should be at (-2.5, 0, 0)
    And the corner of "Block" that was at (10, 10, 10) should be at (12.5, 10, 10)

  Scenario: Moving a copy with the gizmo keeps the original
    When I drag a copy along the W arrow of the transform gizmo by 30 mm with the move tool
    Then there should be 2 boxes
    And the corner of the copy that was at (0, 0, 0) should be at (0, 30, 0)
    And the copy should be selected instead of "Block"
