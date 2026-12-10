# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The window's controls are clear to a person who uses the mouse
  The ribbon's tabs answer clicks, every symbol has a caption, and a right click on a gizmo
  handle asks for a typed value (Window and navigation). That a click changes nothing can be
  read from the window as text (@text); captions and the ribbon's scrolling must be seen (@visual).

  Background:
    Given SketchLinux shows the sample "box" on the "plane" tab

  @visual @text
  Scenario: Clicking a tab shows its groups
    Translated from features/accessibility.feature: Every tab of the ribbon has accessible controls

    When I click "the Modify tab"
    Then the screen should show "the Modify tab selected, with its tools and a Position group with X, Y and Z fields"
    When I click "the View tab"
    Then the screen should show "the View tab selected, with a caption under or next to every symbol"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: A right click on a gizmo arrow asks for a typed distance
    When I right-click "the green arrow of the gizmo"
    Then the screen should show "a small box next to the green arrow asking for a distance along W"
    When I type "10" and press Enter
    Then the screen should show "the gizmo and the sketch plane moved along the green axis; no box asks for a value any more"
    And the sequence should follow the preferred behaviours

  @text
  Scenario: A right click on the model does nothing surprising
    When I right-click "the box"
    Then the screen should show "no menu, no box asking for a value, no error message and nothing selected"

  @text
  Scenario: A middle click does not change the model
    When I middle-click "the box"
    Then the screen should show "the same plane and object as before, with no menu, no error message and nothing selected"

  @visual
  Scenario: The wheel over the ribbon does not change the model
    When I turn the wheel down 3 times over "the ribbon"
    Then the screen should show "the same model and view as before"
