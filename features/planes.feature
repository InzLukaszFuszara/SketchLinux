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
