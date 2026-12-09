# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M5 @pending
Feature: Node editing on the sketch plane

  @undoable
  Scenario: Simplify keeps the shape within tolerance
    Given a freehand curve with 240 nodes
    When I simplify it with a tolerance of 0.5 mm
    Then it should have fewer than 40 nodes
    And its maximum deviation from the original should be at most 0.5 mm

  Scenario: Node sculpting fades the drag with the distance from the dragged node
    Given a straight curve with 21 evenly spaced nodes along u
    And node sculpting with inner radius 2 nodes and outer radius 6 nodes
    When I Alt-drag the middle node by 10 mm along w
    Then the middle 5 nodes should move by exactly 10 mm
    And nodes farther than 6 nodes from the middle should not move
