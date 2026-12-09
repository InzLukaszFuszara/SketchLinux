# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Run by the Rust physics runner (crates/sketch-doc/tests/physics.rs), which loads the export
# into MuJoCo itself; scripts/fetch-mujoco.sh downloads the library first.
@M3 @mujoco
Feature: Exported models simulate in MuJoCo
  As a robotics engineer
  I want the MJCF export to load and move in MuJoCo as the document describes
  So that I can trust its masses, joints and units

  Background:
    Given a new empty document

  Scenario: A free body falls under gravity
    Given a box "Block" of 100 × 100 × 100 mm, 1000 mm above the floor plan, with a free joint
    When I export the document and simulate it in MuJoCo for 0.5 s
    Then the body "Block" should have fallen 1226 mm, within 5 mm
    And the body "Block" should not have moved sideways

  Scenario Outline: The mass of a body comes from its tags
    Given a box "Block" of 100 × 100 × 100 mm with <tags>
    When I export the document and load it in MuJoCo
    Then the body "Block" should weigh <kg> kg

    Examples:
      | tags                   | kg  |
      | a mass of 2 kg         | 2   |
      | a density of 500 kg/m³ | 0.5 |
      | no physics tags        | 1   |

  Scenario: A hinged leg swings down to the limit of its joint
    Given a leg "Leg" of 100 × 20 × 20 mm hinged about Y at its end, from -45 to 45 degrees
    When I export the document and simulate it in MuJoCo for 2 s
    Then the joint "Leg/knee" should have turned between 40 and 46 degrees

  Scenario: Every instance of a component simulates as its own body
    Given a leg "Leg" of 100 × 20 × 20 mm hinged about Y at its end, from -45 to 45 degrees
    And the leg is made into a component "Leg" with 1 more instance 200 mm along Y
    When I export the document and simulate it in MuJoCo for 1 s
    Then the MuJoCo model should have 2 degrees of freedom
    And the joints "Leg/Leg/knee" and "Leg 2/Leg/knee" should have turned alike
