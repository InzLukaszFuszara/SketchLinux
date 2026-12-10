# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The gizmo of the sketch plane looks and moves as a person expects
  On the Plane tab the gizmo is drawn over the model with three arrows and three rings, as on
  the Modify tab (Sketch planes). Dragging an arrow moves the plane, dragging a ring turns it,
  and the position can be typed. Where the gizmo is drawn can only be seen (@visual); the plane's
  position and angles can also be read from the window as text (@text).

  Background:
    Given SketchLinux shows the sample "box" on the "plane" tab

  @visual
  Scenario: The gizmo is visible over the model
    Then the screen should show "a gizmo with red, green and blue arrows and three rings, drawn over the model"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: Dragging an arrow moves the plane along it
    Translated from features/plane_tools.feature: Dragging the U arrow of the gizmo moves the origin

    When I drag "the red arrow of the gizmo" 120 pixels to the right with the left button
    Then the screen should show "the gizmo and the sketch plane moved along the red axis; the box did not move"

  @visual @text
  Scenario: Dragging a ring turns the plane
    Translated from features/plane_tools.feature: Dragging the ring of the gizmo tilts the plane and updates its angles

    When I drag from "the right side of the blue ring of the gizmo" to "the lower left of the blue ring of the gizmo" with the left button
    Then the screen should show "the sketch plane and its gizmo turned about the blue axis; the box did not move"

  @text
  Scenario: The plane position can be typed
    Translated from features/accessibility.feature: The Plane tab sets the position; the gizmo turns the plane

    When I type "25" into "the X field of the Position group"
    Then the screen should show "the X field showing 25 mm, and the active plane's origin at 25 mm; 0 mm; 0 mm"
    And the sequence should follow the preferred behaviours
