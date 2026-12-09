# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: One tool frame for every modelling tool
  As a designer
  I want every modelling tool to work in the same percent-offset frame
  So that I can move, turn and copy in any direction as precisely as I sketch

  Background:
    Given a box of 10 by 10 by 20 mm whose top face is tilted 45° rising towards +X

  @undoable
  Scenario: The frame follows the active plane by default
    When I set the sketch plane vector to 0 % X, 0 % Y, 50 % Z
    Then the tool frame source should be "plane"
    And the tool frame vector should be 0 % X, 0 % Y, 50 % Z

  @undoable @persist
  Scenario: A typed vector
    When I type "pov 0 0 100" in the Measurements box for the tool frame
    Then the tool frame source should be "typed"
    And the tool frame vector should be 0 % X, 0 % Y, 100 % Z

  @undoable
  Scenario Outline: Picked geometry gives the canonical vector
    When I pick the <element> as the tool frame source
    Then the tool frame source should be "picked"
    And the tool frame vector should be <x> % X, <y> % Y, <z> % Z
    And the tool frame scale should be 100 mm

    Examples:
      | element                  | x    | y    | z   |
      | tilted top face          | 0    | 0    | 100 |
      | front face               | -100 | -100 | 0   |
      | vertical edge at x = 0   | 0    | 0    | 0   |
      | three points of the slope | 0   | 0    | 100 |

  @undoable
  Scenario: Two picked points also set the scale
    When I pick the points (0, 0, 0) and (0, 0, 1000) as the tool frame source
    Then the tool frame vector should be 0 % X, 0 % Y, 0 % Z
    And the tool frame scale should be 1000 mm
    And the tool frame origin should be at (0, 0, 0)

  @undoable
  Scenario: The view direction
    Given the camera looks at the model from "Front"
    When I take the tool frame from the view
    Then the tool frame source should be "view"
    And the tool frame vector should be -100 % X, -100 % Y, 0 % Z

  @undoable
  Scenario: The world frame
    Given the tool frame vector is 0 % X, 0 % Y, 100 % Z with origin (5, 5, 5)
    When I take the world as the tool frame
    Then the tool frame vector should be 0 % X, 0 % Y, 0 % Z
    And the tool frame origin should be at (0, 0, 0)
    And the tool frame scale should be 100 mm

  @undoable @persist
  Scenario: A locked frame keeps its vector and scale across tool switches
    Given I pick the points (0, 0, 0) and (0, 0, 1000) as the tool frame source
    And the tool frame vector is 0 % X, 0 % Y, 50 % Z
    When I lock the tool frame
    And I switch from the move tool to the rotate tool and then to the scale tool
    Then the tool frame vector should be 0 % X, 0 % Y, 50 % Z
    And the tool frame scale should be 1000 mm
    And the tool frame should be locked

  @undoable
  Scenario: An unlocked frame returns to the active plane when the tool changes
    Given the tool frame vector is 0 % X, 0 % Y, 50 % Z
    When I switch from the move tool to the rotate tool
    Then the tool frame source should be "plane"
    And the tool frame vector should be 0 % X, 0 % Y, 0 % Z

  @undoable
  Scenario Outline: Typed frame coordinates place the origin
    Given the tool frame vector is <x> % X, <y> % Y, <z> % Z with origin (0, 0, 0)
    And the tool frame scale is 200 mm
    When I type "<typed>" in the Measurements box for the tool frame origin
    Then the tool frame origin should be at (<ox>, <oy>, <oz>)

    Examples:
      | x    | y    | z | typed          | ox  | oy  | oz |
      | 0    | 0    | 0 | 50 %; 0; 25 %  | 100 | 0   | 50 |
      | -100 | -100 | 0 | 10; 20 mm; 2 cm | 10 | -20 | 20 |

  @undoable
  Scenario: Typing the scale of 100 %
    When I type "100 % = 2 m" in the Measurements box for the tool frame
    Then the tool frame scale should be 2000 mm

  @undoable
  Scenario: Changing the scale of the plane's frame makes it a typed frame
    When I set the tool frame scale to "1 m"
    Then the tool frame source should be "typed"
    And the tool frame scale should be 1000 mm
    And the tool frame vector should be 0 % X, 0 % Y, 0 % Z

  @undoable
  Scenario: Locking a picked frame keeps what was picked
    Given I pick the front face as the tool frame source
    When I lock the tool frame
    Then the tool frame source should be "picked"
    And the tool frame vector should be -100 % X, -100 % Y, 0 % Z

  @undoable
  Scenario: The frame at the centre of the selection
    Given a box "Cube" of 20 mm at (100, 0, 0)
    When I select the box "Cube"
    And I take the selection as the tool frame source
    Then the tool frame source should be "selection"
    And the tool frame origin should be at (110, 10, 10)
    And the tool frame angles should be 0°, 0° and 0°

  Scenario: The selection source needs a selection
    When I clear the selection
    Then taking the selection as the tool frame source should fail with "Nothing selected"

  @undoable @persist
  Scenario: Typed angles turn the frame as a plane's
    When I turn the tool frame to 0°, 90° and 0°
    Then the tool frame source should be "typed"
    And the tool frame angles should be 0°, 90° and 0°
    And the tool frame normal should lie in the floor plan
