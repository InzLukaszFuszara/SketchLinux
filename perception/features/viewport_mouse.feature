# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@perception
Feature: The 3D view answers the mouse as a person expects
  A tester who only looks at the screen and uses the mouse sees the view orbit, pan and zoom,
  and a long press of the left button acts as a right click (Window and navigation).

  Background:
    Given the program shows the sample "box" on the "plane" tab

  Scenario: Dragging with the left button orbits the view
    When I drag "the middle of the 3D view" 200 pixels to the right with the left button
    Then the screen should show "the box seen from a different side than before; the box stays whole"
    And the screen should follow the preferred behaviours

  Scenario: Dragging with the middle button orbits the view too
    When I drag "the middle of the 3D view" 150 pixels down with the middle button
    Then the screen should show "the box seen from a different angle than before"

  Scenario: Dragging with the right button pans the view
    When I drag from "the box in the 3D view" to "the top-left part of the 3D view" with the right button
    Then the screen should show "the box moved towards the top left of the 3D view without turning"

  Scenario: Turning the wheel towards the screen zooms in at the pointer
    When I turn the wheel up 5 times over "the box in the 3D view"
    Then the screen should show "the box drawn larger than before, still under the place the pointer was"

  Scenario: Turning the wheel away zooms out
    When I turn the wheel down 5 times over "the box in the 3D view"
    Then the screen should show "the box drawn smaller than before"

  Scenario: A long press of the left button acts as a right click
    When I long-press "the red arrow of the gizmo" with the left button
    Then the screen should show "a small box next to the red arrow asking for a distance to move the plane along U"
    And the screen should follow the preferred behaviours

  Scenario: A long press on empty space neither selects nor orbits
    When I long-press "an empty part of the 3D view far from the box and the gizmo" with the left button
    Then the screen should show "the same view as before, with nothing selected and no box asking for a value"
