# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Cutting what lies in the section out of an object
  As a designer
  I want Cut out on the Modify tab to take what lies in the section out of an object as a child
  object of its own
  So that I can split a model into parts along its layers

  Background:
    Given the sketch plane at height 5 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And the selection scope is "in section"
    And a box "Block" of 10 mm at the origin, selected

  @undoable @persist
  Scenario: Cutting a selected object closes both the rest and the slice
    When I cut the selection out
    Then "Block" should be a group holding the bodies "Block" and "Block slice"
    And "Block" should be closed and keep only what lies below 3 mm and above 7 mm
    And the slice "Block slice" should be closed and reach from (0, 0, 3) to (10, 10, 7)
    And the slice "Block slice" should be selected instead of "Block"
    And the undo stack should have grown by 1 step

  @undoable
  Scenario: Cutting a copy keeps the object whole
    When I cut a copy of the selection out
    Then "Block" should be a group holding the bodies "Block" and "Block slice"
    And the body "Block" should be closed and reach from (0, 0, 0) to (10, 10, 10)
    And the slice "Block slice" should be closed and reach from (0, 0, 3) to (10, 10, 7)
    And the undo stack should have grown by 1 step

  Scenario Outline: Cutting selected faces leaves both parts open
    When I select <elements> of the side of "Block" at X 0
    And I cut the selection out
    Then "Block" should be a group holding the bodies "Block" and "Block slice"
    And the slice "Block slice" should be one open face from (0, 0, 3) to (0, 10, 7)
    And the body "Block" should be open where the slice was, with <faces> faces

    Examples:
      | elements        | faces |
      | the face        | 7     |
      | the 4 edges     | 7     |
      | the 4 corners   | 7     |

  Scenario: Cutting a copy of a face keeps the object closed
    When I select the face of the side of "Block" at X 0
    And I cut a copy of the selection out
    Then the slice "Block slice" should be one open face from (0, 0, 3) to (0, 10, 7)
    And the body "Block" should be closed and reach from (0, 0, 0) to (10, 10, 10)

  Scenario: Nothing to cut outside the section
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    Then cutting the selection out should fail with "Nothing selected reaches into the section"
    And there should be 1 box

  Scenario: Without the section there is nothing to cut with
    Given the section is turned off
    Then cutting the selection out should fail with "Turn on the section to cut out"
    And there should be 1 box

  Scenario: Cut is on the Modify tab
    When the main window opens on the "modify" tab
    Then there should be controls named "Cut out"
