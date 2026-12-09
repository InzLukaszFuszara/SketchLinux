# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section planes show their slab and export their outline
  As a designer
  I want to keep named cuts through my object and switch between them
  So that I can look inside it and draw from its sections

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  @undoable @persist
  Scenario: Adding a section plane shows its whole slab, on both sides of it
    When I add a section plane "Middle" at height 50 mm with vector 0 % X, 0 % Y, 0 % Z
    Then the document should list the section plane "Middle"
    And the section plane "Middle" should be active
    And faces above the slab should be drawn hidden
    And faces inside the slab should be drawn highlighted
    And faces below the slab should be drawn hidden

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

  Scenario: Switching section planes draws their slabs, also with a section mode on
    Given a section plane "Low" at height 30 mm with vector 0 % X, 0 % Y, 0 % Z
    And a section plane "High" at height 70 mm with vector 0 % X, 0 % Y, 0 % Z
    And the section display mode is "highlight"
    When I switch on the section plane "Low"
    Then the view should draw the slab from 29.5 mm to 30.5 mm in the mode "highlight"
    When I switch on the section plane "High"
    Then the view should draw the slab from 69.5 mm to 70.5 mm in the mode "highlight"
    When I switch off the section plane "High"
    Then the view should draw the slab of the sketch plane in the mode "highlight"

  Scenario: A section plane keeps its own depth when it is switched on
    Given the section depth is 4 mm
    And a section plane "Thick" at height 40 mm with vector 0 % X, 0 % Y, 0 % Z
    And the section depth is 1 mm
    When I switch off the section plane "Thick"
    And I switch on the section plane "Thick"
    Then the view should draw the slab from 38 mm to 42 mm in the mode "slab"
    And faces inside the slab should be drawn highlighted
    When I choose the section display mode "x-ray"
    Then the view should draw the slab from 38 mm to 42 mm in the mode "x-ray"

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

  @undoable @persist
  Scenario: Slicing the model into section planes one section depth apart
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    When I slice the model into section planes
    Then the section planes should lie where the oracle puts a series 4 mm apart through the model
    And there should be 25 section planes from height 2 mm to 98 mm
    And their slabs should cover the model from 0 mm to 100 mm
    And no section plane should be active
    And every section plane should record the sketch plane's angles and size and the depth 4 mm

  Scenario: A tilted sketch plane slices the model across
    Given the sketch plane at height 50 mm with vector 100 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    When I slice the model into section planes "10 mm" apart
    Then the section planes should lie where the oracle puts a series 10 mm apart through the model
    And every section plane should be parallel to the sketch plane

  @undoable @persist
  Scenario: A section plane records the plane it was made on
    Given the sketch plane at height 50 mm turned by 30° X, 0° Y, 45° Z and 120 mm wide and 80 mm high
    And the section depth is 6 mm
    When I add a section plane "Tilted" on the sketch plane
    Then the section plane "Tilted" should pass through (0, 0, 50)
    And the section plane "Tilted" should record the angles 30°, 0°, 45°, the size 120 mm × 80 mm and the depth 6 mm

  Scenario: The slabs of a series cover a model that ends between two planes
    Given the sketch plane at height 20 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 30 mm
    When I slice the model into section planes
    Then there should be 5 section planes from height -10 mm to 110 mm
    And their slabs should cover the model from 0 mm to 100 mm

  Scenario: A new document's section is one of its unit deep
    Given a new empty document in "cm"
    Then the section depth should be 10 mm

  Scenario: A series of more than 1000 planes is refused
    When I try to slice the model into section planes "0.05 mm" apart
    Then I should see the message "That would be more than 1000 section planes: make the section deeper"
    And there should be no section planes
