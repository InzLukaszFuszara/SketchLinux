# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M5 @pending
Feature: Path operations and curve effects on the sketch plane

  @persist
  Scenario: Stroke to path produces a closed outline
    Given an open curve of length 100 mm
    When I convert its stroke of width 4 mm to a path
    Then the result should be a single closed curve
    And its enclosed area should be approximately 400 mm²

  Scenario: Interpolating between two curves
    Given a circle of radius 10 mm and a square of side 30 mm on the floor plan
    When I interpolate between them with 3 intermediate steps
    Then there should be 5 curves in total
    And the intermediate curves should be editable as one effect in the timeline

  Scenario: POV array of a curve
    Given a closed curve on the plane with vector 0 % X, 0 % Y, 0 % Z
    When I create a POV array from 0 % Z to 100 % Z with 10 copies
    Then there should be 10 curves
    And the last copy's plane normal should be approximately (-0.7071, 0.0, 0.7071)
