# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Deleting the selection
  As a designer
  I want one tool that deletes whatever is selected
  So that I can remove vertices, edges, faces and whole objects alike

  Background:
    Given the boxes "A" and "B" of 10 mm

  Scenario Outline: Deleting a mesh element removes the faces around it
    When I select <element> of the box "B"
    And I delete the selection
    Then the box "B" should have <faces> faces
    And nothing should be selected

    Examples:
      | element              | faces |
      | the corner at origin | 3     |
      | an edge of its base  | 4     |
      | the top face         | 5     |

  @undoable
  Scenario: Objects and faces of other objects go in one undoable step
    When I select the box "A" and the top face of the box "B"
    And I delete the selection
    Then there should be no box "A"
    And the box "B" should have 5 faces

  Scenario: An object deleted with its own faces is deleted once
    When I select the box "A" and its top face
    And I delete the selection
    Then there should be no box "A"
    And the box "B" should have 6 faces

  Scenario: The Delete tool is on the Select and Modify tabs
    When the main window opens on the "select" tab
    Then there should be controls named "Delete"
    When the main window opens on the "modify" tab
    Then there should be controls named "Delete"
