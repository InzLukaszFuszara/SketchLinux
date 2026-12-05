# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M3 @pending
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
    Then the selection should contain the points of both slab positions
    And the selection history should list 2 steps

  Scenario: Subtracting a slab from the stored selection
    Given all points of the cylinder are selected
    When I place a section slab at height 0 mm with depth 10 mm in mode "in front"
    And I subtract all points in the slab from the selection
    Then no selected point should lie below height 10 mm

  Scenario: A slab works as a band on a flat sketch
    Given a sketch on the floor plan with 50 curve nodes spread along X from 0 to 49 mm
    When I place a section slab at origin (20, 0, 0) with vector -100 % X, 0 % Y, -100 % Z and depth 5 mm
    And I select all nodes in the slab
    Then exactly the nodes with X between 17.5 mm and 22.5 mm should be selected
