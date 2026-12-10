# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The 3D view answers the mouse as a person expects
  Dragging with the left or middle button orbits the view, dragging with the right button pans
  it and the wheel zooms towards the pointer. Holding the left button still for a second acts as
  a right click (Window and navigation).

  How the view moves can only be seen (@visual); what a press opens or selects can also be read
  from the window as text (@visual @text).

  Background:
    Given SketchLinux shows the sample "box" on the "plane" tab

  @visual
  Scenario: Dragging with the left button orbits the view
    Translated from features/viewport_navigation.feature: A drag on the trackball rotates by the angle between the sphere points

    When I drag "the middle of the 3D view" 200 pixels to the right with the left button
    Then the screen should show "the box seen from another side than in the image before; the box stays whole"
    And the sequence should follow the preferred behaviours

  @visual
  Scenario: Dragging with the middle button orbits the view too
    When I drag "the middle of the 3D view" 150 pixels down with the middle button
    Then the screen should show "the box seen from another angle than in the image before"

  @visual
  Scenario: Dragging with the right button pans the view
    When I drag from "the box" to "the top-left part of the 3D view" with the right button
    Then the screen should show "the box moved towards the top left of the view without turning"

  @visual
  Scenario: Turning the wheel up zooms in at the pointer, turning it down zooms out
    Translated from features/viewport_navigation.feature: Zooming keeps the point under the cursor

    When I turn the wheel up 5 times over "the box"
    Then the screen should show "the box drawn larger, still under the place the pointer was"
    When I turn the wheel down 5 times over "the box"
    Then the screen should show "the box drawn about as large as at the start"

  @visual @text
  Scenario: A long press on a gizmo arrow asks for a typed distance
    When I long-press "the red arrow of the gizmo" with the left button
    Then the screen should show "a small box next to the red arrow asking for a distance along U"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: A long press on empty space neither selects nor orbits
    When I long-press "an empty part of the 3D view" with the left button
    Then the screen should show "the same view as before, with nothing selected and no box asking for a value"
