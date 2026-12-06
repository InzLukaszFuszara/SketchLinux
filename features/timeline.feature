# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Every edit is a feature on the timeline
  As a designer
  I want every operation recorded with its parameters
  So that I can go back, change an early step and keep the rest

  @undoable
  Scenario: Every edit is recorded on the timeline
    Given a box with 6 faces and no selection
    When I make each of these edits, each one is recorded on the timeline:
      | edit               | feature         |
      | add a box          | add_body        |
      | move               | move            |
      | split an edge      | split_edge      |
      | merge vertices     | merge_vertices  |
      | rename             | rename          |
      | group              | group           |
      | ungroup            | ungroup         |
      | make a component   | make_component  |
      | place an instance  | place_instance  |
      | make unique        | make_unique     |
      | create a tag       | create_tag      |
      | assign tags        | set_tags        |
      | hide a tag         | set_tag_visible |
      | lock a tag         | set_tag_locked  |
      | unlock a tag       | set_tag_locked  |
      | change the plane   | set_plane_pov   |
      | change the units   | set_units       |
      | change the section | set_section     |
      | create a set       | create_set      |
      | delete a set       | delete_set      |
      | delete             | delete          |
    Then the timeline should hold 21 features
    And recomputing the timeline should give the same state hash

  Scenario: Editing an early feature recomputes the later ones
    Given a box with 6 faces and no selection
    And the box is moved by 10 mm along X and then renamed "Crate"
    When I change the move to 25 mm along X
    Then the box should be at 25 mm along X
    And the box should be called "Crate"

  Scenario: Rolling back inserts new features at the marker
    Given a box with 6 faces and no selection
    And the box is moved by 10 mm along X and then renamed "Crate"
    When I roll the timeline back to 0 features
    Then the box should be at 0 mm along X
    And the box should be called "box"
    When I rename the box "Early"
    And I roll the timeline forward to the end
    Then the timeline should list "rename, move, rename"
    And the box should be called "Crate"

  Scenario: Suppressed and failing features are kept and flagged
    Given a box with 6 faces and no selection
    And a second box is added and then moved by 5 mm along Y
    When I suppress the feature that added the second box
    Then the move feature should be flagged "The element no longer exists"
    And the timeline should still hold 2 features
    When I restore the feature that added the second box
    Then no feature should be flagged
    When I delete the move feature
    Then the timeline should still hold 1 features

  Scenario: Undo of a timeline edit restores the previous timeline
    Given a box with 6 faces and no selection
    And the box is moved by 10 mm along X and then renamed "Crate"
    When I change the move to 25 mm along X
    And I undo
    Then the box should be at 10 mm along X
    And the move feature should have the delta 10 mm along X

  Scenario: Direct modelling records the timeline, parametric mode shows it
    Given a new empty document
    Then the timeline should be hidden
    When I switch the document to parametric modelling
    Then the timeline should be shown
