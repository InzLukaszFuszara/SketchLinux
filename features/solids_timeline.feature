# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M10 @pending
Feature: Push/Pull and the history timeline

  Scenario: Editing an earlier feature updates the solid
    Given a closed circle of radius 10 mm on the floor plan
    And I push/pull the circle by 30 mm
    When I edit the circle feature in the timeline and set its radius to 15 mm
    Then the solid should be a cylinder of radius 15 mm and height 30 mm
    And the timeline should contain 2 features without errors
