# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@perception
Feature: The gizmo of the sketch plane looks and moves as a person expects
  On the Plane tab the gizmo is drawn over the model with three arrows and three rings, as on
  the Modify tab (Sketch planes).

  Background:
    Given the program shows the sample "box" on the "plane" tab

  Scenario: The gizmo is visible over the model
    Then the screen should show "a gizmo with three coloured arrows and three rings drawn over the model, not hidden by it"
    And the screen should follow the preferred behaviours

  Scenario: Dragging an arrow moves the plane along it
    When I drag from "the tip of the red arrow of the gizmo" to "a point about 150 pixels further along the red arrow" with the left button
    Then the screen should show "the gizmo and the sketch plane moved along the red arrow; the model did not move"

  Scenario: Dragging a ring turns the plane
    When I drag from "a point on the blue ring of the gizmo" to "a point a quarter of the way around the blue ring" with the left button
    Then the screen should show "the sketch plane turned about the blue axis; the model did not move"

  Scenario: The plane position can be typed
    When I type "250" into "the X field of the Position group"
    Then the screen should show "the X field of the Position group showing 250 with a unit, and the gizmo moved"
    And the screen should follow the preferred behaviours
