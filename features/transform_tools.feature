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

  Scenario Outline: A typed angle is in the chosen angle unit unless it carries its own
    When I type "<text>" in the Measurements box with the rotate tool in <unit>
    Then the corner of "Block" that was at (10, 0, 0) should be at (5, 7.0711, -5)

    Examples:
      | text       | unit    |
      | 90         | degrees |
      | 1,5707963 rad | degrees |
      | 1,5707963  | radians |
      | 90°        | radians |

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

  @undoable
  Scenario: A dragged angle snaps to whole steps
    When I drag a rotation of the selection by 88° about N, snapping to 15°
    Then the corner of "Block" that was at (10, 0, 0) should be at (5, 7.0711, -5)

  @undoable
  Scenario Outline: Values typed in the Measurements box for each tool
    Given the tool frame scale is 200 mm
    When I type "<text>" in the Measurements box with the <tool> tool
    Then the corner of "Block" that was at (<from>) should be at (<to>)
    And there should be <boxes> box(es)

    Examples:
      | tool   | text          | from     | to                    | boxes |
      | move   | 0; 0; 10 mm   | 0, 0, 0  | -7.0711, 0, 7.0711    | 1     |
      | move   | 5 %           | 0, 0, 0  | -7.0711, 0, 7.0711    | 1     |
      | move   | V             | 0, 0, 0  | -200, 0, 200          | 1     |
      | rotate | 90            | 10, 0, 0 | 5, 7.0711, -5         | 1     |
      | rotate | w -90°        | 0, 0, 0  | 0, 0, 0               | 1     |
      | scale  | 2; 1; 1       | 10, 10, 10 | 20, 10, 20          | 1     |
      | scale  | 0,5           | 10, 10, 10 | 5, 5, 5             | 1     |
      | mirror |               | 10, 0, 0 | 0, 0, 10              | 1     |
      | array  | w 3; 20 mm    | 0, 0, 0  | 0, 0, 0               | 3     |
      | array  | 4; 360°       | 0, 0, 0  | 0, 0, 0               | 4     |

  Scenario Outline: A typed value that does not fit the tool is refused
    When I type "<text>" in the Measurements box with the <tool> tool, it should fail with "<message>"

    Examples:
      | tool   | text    | message                                                                     |
      | move   | 1; 2    | Enter a move as u; w; n, e.g. 0; 0; 50 mm, or V for the frame's vector      |
      | rotate | x 45    | Enter an angle, e.g. 90° or 1.57 rad, or an axis and an angle, e.g. u 45 |
      | scale  | 0       | A scale factor cannot be zero                                               |
      | array  | 1; 5 mm | An array needs at least two items                                           |
      | array  | 5       | Enter an array as count; spacing, e.g. 5; 20 mm, or count; angle, e.g. 6; 360° |
