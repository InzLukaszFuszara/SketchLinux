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

  @M3 @undoable
  Scenario: Editing an open instance changes every instance
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I open the second instance
    And I move the top face of the open leg by 5 mm along Z
    Then every instance of "Leg" should have the moved face
    And the breadcrumbs should read "Leg"
    When I close the open instance
    Then nothing should be open
    And the second instance should be selected

  @M3 @undoable
  Scenario: After Make unique, editing the open instance changes only that one
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I make the last instance unique
    And I open the last instance
    And I move the top face of the open leg by 5 mm along Z
    Then only the last instance should have the moved face
    And the other 3 instances should still share one definition

  @M3 @undoable
  Scenario: Faces inside an open instance can be picked; the rest cannot
    Given the leg is made into a component "Leg"
    And 1 more instance of "Leg" is placed
    And the view looks down on the legs
    When I click the top of the first instance
    Then the first instance should be selected
    When I open the first instance
    And I click the top of the first instance
    Then the top face of the leg should be selected
    When I click the top of the second instance
    Then the click should pick nothing, because the second instance is outside
    When I move the top face of the open leg by 5 mm along Z
    Then every instance of "Leg" should have the moved face

  @M3
  Scenario: Groups open with what holds them, and only direct contents can be opened
    Given the leg is made into a component "Leg"
    And 1 more instance of "Leg" is placed
    And both instances are grouped as "Table"
    When I open the first instance
    Then the editing path should be "Table", "Leg"
    And the breadcrumbs should read "Table › Leg"
    When I close everything that is open
    Then nothing should be open
    And the group "Table" should be selected
    When I try to open the leg body
    Then I should see the message "This operation does not apply to the element"

  Scenario: Components survive save and load with the definition stored once
    Given the leg is made into a component "Leg"
    And 3 more instances of "Leg" are placed
    When I save the document and open it again
    Then the state hash should be the same as before saving
    And the file should store 1 mesh
