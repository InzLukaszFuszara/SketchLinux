# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section slabs in the universal selection
  As a designer
  I want to pick elements slice by slice inside a slab of given depth around the sketch plane
  So that I can build precise selections in dense 3D models

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  Scenario: The section slab is centred on the sketch plane and moves with it
    When I place the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 30 % Z and a section slab of depth 4 mm
    Then the slab should be centred on the sketch plane with its normal
    When I move the sketch plane's origin to 5, 0, 70
    Then the slab should be centred on the sketch plane with its normal
    When a script tries to place the slab apart from the plane
    Then the script should be told that the section lies on the active plane

  Scenario: In the section scope a script's box picks only what lies in the slab, which is isolated
    Given the camera looks at the model from "Front"
    And the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    When I choose the selection scope "in section"
    Then the section should be shown in the mode "highlight"
    And the slab should be isolated
    When I select points with a box over the whole view
    Then every selected point should lie between height 48 mm and 52 mm
    When I choose the selection scope "free"
    Then the section should be shown in the mode "off"
    And the slab should not be isolated
    When I select points with a box over the whole view
    Then the selected points should not all lie in the slab

  Scenario: Going back to the free scope turns the section view off and keeps the selection
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    When I choose the selection scope "in section"
    And I select all points the scope reaches
    Then exactly the points in the slab should be selected
    When I choose the selection scope "free"
    Then the section should be shown in the mode "off"
    And the slab should not be isolated
    And exactly the points in the slab should be selected
    When I invert the selection
    Then exactly the points outside the slab should be selected

  Scenario: Choosing the free scope when it is already chosen leaves the section view
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And the section display mode is "cut"
    When I choose the selection scope "free"
    Then the section should be shown in the mode "cut"

  Scenario: In the free scope All reaches only what the cut leaves in the view, and Invert everything else
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And the section display mode is "cut"
    When I select all points the scope reaches
    Then exactly the points up to height 52 mm should be selected
    When I invert the selection
    Then exactly the points above height 52 mm should be selected

  Scenario: A section plane's slab limits the free scope, and the selection outlives switching planes
    Given the section depth is 4 mm
    And a section plane "Low" at height 30 mm with vector 0 % X, 0 % Y, 0 % Z
    And a section plane "High" at height 70 mm with vector 0 % X, 0 % Y, 0 % Z
    When I switch on the section plane "Low"
    And I select all points the scope reaches
    Then every selected point should lie between height 28 mm and 32 mm
    When I switch on the section plane "High"
    Then every selected point should lie between height 28 mm and 32 mm
    When I add all points the scope reaches
    Then the selected points should lie at heights from 28 mm to 32 mm and from 68 mm to 72 mm
    When I switch off the section plane "High"
    Then the selected points should lie at heights from 28 mm to 32 mm and from 68 mm to 72 mm

  Scenario: Points hidden by a tag are not picked by All in the free scope
    Given a box tagged "Hidden" that is hidden
    When I select all points the scope reaches
    Then only points of the cylinder should be selected

  Scenario: With no filter a box picks the objects it reaches
    Given the camera looks at the model from "Front"
    And nothing is selected and no kind is filtered
    When I drag a box over the whole view
    Then the selection should be the cylinder object

  Scenario: In the section scope Invert selects everything that is not selected, also outside the slab
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    When I choose the selection scope "in section"
    And I select all points the scope reaches
    And I invert the selection
    Then exactly the points outside the slab should be selected

  Scenario: Selecting points in a slab of given depth
    When I place the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And I select all points in the slab
    Then every selected point should lie between height 48 mm and 52 mm
    And no point outside the slab should be selected

  @undoable @persist
  Scenario: The selection is kept between slab rotations
    Given the sketch plane at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and a section slab of depth 4 mm
    And I select all points in the slab
    When I turn the sketch plane to vector -100 % X, -100 % Y, 0 % Z
    And I add all points in the slab to the selection
    And I store the selection as the set "Slab picks"
    Then the selection should contain the points of both slab positions
    And the selection history should list 2 steps

  Scenario: Subtracting a slab from the stored selection
    Given all points of the cylinder are selected
    When I place the sketch plane at height 5 mm with a section slab of depth 10 mm
    And I subtract all points in the slab from the selection
    Then no selected point should lie below height 10 mm

  @M4 @pending
  Scenario: A slab works as a band on a flat sketch
    Given a sketch on the floor plan with 50 curve nodes spread along X from 0 to 49 mm
    When I place the sketch plane at origin (20, 0, 0) with vector -100 % X, 0 % Y, -100 % Z and a section slab of depth 5 mm
    And I select all nodes in the slab
    Then exactly the nodes with X between 17.5 mm and 22.5 mm should be selected

  @undoable
  Scenario: Slicing through the model adds slice after slice
    When I place the sketch plane at height 5 mm with a section slab of depth 10 mm
    And I select all points in the slab
    And I slice through the model 2 times, adding the points of each slice
    Then the slab and the sketch plane should be at height 25 mm
    And every selected point should lie between height 0 mm and 30 mm
    And the selection history should list 3 steps

  @undoable
  Scenario: The slab follows the view and isolates its contents
    Given the camera looks at the model from "Front"
    And the section display mode is "highlight"
    When I turn the slab to follow the view
    And I isolate the slab
    Then the slab normal and the sketch plane's normal should be the camera's back axis
    And faces above the slab should be drawn hidden
    And faces inside the slab should be drawn highlighted
