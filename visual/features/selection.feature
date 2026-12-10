# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The Select tab selects as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/selection_slabs.feature,
  features/selection_rules.feature, features/pick_methods.feature,
  features/accessibility.feature): the same behaviour, clicked in the window. Each scenario
  names the BDD scenario it was translated from.

  What is selected is stated in the inspector, so most results are read as text (@text); the
  section view that the scope buttons turn on and off is also seen (@visual @text).

  Background:
    Given SketchLinux shows the sample "box" on the "select" tab

  @text
  Scenario: The Select tab has its filters, scopes and commands, and no soft selection
    Translated from features/accessibility.feature: The Select tab is reachable with a screen reader and has no soft selection

    Then the screen should show "the filters Vertices, Edges, Faces and Objects, the scopes Anywhere and In section, the buttons All, None, Invert and Query, and no control for a soft selection"

  @text
  Scenario: The filter limits what a click selects
    Translated from features/selection_rules.feature: The filter bar limits what a pick can select

    When I click "the Faces filter"
    And I click "the box"
    Then the screen should show "the Faces filter pressed and exactly one face of the box selected in the inspector"
    When I click "the Objects filter"
    And I click "the box"
    Then the screen should show "the Objects filter pressed and the object Box selected"

  @text
  Scenario: All, Invert and None
    Translated from features/pick_methods.feature: All, invert and connected
    Translated from features/selection_slabs.feature: In the free scope All reaches only what the cut leaves in the view, and Invert everything else

    When I click "the Faces filter"
    And I click "the All button"
    Then the screen should show "every face of the box selected, as many as the inspector counts for the box"
    When I click "the Invert button"
    Then the screen should show "nothing selected, or no face selected"
    When I click "the All button"
    And I click "the None button"
    Then the screen should show "Nothing selected"

  @visual @text
  Scenario: The section scope keeps the selection, and Anywhere ends the section view
    Translated from features/selection_slabs.feature: Going back to the free scope turns the section view off and keeps the selection
    Translated from features/selection_slabs.feature: Choosing the free scope when it is already chosen leaves the section view

    When I click "the Objects filter"
    And I click "the box"
    Then the screen should show "the object Box selected"
    When I click "the In section button"
    Then the screen should show "the In section button pressed, the slab of the box isolated in the view, and the box still selected"
    When I click "the Anywhere button"
    Then the screen should show "the Anywhere button pressed, the whole box drawn again without a section view, and the box still selected"
    And the sequence should follow the preferred behaviours

  @text
  Scenario: Selection steps have their own undo
    Translated from features/selection_rules.feature: Selection steps have their own undo
    Translated from features/undo.feature: Selection undo and redo leave the model alone

    When I click "the Objects filter"
    And I click "the box"
    Then the screen should show "the object Box selected"
    When I click "the Undo button"
    Then the screen should show "Nothing selected, and the box unchanged: still 8 vertices, 12 edges and 12 faces"
    When I click "the Redo button"
    Then the screen should show "the object Box selected again"
