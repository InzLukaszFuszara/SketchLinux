# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@visual
Feature: The window's controls are clear to a person who uses the mouse
  The ribbon's tabs answer clicks, every symbol has a caption, and a right click on a gizmo
  handle asks for a typed value (Window and navigation).

  Background:
    Given SketchLinux shows the sample "box" on the "plane" tab

  Scenario: Clicking a tab shows its groups
    When I click "the Modify tab"
    Then the screen should show "the Modify tab selected, with its tools and a Position group with X, Y and Z fields"
    When I click "the View tab"
    Then the screen should show "the View tab selected, with a caption under or next to every symbol"
    And the sequence should follow the preferred behaviours

  Scenario: A right click on a gizmo arrow asks for a typed distance
    When I right-click "the green arrow of the gizmo"
    Then the screen should show "a small box next to the green arrow asking for a distance along W"
    When I type "10" and press Enter
    Then the screen should show "the gizmo and the sketch plane moved along the green axis; no box asks for a value any more"
    And the sequence should follow the preferred behaviours

  Scenario: A right click on the model does nothing surprising
    When I right-click "the box"
    Then the screen should show "the same view as before, with no menu and no error"

  Scenario: A middle click does not change the model
    When I middle-click "the box"
    Then the screen should show "the same model as before, with no menu and no error"

  Scenario: The wheel over the ribbon does not change the model
    When I turn the wheel down 3 times over "the ribbon"
    Then the screen should show "the same model and view as before"
