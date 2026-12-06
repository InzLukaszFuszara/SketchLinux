# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Groups and components
  As a designer
  I want to group bodies and reuse components
  So that a change to one part updates every copy

  Background:
    Given a new empty document
    And a leg body of 4 × 4 × 40 mm

  @undoable
  Scenario: Editing one instance edits every instance
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I move a face of the leg through one instance by 5 mm along Z
    Then every instance of "Leg" should have the moved face

  @undoable
  Scenario: Make unique splits one instance off
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I make the last instance unique
    And I move a face of the leg through the last instance by 5 mm along Z
    Then only the last instance should have the moved face
    And the other 3 instances should still share one definition

  @undoable
  Scenario: Grouping and ungrouping keep the bodies
    Given a second body of 4 × 4 × 40 mm
    When I group both bodies as "Table"
    Then the document should show 1 top-level element, a group with 2 bodies
    When I ungroup "Table"
    Then the document should show 2 top-level elements

  Scenario: Components survive save and load with the definition stored once
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I save the document and open it again
    Then the state hash should be the same as before saving
    And the file should store 1 mesh
