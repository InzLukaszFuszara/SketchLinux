# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3 @core
Feature: Sketch planes from percent-offset vectors
  As a designer
  I want to tilt the floor plan by typing percentage offsets
  So that I can sketch on any plane precisely

  Scenario: The default plane is the floor plan
    Given a new empty document
    Then the active sketch plane vector should be 0 % X, 0 % Y, 0 % Z
    And the sketch plane normal should be approximately (0.0, 0.0, 1.0)
    And the plane axes u and w should be the world X and Y axes

  @undoable
  Scenario: Tilting the floor plan by 100 % Z
    Given a new empty document
    When I set the sketch plane vector to 0 % X, 0 % Y, 100 % Z
    Then the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)
    And the vector readout should show a tilt of 45° rising towards +X

  @undoable
  Scenario: Reaching the Front plane
    Given a new empty document
    When I set the sketch plane vector to -100 % X, -100 % Y, 0 % Z
    Then the sketch plane normal should be approximately (0.0, -1.0, 0.0)
    And the plane axis w should point up along +Z

  @i18n
  Scenario: Rejecting a degenerate vector
    Given a new empty document
    When I set the sketch plane vector to -100 % X, 0 % Y, 0 % Z
    Then the sketch plane should be unchanged
    And I should see the message "The vector has zero length"

  Scenario Outline: Typing the vector with the keyboard
    Given a new empty document
    When I type "<text>" as the plane vector
    Then the sketch plane normal should be approximately <normal>

    Examples:
      | text            | normal                    |
      | 0; 0; 100       | (-0.7071, 0.0, 0.7071)    |
      | 0 %, 0 %, 100 % | (-0.7071, 0.0, 0.7071)    |
      | x=0 y=0 z=100   | (-0.7071, 0.0, 0.7071)    |
      | -100; -100; 0   | (0.0, -1.0, 0.0)          |
      | 12,5; 0; 0      | (0.0, 0.0, 1.0)           |

  @i18n
  Scenario: An incomplete typed vector is refused
    Given a new empty document
    When I type "0; 100" as the plane vector
    Then the sketch plane should be unchanged
    And I should see the message "Enter three percentages, e.g. 0; 0; 100"

  @undoable @persist
  Scenario: Adding a named plane and making it active
    Given a new empty document
    When I add a plane "Roof" with vector 0 % X, 0 % Y, 100 % Z at (0, 0, 3000)
    And I make the plane "Roof" active
    Then the active sketch plane should be "Roof" with its origin at (0, 0, 3000)
    And the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)
    And the document should have 2 sketch planes

  @undoable @persist
  Scenario: Deleting the active plane returns to the floor plan
    Given a new empty document
    And a plane "Wall" with vector -100 % X, -100 % Y, 0 % Z
    And the plane "Wall" is active
    When I delete the plane "Wall"
    Then the active sketch plane should be "Floor plan" with its origin at (0, 0, 0)
    And the document should have 1 sketch plane

  @i18n
  Scenario: The floor plan cannot be deleted
    Given a new empty document
    When I delete the plane "Floor plan"
    Then the sketch plane should be unchanged
    And I should see the message "The floor plan cannot be deleted"

  @undoable @persist
  Scenario: Renaming a plane
    Given a new empty document
    And a plane "Wall" with vector -100 % X, -100 % Y, 0 % Z
    When I rename the plane "Wall" to "North wall"
    Then the document should have a plane "North wall"

  @undoable @persist
  Scenario: Dragging the origin of a plane makes one undo step
    Given a new empty document
    When I drag the origin of the plane "Floor plan" up to 100 mm in 20 steps
    Then the active sketch plane should be "Floor plan" with its origin at (0, 0, 100)
    And the undo history should list "Move plane origin"

  Scenario: A typed vector can be checked before it is used
    Given a new empty document
    When I parse "0; 0; 100" as a vector
    Then the parsed vector should be 0 % X, 0 % Y, 100 % Z
    And the parsed vector should tilt the plane by 45° rising towards +X
    And the sketch plane should be unchanged
