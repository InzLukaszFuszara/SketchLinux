# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Forgiving undo
  As a designer
  I want to undo anything, including a whole drag in one step
  So that I can try things without fear

  Background:
    Given a box with 6 faces and no selection

  Scenario: A hundred drag updates make one undo step
    When I drag the box with 100 updates of 1 mm along X, 16 ms apart
    And I release the mouse
    Then the undo history should list "Move"
    And the box should be at 100 mm along X
    When I undo
    Then the box should be at 0 mm along X

  Scenario: A pause starts a new undo step
    When I drag the box with 3 updates of 1 mm along X, 600 ms apart
    Then the undo history should list "Move, Move, Move"

  @i18n
  Scenario: Undo names what it undid, and redo brings it back
    When I rename the box "Crate"
    And I undo
    Then the undone action should be called "Rename"
    And the box should be called "box"
    When I redo
    Then the box should be called "Crate"

  @i18n
  Scenario: Nothing to undo
    When I undo
    Then I should see the message "Nothing to undo"

  Scenario: Selection undo and redo leave the model alone
    When I select the top face
    And I add the bottom face to the selection
    And I undo the last selection step
    And I redo the last selection step
    Then exactly 2 faces should be selected
    And the undo history should be empty
    When I change the operator of the second selection step to "replace"
    Then only the bottom face should be selected
    When I clear the selection
    Then nothing should be selected
