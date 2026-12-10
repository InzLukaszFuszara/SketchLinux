# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The View tab and the mouse move the view as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/viewport_navigation.feature,
  features/pick_methods.feature): the same behaviour, done with the mouse in the window. Each
  scenario names the BDD scenario it was translated from.

  How the view looks can only be seen (@visual). The inspector also states the view's
  direction, distance and orientation, and what is selected, so most results can be read as
  text too (@visual @text); what a click selects is read as text only (@text).

  Background:
    Given SketchLinux shows the sample "box" on the "view" tab

  @visual
  Scenario: The model is drawn in the main window
    Translated from features/viewport_navigation.feature: The 3D object is rendered in the main window

    Then the screen should show "the box drawn shaded in the middle of the 3D view, standing on the grid of the floor plan"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: Dragging back to the press point restores the view
    Translated from features/viewport_navigation.feature: Returning to the press point restores the view exactly

    When I drag from "the middle of the 3D view" to "700, 490" with the left button
    Then the screen should show "the box seen from another side, and a different orientation in the inspector"
    When I drag from "700, 490" to "the middle of the 3D view" with the left button
    Then the screen should show "the box seen as at the start, with the same orientation (quaternion) and distance in the inspector as in snapshot #0"

  @visual @text
  Scenario: Zooming in and out again restores the view
    Translated from features/viewport_navigation.feature: Zooming in and out again restores the view

    When I turn the wheel up 3 times over "the middle of the 3D view"
    Then the screen should show "the box larger and the distance in the inspector shorter than 98.5 mm"
    When I turn the wheel down 3 times over "the middle of the 3D view"
    Then the screen should show "the box at its first size and the distance back at 98.5 mm"

  @visual @text
  Scenario: The view buttons reach the standard views
    Translated from features/viewport_navigation.feature: Standard views are reached by slerp

    When I click "the Front button"
    Then the screen should show "the box seen from the front, its top edge level, and the direction Front in the inspector"
    When I click "the Right button"
    Then the screen should show "the box seen from the right, and the direction Right in the inspector"
    When I click "the Top button"
    Then the screen should show "the box seen from above as a rectangle, and the direction Top in the inspector"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: Turntable keeps Z up
    Translated from features/viewport_navigation.feature: Turntable mode keeps Z up

    When I click "the Turntable button"
    Then the screen should show "the Turntable button pressed and the orbit mode Turntable in the inspector"
    When I drag "the middle of the 3D view" 150 pixels up with the left button
    Then the screen should show "the box seen from higher up, its vertical edges still upright on the screen"

  @text
  Scenario: Clicking the box selects what is under the pointer
    Translated from features/viewport_navigation.feature: Picking finds the face under the cursor

    When I click "the box"
    Then the screen should show "a selection of the box in the inspector instead of Nothing selected"

  @text
  Scenario: Clicking the background selects nothing
    Translated from features/viewport_navigation.feature: Picking the background finds nothing

    When I click "an empty part of the 3D view"
    Then the screen should show "Nothing selected in the inspector, and no error message"
