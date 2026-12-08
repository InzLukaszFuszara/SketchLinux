# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Physics tags and export to MuJoCo (MJCF)
  As a robotics engineer
  I want to give bodies masses, joints and actuators
  So that I can simulate the model in MuJoCo

  Background:
    Given a new empty document
    And a leg body of 20 × 20 × 100 mm

  @undoable @persist
  Scenario: Physics tags are kept in the document
    When I give the leg a density of 2700 kg/m³ and a hinge joint "knee" about Y from -45 to 90 degrees
    Then the leg should have a density of 2700 kg/m³
    And the leg should have a joint "knee" of type "hinge"

  @undoable @persist
  Scenario: Simulation settings and an actuator
    Given the leg has a hinge joint "knee"
    When I set the time step to 0.001 s and add a position actuator "knee motor" for "knee"
    Then the simulation time step should be 0.001 s
    And the simulation should have an actuator "knee motor"

  Scenario: Every instance of a component becomes its own body
    Given the leg has a hinge joint "knee"
    And the leg is made into a component "Leg"
    And 1 more instances of "Leg" are placed
    And the simulation has a motor actuator "knee motor" for "knee" on every instance
    When I export the document to MuJoCo
    Then the MuJoCo model should have 4 bodies, 2 of them with a mesh in metres
    And the MuJoCo model should have the joints "Leg/Leg/knee" and "Leg 2/Leg/knee"
    And the MuJoCo model should have the actuators "knee motor" and "knee motor 2"
    And the instances should share 1 exported mesh file

  @i18n
  Scenario: Contradictory tags are refused
    When I try to give the leg both a mass and a density
    Then I should see the message "Give either the mass or the density, not both"
    And the leg should have no physics tags
