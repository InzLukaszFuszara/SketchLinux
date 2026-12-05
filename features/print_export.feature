# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M13 @pending
Feature: Multi-material 3D-print export

  Scenario: Two painted materials end up on two tools in 3MF
    Given a printer profile "Generic 4-slot" with 4 tools
    And a material "White PLA" on tool 1 and a material "Red PLA" on tool 2
    And a closed cube of size 20 mm with material "White PLA"
    When I paint the top face of the cube with "Red PLA"
    And I export the model as 3MF
    Then the 3MF file should pass the 3MF Consortium validator
    And it should contain a basematerials group with 2 materials
    And the top-face triangles should reference "Red PLA"
    And all other triangles should reference "White PLA"

  Scenario: Overlapping bodies are made disjoint by priority
    Given a sphere with material "Red PLA" overlapping a cube with material "White PLA"
    And the material priority is "Red PLA" before "White PLA"
    When I export the model as one STL per material
    Then the "White PLA" STL should not intersect the "Red PLA" STL
    And the manifest should map "Red PLA" to tool 2 and "White PLA" to tool 1

  Scenario: Thin walls are reported before export
    Given a printer profile with a 0.4 mm nozzle
    And a body with a wall 0.2 mm thick
    When I run the printability check
    Then I should see a "Wall thinner than nozzle" warning highlighting that wall
