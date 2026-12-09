# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Transforms in the section cut the slice out of the model
  As a designer
  I want Move, Rotate, Scale and Mirror in the section scope to cut what lies in the section
  out of the objects and change only that slice
  So that I can reshape a model layer by layer without dragging whole objects

  Background:
    Given the sketch plane at height 5 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And the selection scope is "in section"
    And a box "Block" of 10 mm at the origin, selected

  @undoable @persist
  Scenario: Moving in the section cuts the slice out of the box and moves it
    When I move the selection along U by 20 mm
    Then there should be 2 boxes
    And "Block" should be closed and keep only what lies below 3 mm and above 7 mm
    And the slice "Block slice" should be closed and reach from (20, 0, 3) to (30, 10, 7)
    And the slice "Block slice" should be selected instead of "Block"
    And the undo stack should have grown by 1 step

  Scenario: Dragging the gizmo in the section cuts once and moves the slice
    When I drag the N arrow of the transform gizmo by 10 mm with the move tool
    Then there should be 2 boxes
    And the slice "Block slice" should be closed and reach from (0, 0, 13) to (10, 10, 17)
    And the undo stack should have grown by 1 step

  Scenario: Rotating in the section turns only the slice
    When I rotate the selection by 90° about U
    Then the slice "Block slice" should be closed and reach from (0, -2, 5) to (10, 2, 15)
    And "Block" should be closed and keep only what lies below 3 mm and above 7 mm

  Scenario: A box wholly in the section moves whole
    Given the section depth is 30 mm
    When I move the selection along U by 20 mm
    Then there should be 1 box
    And the corner of "Block" that was at (0, 0, 0) should be at (20, 0, 0)

  Scenario: Nothing selected in the section cannot be moved in the section scope
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    Then moving "Block" along U by 20 mm should fail with "Nothing selected reaches into the section"
    And there should be 1 box

  Scenario: In the free scope the whole box moves as before
    When I choose the selection scope "free"
    And I move the selection along U by 20 mm
    Then there should be 1 box
    And the corner of "Block" that was at (0, 0, 10) should be at (20, 0, 10)

  @undoable
  Scenario: Moving a copy in the section keeps the box whole and moves a copy of the slice
    When I move a copy of the selection along U by 20 mm
    Then there should be 2 boxes
    And the corner of "Block" that was at (0, 0, 10) should be at (0, 0, 10)
    And the slice "Block slice" should be closed and reach from (20, 0, 3) to (30, 10, 7)
    And the undo stack should have grown by 1 step

  Scenario: The transform gizmo sits in the middle of what lies in the section
    Then the transform gizmo should be at (5, 5, 5)
    When I move the selection along U by 20 mm
    Then the transform gizmo should be at (25, 5, 5)

  Scenario: Without a selection there is no transform gizmo
    When I clear the selection
    Then there should be no transform gizmo
