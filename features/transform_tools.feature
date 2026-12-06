# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Move, Rotate, Scale, Mirror and Array in the tool frame
  As a designer
  I want the transform tools to work along and about the axes of the tool frame
  So that I can move, turn and copy parts in any direction with typed values

  Background:
    Given a box "Block" of 10 mm at the origin, selected
    And the tool frame vector is 0 % X, 0 % Y, 100 % Z with origin (0, 0, 0)

  @undoable @persist
  Scenario: Moving along N of a tilted frame
    When I move the selection along N by 10 mm
    Then the corner of "Block" that was at (0, 0, 0) should be at (-7.0711, 0, 7.0711)
    And "Block" should still be selected
    And the timeline should end with a "transform" feature labelled "Move"

  @undoable
  Scenario: Moving by the POV vector with a scale of 1 m
    Given the tool frame scale is 1000 mm
    When I move the selection by the POV vector of the tool frame
    Then the corner of "Block" that was at (0, 0, 0) should be at (-1000, 0, 1000)

  @undoable
  Scenario: Moving by typed frame coordinates in percent
    Given the tool frame scale is 200 mm
    When I move the selection by "0; 10 %; 5 mm"
    Then the corner of "Block" that was at (0, 0, 0) should be at (-3.5355, 20, 3.5355)

  @undoable @persist
  Scenario: Moving a copy keeps the original
    When I move a copy of the selection along W by 30 mm
    Then there should be 2 boxes
    And the copy should be a new object with a new id
    And the copy should be selected instead of "Block"
    And the corner of the copy that was at (0, 0, 0) should be at (0, 30, 0)
    And the corner of "Block" that was at (0, 0, 0) should be at (0, 0, 0)

  @undoable
  Scenario: Rotating about N through the frame's origin
    When I rotate the selection by 90° about N
    Then the corner of "Block" that was at (10, 0, 0) should be at (5, 7.0711, -5)
    And the corner of "Block" that was at (0, 0, 0) should be at (0, 0, 0)

  @undoable
  Scenario: A rotation dragged in steps is one undo step
    When I drag a rotation of the selection about U through 30°, 60° and 90°
    Then the undo stack should have grown by 1 step
    And the corner of "Block" that was at (0, 10, 0) should be at (-7.0711, 0, 7.0711)

  @undoable
  Scenario: Scaling in the frame without scaling the world axes
    When I scale the selection by 2 along U, 1 along W and 1 along N
    Then the corner of "Block" that was at (10, 10, 10) should be at (20, 10, 20)
    And the corner of "Block" that was at (0, 0, 0) should be at (0, 0, 0)

  @undoable @persist
  Scenario: Mirroring across the U–W plane and keeping the original
    When I mirror a copy of the selection
    Then there should be 2 boxes
    And the corner of the copy that was at (10, 0, 0) should be at (0, 0, 10)
    And the corner of "Block" that was at (10, 0, 0) should be at (10, 0, 0)
    And the faces of the copy should face outwards

  @undoable
  Scenario: Mirroring without a copy
    When I mirror the selection
    Then there should be 1 box
    And the corner of "Block" that was at (10, 0, 0) should be at (0, 0, 10)

  @undoable @persist
  Scenario: A linear array along W
    When I make a linear array of 3 along W, 20 mm apart
    Then there should be 3 boxes
    And the copies should start at (0, 20, 0) and (0, 40, 0)
    And all 3 boxes should be selected

  @undoable
  Scenario: A circular array about N
    Given the tool frame vector is 0 % X, 0 % Y, 0 % Z with origin (-20, 0, 0)
    When I make a circular array of 4 over 360°
    Then there should be 4 boxes
    And the copies should start at (-20, 20, 0), (-40, 0, 0) and (-20, -20, 0)

  Scenario: Copies need whole objects
    When I select the top face of "Block"
    Then moving a copy of the selection should fail with "Only whole objects can be copied"

  Scenario: A rotation is previewed in the see-through pass without changing the model
    When I preview a rotation of the selection by 90° about N
    Then the corner of "Block" at (10, 0, 0) should be previewed at (5, 7.0711, -5)
    And the model should be unchanged by the preview
