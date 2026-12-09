# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3 @core
Feature: Sketch planes placed in percent and turned by angles
  As a designer
  I want to place a sketch plane by percentages of the scale of 100 % and turn it by angles
  So that I can sketch on any plane precisely

  Scenario: The default plane is the floor plan
    Given a new empty document
    Then the active sketch plane vector should be 0 % X, 0 % Y, 0 % Z
    And the active plane should be turned by 0° X, 0° Y, 0° Z
    And the sketch plane normal should be approximately (0.0, 0.0, 1.0)
    And the plane axes u and w should be the world X and Y axes

  # Position in percent of the scale of 100 % and angles about the world axes ([MATH-2.9])

  @undoable
  Scenario Outline: The origin is placed in percent of the scale of 100 %
    Given a new empty document
    And the scale of 100 % of the active plane is "<scale>"
    When I place the plane origin at <x> % X, <y> % Y, <z> % Z
    Then the active sketch plane should be "Floor plan" with its origin at <origin>
    And the sketch plane normal should be approximately (0.0, 0.0, 1.0)

    Examples:
      | scale  | x  | y   | z   | origin         |
      | 100 mm | 0  | 0   | 100 | (0, 0, 100)    |
      | 100 mm | 0  | 100 | 100 | (0, 100, 100)  |
      | 2 m    | 50 | 0   | 25  | (1000, 0, 500) |

  @undoable
  Scenario Outline: The plane turns about its origin by angles about the world axes
    Given a new empty document
    And the plane origin is at 0 % X, 0 % Y, 100 % Z
    When I turn the plane by <x>° X, <y>° Y, <z>° Z
    Then the sketch plane normal should be approximately <normal>
    And the plane axis u should be approximately <u>
    And the active sketch plane should be "Floor plan" with its origin at (0, 0, 100)

    Examples:
      | x  | y   | z  | normal                 | u                     |
      | 90 | 0   | 0  | (0.0, -1.0, 0.0)       | (1.0, 0.0, 0.0)       |
      | 90 | 0   | 90 | (1.0, 0.0, 0.0)        | (0.0, 1.0, 0.0)       |
      | 0  | -45 | 0  | (-0.7071, 0.0, 0.7071) | (0.7071, 0.0, 0.7071) |
      | 0  | 0   | 30 | (0.0, 0.0, 1.0)        | (0.8660, 0.5, 0.0)    |

  Scenario: Turning by -45° about Y gives the 45° slope of the vector 0; 0; 100
    Given a new empty document
    When I turn the plane by 0° X, -45° Y, 0° Z
    Then the vector readout should show a tilt of 45° rising towards +X
    And the active sketch plane vector should be 0 % X, 0 % Y, 100 % Z

  Scenario Outline: Typing the angles with the keyboard
    Given a new empty document
    When I type the angles "<text>"
    Then the active plane should be turned by 90° X, 0° Y, 30° Z

    Examples:
      | text          |
      | 90; 0; 30     |
      | 90°; 0°; 30°  |
      | x=90 y=0 z=30 |

  @i18n
  Scenario: Incomplete angles are refused
    Given a new empty document
    When I type the angles "90; 0"
    Then the sketch plane should be unchanged
    And I should see the message "Enter three angles in degrees, e.g. 0; 45; 0"

  # A percent-offset vector still sets the plane's normal (scripts and older files)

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

  # Scale of 100 % (ROADMAP §3.1, [MATH-1.3], [MATH-1.4])

  Scenario: A new document uses 100 of its unit as the scale of 100 %
    Given a new empty document
    Then the scale of 100 % of the active plane should be 100 mm
    And the POV vector should be (0, 0, 100) with length 100 mm

  @undoable @persist
  Scenario Outline: Setting the scale of 100 % in any unit
    Given a new empty document
    And the sketch plane vector is 0 % X, 0 % Y, 100 % Z
    When I set the scale of 100 % to "<text>"
    Then the scale of 100 % of the active plane should be <mm> mm
    And the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)
    And the POV vector should have length <length> mm

    Examples:
      | text        | mm     | length    |
      | 250         | 250    | 353.5534  |
      | 2 m         | 2000   | 2828.4271 |
      | 3 ft 6 in   | 1066.8 | 1508.6830 |
      | 100 % = 1 m | 1000   | 1414.2136 |

  @undoable
  Scenario Outline: Metre presets
    Given a new empty document
    When I choose the metre preset "<preset>"
    Then the scale of 100 % of the active plane should be <mm> mm

    Examples:
      | preset | mm     |
      | 0.1 m  | 100    |
      | 1 m    | 1000   |
      | 10 m   | 10000  |
      | 100 m  | 100000 |

  @undoable
  Scenario: Typing the vector and the scale together
    Given a new empty document
    When I type "0; 0; 100; 2 m" as the plane vector
    Then the scale of 100 % of the active plane should be 2000 mm
    And the POV vector should be (-2000, 0, 2000) with length 2828.4271 mm

  @i18n
  Scenario Outline: A scale that is not a positive length is refused
    Given a new empty document
    When I type "<text>" as the plane vector
    Then the sketch plane should be unchanged
    And I should see the message "The scale of 100 % must be a positive length, e.g. 100 mm"

    Examples:
      | text            |
      | 0; 0; 100; 0 m  |
      | 100 % = -2 m    |
      | scale two m     |

  @i18n @undoable
  Scenario: A decimal comma in the scale
    Given a new empty document
    When I type "0; 12,5; 0; 2,5 m" as the plane vector
    Then the scale of 100 % of the active plane should be 2500 mm
    And the active sketch plane vector should be 0 % X, 12.5 % Y, 0 % Z
    And the metre presets should be labelled in the UI language

  @undoable
  Scenario: A percent length in a length field
    Given a new empty document
    When I set the scale of 100 % to "2 m"
    And I enter the length "50 %" in a length field
    Then the length should be 1000 mm

  @undoable @persist
  Scenario: Changing the document's unit keeps the scale
    Given a new empty document
    And the scale of 100 % of the active plane is "2 m"
    When I set the document units to "m"
    Then the scale of 100 % of the active plane should be 2000 mm
    And the default scale of 100 % should be 100 mm

  @undoable @persist
  Scenario: New planes take the document's default scale
    Given a new empty document
    When I set the default scale of 100 % to "1 m"
    And I add a plane "Roof" with vector 0 % X, 0 % Y, 100 % Z at (0, 0, 3000)
    And I make the plane "Roof" active
    Then the scale of 100 % of the active plane should be 1000 mm

  # Size of the active plane (ROADMAP §5.3 Plane tab)

  @undoable @persist
  Scenario Outline: The user sets the size of the active plane
    Given a new empty document
    And the scale of 100 % of the active plane is "200 mm"
    When I set the size of the active plane to "<text>"
    Then the active plane should be <width> mm wide and <height> mm high

    Examples:
      | text          | width | height |
      | 2 m; 1 m      | 2000  | 1000   |
      | 30 cm × 15 cm | 300   | 150    |
      | 50 %; 200 %   | 100   | 400    |
      | 1 m           | 1000  | 1000   |
      | 1/2 m; 3/4 m  | 500   | 750    |
      | ½ m × 1 ¼ m   | 500   | 1250   |
      | 1/4 %; 12,5 % | 0.5   | 25     |

  Scenario: A new plane is sized to the model
    Given a new empty document
    Then the active plane should be sized to the model

  @undoable
  Scenario: Sizing the active plane to the model again
    Given a new empty document
    And the size of the active plane is "2 m; 1 m"
    When I set the size of the active plane to "auto"
    Then the active plane should be sized to the model

  @i18n
  Scenario Outline: A size that is not two positive lengths is refused
    Given a new empty document
    When I set the size of the active plane to "<text>"
    Then the sketch plane should be unchanged
    And I should see the message "The size of a plane must be two positive lengths, e.g. 2 m; 1 m"

    Examples:
      | text     |
      | 0 m; 1 m |
      | -2 m     |
      | big      |
