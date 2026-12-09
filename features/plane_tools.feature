# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Placing, viewing and saving sketch planes
  As a designer
  I want to put a sketch plane where I need it, look straight at it and keep it under a name
  So that I can sketch on it without fighting the camera

  # Origin (ROADMAP §7 M3.3)

  @undoable @persist
  Scenario: Typing the origin of the plane
    Given a new empty document
    When I type "origin 100; 200; 3 m" as the plane vector
    Then the active sketch plane should be "Floor plan" with its origin at (100, 200, 3000)

  @i18n
  Scenario: An incomplete origin is refused
    Given a new empty document
    When I type "origin 100; 200" as the plane vector
    Then the sketch plane should be unchanged
    And I should see the message "Enter the origin as three lengths, e.g. origin 0; 0; 3 m"

  @undoable
  Scenario: Clicking a corner of a box snaps the origin to the vertex
    Given a box of 1000 mm seen from the Iso view
    When I click the corner (1000, 0, 1000) to place the origin
    Then the origin should have snapped to a vertex
    And the active sketch plane should be "Floor plan" with its origin at (1000, 0, 1000)

  @undoable
  Scenario: Clicking a face puts the origin on the surface
    Given a box of 1000 mm seen from the Iso view
    When I click the point (500, 500, 1000) to place the origin
    Then the origin should have snapped to a face
    And the plane origin should be within 5 mm of (500, 500, 1000)

  @undoable
  Scenario: Clicking empty space puts the origin on the plane
    Given a box of 1000 mm seen from the Iso view
    When I click the point (-2000, -1000, 0) to place the origin
    Then the origin should have snapped to the plane
    And the plane origin should be within 0.01 mm of (-2000, -1000, 0)

  # Gizmo ([MATH-3.2], [MATH-3.3])

  @undoable
  Scenario: Dragging the U arrow of the gizmo moves the origin
    Given a box of 1000 mm seen from the Iso view
    When I drag the U arrow of the gizmo by 250 mm
    Then the plane origin should be within 0.01 mm of (250, 0, 0)
    And the last undo step should be "Move plane origin"

  @undoable
  Scenario: Dragging the ring of the gizmo tilts the plane and updates its angles
    Given a box of 1000 mm seen from the Iso view
    When I drag the ring about U of the gizmo by 45°
    Then the sketch plane normal should be approximately (0.0, -0.7071, 0.7071)
    And the active plane should be turned by 45° X, 0° Y, 0° Z
    And the last undo step should be "Turn plane"

  @undoable
  Scenario: Dragging the ring about N of the gizmo turns the plane about its normal, as on the Modify tab
    Given a box of 1000 mm seen from the Iso view
    When I drag the ring about N of the gizmo by 30°
    Then the sketch plane normal should be approximately (0.0, 0.0, 1.0)
    And the active plane should be turned by 0° X, 0° Y, 30° Z
    And the last undo step should be "Turn plane"

  @undoable
  Scenario: Moving the origin with the keyboard
    Given a new empty document
    And the scale of 100 % of the active plane is "1 m"
    When I press Shift+Right on the gizmo 3 times
    And I press Shift+Page Up on the gizmo once
    Then the active sketch plane should be "Floor plan" with its origin at (300, 0, 100)

  # Grid and view

  Scenario: The grid follows the active plane and can be switched off
    Given a new empty document
    And the sketch plane vector is 0 % X, 0 % Y, 100 % Z
    When I switch off the plane grid
    Then the view should not draw the plane grid
    When I switch on the plane grid
    Then the view should draw the plane grid

  Scenario: Looking at a plane
    Given a new empty document
    And a plane "Roof" with vector 0 % X, 0 % Y, 100 % Z
    When I look at the plane "Roof"
    Then the camera's back axis should be the normal of the plane "Roof"
    And the camera's right axis should be the U axis of the plane "Roof"
    And the camera should turn in an animation

  Scenario: Looking at a plane from behind keeps the camera behind it
    # The camera never jumps to the other side of the plane; W stays up.
    Given a new empty document
    And a plane "Wall" with vector -100 % X, -100 % Y, 0 % Z
    And the camera looks from the "Back"
    When I look at the plane "Wall"
    Then the camera's back axis should be opposite to the normal of the plane "Wall"
    And the camera's up axis should be the W axis of the plane "Wall"
    And the camera's right axis should point against the U axis of the plane "Wall"

  # Named planes

  @undoable @persist
  Scenario: Saving the active plane under a name
    Given a new empty document
    And the sketch plane vector is 0 % X, 0 % Y, 100 % Z
    When I type "origin 0; 0; 3000" as the plane vector
    And I save the active plane as "Roof"
    Then the active sketch plane should be "Roof" with its origin at (0, 0, 3000)
    And the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)
    And the document should have 2 sketch planes

  @undoable @persist
  Scenario: Activating a saved plane
    Given a new empty document
    And a plane "Wall" with vector -100 % X, -100 % Y, 0 % Z
    When I make the plane "Wall" active
    And I make the plane "Floor plan" active
    Then the active sketch plane should be "Floor plan" with its origin at (0, 0, 0)
    And the last undo step should be "Activate plane"
