# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Construction planes
  As a designer
  I want to build sketch planes from points, faces and edges of my model
  So that the planes stay where they belong when the model changes

  Background:
    Given a cube of 1000 mm with its corner at the origin

  @undoable @persist
  Scenario: A plane through three points
    When I construct a plane "Slope" through the vertices 0, 1 and 6 of the cube
    Then the plane "Slope" should have the normal (0.0, -0.7071, 0.7071)
    And the plane "Slope" should have its origin at (0, 0, 0)
    And the plane "Slope" should be a "three_points" construction

  @undoable @persist
  Scenario: A plane tangent to a face at a point
    When I construct a plane "Lid" tangent to the top face of the cube at (200, 300, 1000)
    Then the plane "Lid" should have the normal (0.0, 0.0, 1.0)
    And the plane "Lid" should have its origin at (200, 300, 1000)

  @undoable @persist
  Scenario Outline: A plane at an angle to an edge
    When I construct a plane "Hinge" at <angle>° to the edge from vertex 0 to vertex 1 of the cube
    Then the plane "Hinge" should have the normal <normal>
    And the plane "Hinge" should have its origin at (0, 0, 0)

    Examples:
      | angle | normal                  |
      | 0     | (0.0, 0.0, -1.0)        |
      | 90    | (0.0, 1.0, 0.0)         |
      | 30    | (0.0, 0.5, -0.8660)     |

  @undoable @persist
  Scenario: A mid-plane between two parallel faces
    When I construct a mid-plane "Middle" between the left and the right face of the cube
    Then the plane "Middle" should have the normal (-1.0, 0.0, 0.0)
    And the plane "Middle" should have its origin at (500, 500, 500)

  @undoable @persist
  Scenario: A mid-plane between two points
    When I construct a mid-plane "Half" between the points (0, 0, 0) and (0, 0, 3000)
    Then the plane "Half" should have the normal (0.0, 0.0, 1.0)
    And the plane "Half" should have its origin at (0, 0, 1500)

  @undoable @persist
  Scenario Outline: A plane offset from a plane or a face
    When I construct a plane "Shelf" offset from <base> by "<distance>"
    Then the plane "Shelf" should have the normal (0.0, 0.0, 1.0)
    And the plane "Shelf" should have its origin at <origin>

    Examples:
      | base                     | distance | origin            |
      | the floor plan           | 50 %     | (0, 0, 50)        |
      | the floor plan           | 2 m      | (0, 0, 2000)      |
      | the top face of the cube | -250     | (500, 500, 750)   |

  @undoable
  Scenario: A construction plane follows its inputs
    Given I construct a plane "Lid" offset from the top face of the cube by "100"
    When I move the cube by (0, 0, 500)
    Then the plane "Lid" should have its origin at (500, 500, 1600)
    And no feature should be flagged

  @undoable @persist
  Scenario: Changing the angle of a construction plane
    Given I construct a plane "Hinge" at 0° to the edge from vertex 0 to vertex 1 of the cube
    When I change the angle of the plane "Hinge" to 90°
    Then the plane "Hinge" should have the normal (0.0, 1.0, 0.0)
    And the last undo step should be "Edit construction plane"

  @undoable
  Scenario: A construction plane is flagged when an input disappears
    Given I construct a plane "Slope" through the vertices 0, 1 and 6 of the cube
    When I delete the cube
    Then the plane "Slope" should be flagged "An input of the construction plane is missing"
    And the feature "add_construction_plane" should be flagged "An input of the construction plane is missing"
    And the plane "Slope" should have the normal (0.0, -0.7071, 0.7071)

  Scenario: Undoing the delete clears the flag
    Given I construct a plane "Slope" through the vertices 0, 1 and 6 of the cube
    When I delete the cube
    And I undo
    Then no feature should be flagged
    And the plane "Slope" should not be flagged

  @i18n
  Scenario: Three points on one line are refused
    When I try to construct a plane through the points (0, 0, 0), (1000, 0, 0) and (2000, 0, 0)
    Then the document should have 1 sketch plane
    And I should see the message "The three points lie on one line"

  @i18n
  Scenario: Faces that are not parallel give no mid-plane
    When I try to construct a mid-plane between the top and the right face of the cube
    Then the document should have 1 sketch plane
    And I should see the message "The faces are not parallel"

  @undoable @persist
  Scenario: Moving a construction plane by hand frees it from its inputs
    Given I construct a plane "Lid" offset from the top face of the cube by "100"
    When I move the origin of the plane "Lid" to (0, 0, 0)
    And I move the cube by (0, 0, 500)
    Then the plane "Lid" should have its origin at (0, 0, 0)
    And the plane "Lid" should be a free plane
