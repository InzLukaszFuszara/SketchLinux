# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2 @pending
Feature: One selection model for the whole program
  As a designer
  I want selection to behave the same way in every tool
  So that I never have to relearn or rebuild a selection

  Scenario Outline: Operators behave identically for every kind
    Given a model with 10 selectable <kind> numbered 1 to 10
    And <kind> 1 to 6 are selected
    When I pick <kind> 5 to 8 with the operator "<operator>"
    Then exactly <kind> <result> should be selected

    Examples:
      | kind        | operator  | result         |
      | curve nodes | add       | 1 to 8         |
      | curve nodes | subtract  | 1 to 4         |
      | mesh faces  | intersect | 5 to 6         |
      | mesh faces  | toggle    | 1 to 4, 7 to 8 |
      | bodies      | replace   | 5 to 8         |

  Scenario: The selection survives tool, view and plane changes
    Given 12 mesh faces are selected
    When I switch to the pen tool, orbit the camera by 90° and activate the Front plane
    And I switch back to the select tool
    Then the same 12 mesh faces should be selected

  Scenario: Splitting an element passes its selection to the children
    Given a curve segment is selected
    When I insert a point in the middle of the segment
    Then both resulting segments should be selected

  Scenario: Selection steps have their own undo
    Given a box with 6 faces and no selection
    When I select the top face
    And I move the selection by 10 mm along Z
    And I add the bottom face to the selection
    And I undo the last selection step
    Then only the top face should be selected
    And the box should still be moved by 10 mm
