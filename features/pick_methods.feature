# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Pick methods work the same for every kind
  As a designer
  I want rubber bands, lassos and topological picks
  So that I can select many elements quickly and precisely

  Background:
    Given the sample box and a second box beside it, seen from the top

  Scenario: A rubber band from left to right is a window, from right to left a crossing
    Given only bodies can be picked
    When I drag a rubber band from left to right over the first box and half of the second
    Then exactly the first box should be selected
    When I drag the same rubber band from right to left
    Then exactly both boxes should be selected

  Scenario: Window and crossing on mesh faces
    Given only faces can be picked
    When I drag a rubber band from left to right around the first box
    Then exactly 6 faces should be selected
    When I drag a small rubber band from right to left inside the top face of the first box
    Then exactly 2 faces should be selected

  Scenario: Lasso, touch and paint
    Given only bodies can be picked
    When I draw a crossing lasso around the middle of the first box
    Then exactly the first box should be selected
    When I touch a line across the second box
    Then exactly the second box should be selected
    When I paint a dab with a radius of 5 px between the boxes
    Then nothing should be selected
    When I paint a dab with a radius of 400 px between the boxes
    Then exactly both boxes should be selected

  Scenario: Grow and shrink
    Given only faces can be picked
    And the top face of the first box is picked
    When I grow the selection
    Then exactly 5 faces should be selected
    When I shrink the selection
    Then exactly 1 faces should be selected

  Scenario: Faces within an angle of the picked face
    Given only faces can be picked
    When I pick the faces within 10° of the top face of the first box
    Then exactly 1 faces should be selected
    When I pick the faces within 90° of the top face of the first box
    Then exactly 5 faces should be selected

  Scenario: All, invert and connected
    Given only faces can be picked
    And the top face of the first box is picked
    When I invert the selection
    Then exactly 11 faces should be selected
    When I select the elements connected to the selection
    Then exactly 12 faces should be selected

  Scenario: Similar by size
    Given only bodies can be picked
    And a third box of a different size
    When I pick the bodies similar in size to the first box
    Then exactly both boxes should be selected

  Scenario: Loops and rings on the torus
    Given the sample torus
    When I pick the edge loop through an edge
    And I add the edge ring across the same edge
    Then the loop and the ring should hold 64 and 28 edges
