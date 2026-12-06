# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Selection queries and selection sets
  As a designer
  I want to select by properties and keep named selections
  So that repetitive selections take one step

  Scenario: A query with mixed units selects the same faces as the oracle
    Given the sample box and a second box beside it, seen from the top
    When I select by the query "face.area < 10 cm² and face.area >= 0,6 cm² or face.normal.z > 0.9"
    Then the selection should equal the oracle's evaluation of the query

  @i18n
  Scenario: A query that cannot be read points to the column
    Given a new empty document
    When I select by the query "face.area < "
    Then I should see the message "The query ends too early"
    And the error should point to column 12

  Scenario: A live set follows the model, a static set keeps its ids
    Given a box with 6 faces and no selection
    And a live selection set "Up" defined by the query "face.normal.z > 0.9"
    And the top face is selected
    And a static selection set "Was up" made from the selection
    When I add a second box
    Then the set "Up" should hold the top faces of both boxes
    And the set "Was up" should still hold only the top face of the first box
    When I apply the set "Up" with the operator "add"
    Then exactly 2 faces should be selected

  Scenario: A live set made from the selection history replays it
    Given a box with 6 faces and no selection
    And I select the top face
    And a live selection set "History" made from the selection
    When I add a second box
    Then the set "History" should hold the top faces of both boxes
