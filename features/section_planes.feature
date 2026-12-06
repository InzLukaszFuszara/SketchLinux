# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section planes cut the view and export their outline
  As a designer
  I want to keep named cuts through my object and switch between them
  So that I can look inside it and draw from its sections

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  @undoable @persist
  Scenario: Adding a section plane cuts the view above it
    When I add a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    Then the document should list the section plane "Middle"
    And the section plane "Middle" should be active
    And faces above the slab should be drawn hidden
    And faces below the slab should be drawn normal

  @undoable @persist
  Scenario: Switching section planes on and off
    Given a section plane "Low" at height 30 mm with vector 0 % X, 0 % Y, 0 % Z
    And a section plane "High" at height 70 mm with vector 0 % X, 0 % Y, 0 % Z
    When I switch on the section plane "Low"
    Then the section plane "Low" should be active
    And the section plane "High" should not be active
    When I switch off the section plane "Low"
    Then no section plane should be active
    And faces above the slab should be drawn normal

  @undoable @persist
  Scenario: Moving a section plane
    Given a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    When I move the section plane "Middle" to height 80 mm
    Then the section plane "Middle" should pass through height 80 mm

  @undoable
  Scenario: Exporting the outline of a section plane
    When I add a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    And I export the outline of the section plane "Middle" to SVG
    Then the outline should consist of 1 closed polyline
    And each polyline should have a length within 0.5 % of 125.66 mm
    And the SVG file should hold 1 closed outline in millimetres

  @undoable
  Scenario: A tilted section plane cuts an ellipse
    When I add a section plane "Tilted" at height 50 mm with vector 0 % X, 50 % Y, 0 % Z
    Then the outline of the section plane "Tilted" should consist of 1 closed polyline
    And each polyline should be longer than 125.66 mm

  @undoable
  Scenario: Removing the active section plane restores the full view
    Given a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    When I remove the section plane "Middle"
    Then no section plane should be active
    And faces above the slab should be drawn normal

  @render
  Scenario: The view of a section plane
    Given a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    Then the viewport should match the reference image "cylinder-section-plane.png"

  @M4 @pending
  Scenario: The outline is exported as curves on the section plane
    Given a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    When I export the outline of the section plane "Middle" as curves
    Then 2 closed curves should lie on the section plane "Middle"
