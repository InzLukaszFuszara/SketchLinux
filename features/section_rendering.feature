# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section display modes highlight operations inside the object
  As a designer
  I want to see what happens inside my object in the slab I am working on
  So that I can select and edit inner regions precisely

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density
    And the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm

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
  Scenario: Isolate works on its own, whatever the section mode
    Given the section display mode is "off"
    When I isolate the slab
    Then the section should be shown in the mode "off"
    And faces above the slab should be drawn hidden
    And faces inside the slab should be drawn highlighted
    And faces below the slab should be drawn hidden
    When I choose the section display mode "x-ray"
    Then the slab should be isolated
    And faces above the slab should be drawn hidden
    When I stop isolating the slab
    Then the section should be shown in the mode "x-ray"
    And faces above the slab should be drawn translucent

  @undoable
  Scenario: The section outline follows the cut
    When I choose the section display mode "slab"
    Then the section outline should consist of 2 closed polylines
    And each polyline should have a length within 0.5 % of 125.66 mm

  Scenario: The active operation is highlighted inside the object
    Given the section display mode is "x-ray"
    And the points of the cylinder at height 50 mm are selected
    When I start moving the selection along the frame's N axis
    Then the selected points should be drawn in the see-through highlight pass
    And each should be shown 5 mm further along the frame's N axis

  Scenario: Ending the move preview leaves the model as it was
    Given the points of the cylinder at height 50 mm are selected
    And I start moving the selection along the frame's N axis
    When I end the move preview
    Then no move should be previewed
    And the model should be unchanged by the preview

  @undoable
  Scenario: Selections from earlier slab positions stay visible
    Given I select all points in the slab
    When I move the sketch plane to height 80 mm
    Then the points selected at height 50 mm should be drawn with the "selected elsewhere" marker
    And the slab at height 50 mm should be shown as a ghost

  Scenario: An isolated slab shows no ghosts of earlier slab positions
    Given I select all points in the slab
    And I isolate the slab
    When I move the sketch plane to height 80 mm
    Then the points selected at height 50 mm should be drawn with the "selected elsewhere" marker
    And no earlier slab should be shown as a ghost
    When I choose the section display mode "highlight"
    And I stop isolating the slab
    Then the slab at height 50 mm should be shown as a ghost

  @render
  Scenario: The see-through pass draws the moved selection
    Given the section display mode is "x-ray"
    And the points of the cylinder at height 50 mm are selected
    When I start moving the selection along the frame's N axis
    Then the viewport should match the reference image "cylinder-see-through-move.png"

  @render
  Scenario: Selected-elsewhere markers and the ghost of the earlier slab
    Given the section display mode is "highlight"
    And I select all points in the slab
    When I move the sketch plane to height 80 mm
    Then the viewport should match the reference image "cylinder-selected-elsewhere.png"

  Scenario: Picking reaches the inside in Slab mode
    Given the section display mode is "slab"
    And the camera looks at the model from "Top Front"
    When I click on the far wall of the cylinder at height 50 mm
    Then an element inside the slab should be picked, not the outer wall in front of it

  Scenario: Without a section the same click hits the near wall
    Given the section display mode is "off"
    And the camera looks at the model from "Top Front"
    When I click on the far wall of the cylinder at height 50 mm
    Then the outer wall in front of the slab should be picked

  Scenario Outline: The GPU section outline agrees with the CPU reference
    Given the section display mode is "<mode>"
    When I turn the sketch plane to vector <vector>
    Then the GPU and CPU section outlines should agree within 0.5 % in length

    Examples:
      | mode  | vector                  |
      | slab  | 0 % X, 0 % Y, 0 % Z     |
      | cut   | 0 % X, 0 % Y, 30 % Z    |
      | x-ray | -100 % X, -100 % Y, 0 % Z |

  @render
  Scenario: Cut mode caps the section
    # The cylinder is closed: its cut is capped with the hatched section fill.
    When I choose the section display mode "cut"
    Then the viewport should match the reference image "cylinder-cut.png"
