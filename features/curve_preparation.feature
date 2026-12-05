# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M5 @pending
Feature: Preparing curves for weaving
  As a designer
  I want curves with matching points and start positions
  So that woven meshes come out regular and untwisted

  @undoable
  Scenario: Equalising point counts
    Given a closed curve "A" with 7 points and a closed curve "B" with 12 points
    When I equalise the point count of "A" and "B" to 16 by arc length
    Then both curves should have 16 weave points
    And the shape of both curves should be unchanged within 0.001 mm

  Scenario: Aligning start points prevents a twisted mesh
    Given two concentric closed circles whose start points are 180° apart
    When I align the start points of both circles
    And I weave the two circles
    Then no woven edge should be longer than the distance between the circles plus 1 %
