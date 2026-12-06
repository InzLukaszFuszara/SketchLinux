# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Tags control visibility and locking
  As a designer
  I want to tag parts of my model
  So that I can hide or protect them while I work

  Background:
    Given a new empty document
    And two boxes "Walls" and "Roof"
    And a tag "Roof parts" on "Roof"

  @undoable
  Scenario: Hiding a tag hides its elements and they cannot be picked
    When I hide the tag "Roof parts"
    And I select everything
    Then "Roof" should be hidden
    And only "Walls" and its elements should be selected

  @undoable
  Scenario: A locked tag protects its elements
    When I lock the tag "Roof parts"
    And I try to move "Roof" by 10 mm along X
    Then I should see the message "The element is locked by a tag"
    And "Roof" should not have moved
