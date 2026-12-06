# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section display modes highlight operations inside the object
  As a designer
  I want to see what happens inside my object in the slab I am working on
  So that I can select and edit inner regions precisely

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density
    And a section slab at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and depth 4 mm

  Scenario Outline: How each section mode draws the object
    When I choose the section display mode "<mode>"
    Then faces above the slab should be drawn <above>
    And faces inside the slab should be drawn <inside>
    And faces below the slab should be drawn <below>

    Examples:
      | mode      | above       | inside      | below       |
      | off       | normal      | normal      | normal      |
      | highlight | dimmed      | highlighted | dimmed      |
      | x-ray     | translucent | highlighted | translucent |
      | cut       | hidden      | highlighted | normal      |
      | slab      | hidden      | highlighted | hidden      |

  @undoable
  Scenario: The section outline follows the cut
    When I choose the section display mode "slab"
    Then the section outline should consist of 2 closed polylines
    And each polyline should have a length within 0.5 % of 125.66 mm

  @pending
  Scenario: The active operation is highlighted inside the object
    Given the section display mode is "x-ray"
    And a soft selection inside the slab with inner radius 5 mm and outer radius 15 mm
    When I start moving the selection along the frame's N axis
    Then the affected vertices should be drawn in the see-through highlight pass
    And their highlight should show their soft-selection weights

  @pending @undoable
  Scenario: Selections from earlier slab positions stay visible
    Given I select all points in the slab
    When I move the slab to height 80 mm
    Then the points selected at height 50 mm should be drawn with the "selected elsewhere" marker

  @pending
  Scenario: Picking reaches the inside in Slab mode
    Given the section display mode is "slab"
    When I click on the cylinder axis at height 50 mm from the Front view
    Then an element inside the slab should be picked, not the outer wall in front of it

  @render
  Scenario: Cut mode caps the section
    When I choose the section display mode "cut"
    Then the viewport should match the reference image "cylinder-cut.png"
