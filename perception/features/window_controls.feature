# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@perception
Feature: The window's controls are clear to a person who uses the mouse
  The ribbon, its tabs and the side panels answer clicks and the wheel (Window and navigation).

  Background:
    Given the program shows the sample "box" on the "plane" tab

  Scenario: Clicking a tab shows its groups
    When I click "the Modify tab of the ribbon"
    Then the screen should show "the Modify tab selected, with its tools and a Position group with X, Y and Z fields"
    And the screen should follow the preferred behaviours

  Scenario: Every symbol on the ribbon has a caption
    When I click "the View tab of the ribbon"
    Then the screen should show "a caption under or next to every symbol on the ribbon"

  Scenario: The wheel over the ribbon scrolls it sideways
    Given the program shows the sample "box" on the "modify" tab in a window of 900x700 pixels
    When I turn the wheel down 3 times over "the ribbon"
    Then the screen should show "the ribbon scrolled sideways, showing groups that were hidden before"

  Scenario: A right click on a gizmo arrow asks for a typed distance
    When I right-click "the green arrow of the gizmo"
    And I type "100" into "the box asking for a distance"
    Then the screen should show "the gizmo and the sketch plane moved along the green arrow; no box asks for a value any more"
    And the screen should follow the preferred behaviours

  Scenario: A right click on the model does nothing surprising
    When I right-click "the box in the 3D view, away from the gizmo"
    Then the screen should show "the same view as before, with no menu and no error"

  Scenario: A middle click does not change the model
    When I middle-click "the box in the 3D view"
    Then the screen should show "the same model as before, with no menu and no error"
