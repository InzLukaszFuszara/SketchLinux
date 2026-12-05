# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M9 @pending
Feature: Soft-selection deformation in rotated space

  Scenario: Full strength in the centre, fading at the edges
    Given a flat 21 by 21 grid mesh on the floor plan
    And a soft selection centred at (0, 0, 0) with inner radius 2 and outer radius 6
    And the tool frame vector is 0 % X, 0 % Y, 0 % Z
    When I move the selection by 1 along the frame's N axis
    Then every vertex within distance 2 of the centre should rise by exactly 1
    And every vertex farther than 6 from the centre should not move
    And vertex heights should decrease monotonically between distance 2 and 6

  Scenario: Deformation in a tilted frame
    Given a flat 21 by 21 grid mesh on the floor plan
    And a soft selection centred at (0, 0, 0) with inner radius 2 and outer radius 6
    And the tool frame vector is 0 % X, 0 % Y, 100 % Z
    When I move the selection by 1 along the frame's N axis
    Then every vertex within distance 2 of the centre should move by (-0.7071, 0, 0.7071)
