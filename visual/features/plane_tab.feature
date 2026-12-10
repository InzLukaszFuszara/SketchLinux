# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The Plane tab and the Measurements box set the sketch plane as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/planes.feature,
  features/plane_tools.feature, features/units.feature, features/accessibility.feature): the
  same behaviour, typed and clicked in the window. Each scenario names the BDD scenario it was
  translated from.

  The plane's position, angles, name and every message can be read in the window as text
  (@text). Where the plane and its grid are drawn can only be seen (@visual).

  Background:
    Given SketchLinux shows the sample "box" on the "plane" tab

  @text
  Scenario: The default plane is the floor plan
    Translated from features/planes.feature: The default plane is the floor plan
    Translated from features/accessibility.feature: The Plane tab has no scale of 100 % and no tilt readout

    Then the screen should show "the plane Floor plan chosen, the X, Y and Z fields at 0 mm, and no field for a scale of 100 % or a tilt"

  @visual @text
  Scenario: Typed angles turn the plane
    Translated from features/planes.feature: Typing the angles with the keyboard

    When I type "angles 90; 0; 30" into "the Measurements box"
    Then the screen should show "the plane and its grid standing upright and turned, and the plane's angles 90°; 0°; 30°"
    And the sequence should follow the preferred behaviours

  @text
  Scenario: Incomplete angles are refused
    Translated from features/planes.feature: Incomplete angles are refused

    When I type "angles 90; 0" into "the Measurements box"
    Then the screen should show "the message Enter three angles in degrees, e.g. 0; 45; 0, and the plane still at 0°; 0°; 0°"

  @visual @text
  Scenario: A typed vector tilts the plane
    Translated from features/planes.feature: Typing the vector with the keyboard
    Translated from features/planes.feature: Tilting the floor plan by 100 % Z

    When I type "0; 0; 100" into "the Measurements box"
    Then the screen should show "the plane and its grid tilted by 45°, rising towards +X"

  @text
  Scenario: An incomplete vector is refused
    Translated from features/planes.feature: An incomplete typed vector is refused

    When I type "0; 100" into "the Measurements box"
    Then the screen should show "the message Enter three percentages, e.g. 0; 0; 100, and the plane unchanged"

  @visual @text
  Scenario: A typed origin moves the plane
    Translated from features/plane_tools.feature: Typing the origin of the plane

    When I type "origin 100; 200; 3 m" into "the Measurements box"
    Then the screen should show "the X, Y and Z fields at 100 mm, 200 mm and 3000 mm, and the plane and the gizmo moved away from the box"

  @text
  Scenario: An incomplete origin is refused
    Translated from features/plane_tools.feature: An incomplete origin is refused

    When I type "origin 100; 200" into "the Measurements box"
    Then the screen should show "the message Enter the origin as three lengths, e.g. origin 0; 0; 3 m, and the X, Y and Z fields still at 0 mm"

  @text
  Scenario: Text that is not a length is refused
    Translated from features/units.feature: Text that is not a length is refused

    When I type "two metres" into "the X field of the Position group"
    Then the screen should show "the message Not a length, and the plane still at 0 mm; 0 mm; 0 mm"

  @text
  Scenario: A new size of the plane is typed
    Translated from features/planes.feature: The user sets the size of the active plane

    When I type "2 m; 1 m" into "the Size field"
    Then the screen should show "the Size field showing a width of 2 m (2000 mm) and a height of 1 m (1000 mm)"

  @text
  Scenario: A size that is not two positive lengths is refused
    Translated from features/planes.feature: A size that is not two positive lengths is refused

    When I type "-5 mm; 1 m" into "the Size field"
    Then the screen should show "a message that the size is not two positive lengths, and the size unchanged"

  @visual @text
  Scenario: The plane grid can be switched off
    Translated from features/plane_tools.feature: The grid follows the active plane and can be switched off

    When I click "the Plane grid button"
    Then the screen should show "the Plane grid button released and no grid drawn on the plane"
    When I click "the Plane grid button"
    Then the screen should show "the Plane grid button pressed and the grid drawn again"

  @visual @text
  Scenario: Looking at the plane
    Translated from features/plane_tools.feature: Looking at a plane

    When I click "the Look at plane button"
    Then the screen should show "the view looking straight down on the floor plan, the box seen from above, and the direction Top in the inspector"

  @text
  Scenario: Saving the plane under a name
    Translated from features/plane_tools.feature: Saving the active plane under a name
    Translated from features/planes.feature: Adding a named plane and making it active

    When I type "Wall" into "the plane Name field"
    And I click "the Save plane button"
    Then the screen should show "a plane named Wall chosen as the active plane"

  @text
  Scenario: The floor plan cannot be deleted
    Translated from features/planes.feature: The floor plan cannot be deleted

    When I click "the Delete plane button"
    Then the screen should show "the Floor plan still the active plane, with a message or a greyed-out Delete plane button instead of deleting it"

