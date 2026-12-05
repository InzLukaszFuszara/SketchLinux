# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M7 @pending
Feature: Weaving curves into a 3D mesh
  As a designer
  I want the nearest points of neighbouring curves joined in 3D
  So that my curves become a mesh with controlled density and accuracy

  Scenario: Two parallel lines become a strip of quads
    Given a straight curve from (0, 0, 0) to (4, 0, 0) with 5 points
    And a straight curve from (0, 1, 0) to (4, 1, 0) with 5 points
    When I select both curves and weave them
    Then the mesh should have 10 vertices and 4 quad faces
    And every edge between the curves should connect nearest points

  Scenario: Spacing across curves inserts intermediate rows
    Given two parallel straight curves 10 mm apart, each 20 mm long
    And weave density 2 mm along the curves and 2.5 mm across the curves
    When I weave the two curves
    Then the mesh should have 5 rows of 11 vertices
    And no edge should be longer than 2.5 mm

  Scenario: Chordal tolerance bounds the deviation from the curve
    Given a closed circle of radius 50 mm made of 4 Bézier segments
    And weave accuracy with chordal tolerance 0.01 mm and density "original points only"
    When I sample the circle for weaving
    Then the maximum distance between the polyline and the circle should be at most 0.01 mm
    And the accuracy report should state a maximum deviation of at most 0.01 mm

  Scenario: Matching tolerance welds touching curves
    Given two curves whose end points are 0.003 mm apart
    And weave accuracy with matching tolerance 0.005 mm
    When I weave the two curves
    Then the accuracy report should list 1 welded point
    And the mesh should have no boundary edge between the two end points

  Scenario: Weaving only the selected region
    Given three parallel curves with 21 points each
    And a named selection set "middle" containing points 6 to 15 of every curve
    When I weave the curves using the selection set "middle"
    Then the mesh should have 30 vertices
