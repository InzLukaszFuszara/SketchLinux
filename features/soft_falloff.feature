# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Soft-selection falloff
  As a designer
  I want a soft selection that is sharp in the centre and fades towards its edge
  So that I can shape organic forms without moving single points

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  Scenario: Full strength inside the inner radius, nothing beyond the outer one
    When I set a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    Then every point within 10 mm of the centre should have weight 1
    And every point farther than 30 mm from the centre should have weight 0
    And the weights should decrease monotonically with the distance from the centre
    And every weight should match the oracle

  Scenario Outline: Each profile fades as its formula says
    When I set a soft selection centred at (20, 0, 50) with inner radius "5 mm" and outer radius "25 mm"
    And I choose the falloff profile "<profile>"
    Then every weight should match the oracle

    Examples:
      | profile    |
      | smoothstep |
      | cosine     |
      | gaussian   |
      | linear     |
      | constant   |

  Scenario: An ellipsoid falloff along the axes of a tilted sketch plane
    When I set a soft selection centred at (20, 0, 50) with inner radius "5 mm" and outer radius "15 mm"
    And I tilt the sketch plane to vector 0 % X, 0 % Y, 100 % Z and give the falloff axis factors (1, 1, 3)
    Then the falloff axes should be the sketch plane's
    And every weight should match the oracle
    And the point 30 mm above the centre along the tilted normal direction should be weighted more than the point 30 mm along its first axis
    When a script tries to tilt the falloff frame on its own
    Then the script should be told that the falloff frame is the active plane's

  @render
  Scenario: The heat map shows the weights through the model, with the radius rings
    When I set a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    Then the viewport should match the reference image "cylinder-soft-heat.png"

  @undoable @persist
  Scenario: Changing the profile and the radii is one undoable step on the timeline
    Given a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    When I choose the falloff profile "cosine"
    And I change the outer radius to "4 cm"
    Then the soft selection should use the profile "cosine" with radii 10 mm and 40 mm
    And the last timeline feature should be "set_soft_selection"

  Scenario: Radii typed as a percentage of the plane's 100 %
    Given the scale of 100 % of the active plane is "200 mm"
    When I set a soft selection centred at (20, 0, 50) with inner radius "5 %" and outer radius "25 %"
    Then the soft selection should use the profile "smoothstep" with radii 10 mm and 50 mm

  Scenario: The soft selection is centred on the selection
    Given the points of the cylinder at height 50 mm are selected
    When I centre the soft selection on the selection with outer radius "20 mm"
    Then the soft selection centre should be the mean of the selected points
    And only points of the cylinder should be weighted

  @i18n
  Scenario: Inner radius larger than the outer one is refused
    Given a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    When I try to change the inner radius to "50 mm"
    Then I should see the message "Soft selection needs 0 ≤ inner radius ≤ outer radius and positive axis factors"
    And the soft selection should use the profile "smoothstep" with radii 10 mm and 30 mm

  Scenario: The soft selection is turned off and back on with undo
    Given a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    When I turn the soft selection off
    Then there should be no soft selection
    When I undo
    Then the soft selection should have outer radius 30 mm

  Scenario: While a section is shown the radius rings are drawn on the active plane
    Given a soft selection centred at (20, 0, 50) with inner radius "10 mm" and outer radius "30 mm"
    When I move the sketch plane to height 40 mm
    And I choose the section display mode "cut"
    Then the outer ring should be drawn about (20, 0, 40) where the falloff cuts the plane
    And the inner ring should not be drawn, for the plane only touches it
    When I choose the section display mode "off"
    Then the outer ring should be drawn about (20, 0, 50) with radius 30 mm
