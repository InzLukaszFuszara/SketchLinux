# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3
Feature: Section slabs in the universal selection
  As a designer
  I want to pick elements slice by slice inside a slab of given depth
  So that I can build precise selections in dense 3D models

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  Scenario: Selecting points in a slab of given depth
    When I place a section slab at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and depth 4 mm
    And I select all points in the slab
    Then every selected point should lie between height 48 mm and 52 mm
    And no point outside the slab should be selected

  @undoable @persist
  Scenario: The selection is kept between slab rotations
    Given a section slab at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and depth 4 mm
    And I select all points in the slab
    When I rotate the slab to vector -100 % X, -100 % Y, 0 % Z
    And I add all points in the slab to the selection
    And I store the selection as the set "Slab picks"
    Then the selection should contain the points of both slab positions
    And the selection history should list 2 steps

  Scenario: Subtracting a slab from the stored selection
    Given all points of the cylinder are selected
    When I place a section slab at height 0 mm with depth 10 mm in mode "in front"
    And I subtract all points in the slab from the selection
    Then no selected point should lie below height 10 mm

  @M4 @pending
  Scenario: A slab works as a band on a flat sketch
    Given a sketch on the floor plan with 50 curve nodes spread along X from 0 to 49 mm
    When I place a section slab at origin (20, 0, 0) with vector -100 % X, 0 % Y, -100 % Z and depth 5 mm
    And I select all nodes in the slab
    Then exactly the nodes with X between 17.5 mm and 22.5 mm should be selected

  @undoable
  Scenario: Slicing through the model adds slice after slice
    When I place a section slab at height 0 mm with depth 10 mm in mode "in front"
    And I select all points in the slab
    And I slice through the model 2 times, adding the points of each slice
    Then the slab should be at height 20 mm
    And every selected point should lie between height 0 mm and 30 mm
    And the selection history should list 3 steps

  @undoable
  Scenario: The slab follows the view and isolates its contents
    Given the camera looks at the model from "Front"
    And the section display mode is "highlight"
    When I turn the slab to follow the view
    And I isolate the slab
    Then the slab normal should be the camera's back axis
    And faces above the slab should be drawn hidden
    And faces inside the slab should be drawn highlighted
