# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M6 @pending
Feature: Sketch constraints and user parameters

  Scenario: A driving dimension follows a user parameter
    Given a user parameter "width" equal to 40 mm
    And a closed rectangle of Bézier segments on the floor plan
    And the bottom edge has a driving dimension "width"
    When I change the user parameter "width" to 60 mm
    Then the bottom edge should be 60 mm long
    And all existing constraints should still be satisfied

  Scenario: Tangency between two Bézier segments
    Given two Bézier segments sharing the anchor A
    When I add a tangent constraint at A
    Then the incoming and outgoing handles at A should be collinear
