# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M10 @pending
Feature: Modelling tools work in the percent-offset tool frame
  As a designer
  I want Extrude, Revolve, Array and every other modelling tool to use a POV frame
  So that I can model in any direction as precisely as I sketch

  Scenario: Extrude goes straight out of the sketch plane by default
    Given a closed circle of radius 5 mm centred at (0, 0, 0) on the floor plan
    When I extrude the circle by 30 mm
    Then the result should be a solid with volume approximately 2356.19 mm³
    And the centre of its top face should be at (0, 0, 30)

  Scenario: Oblique extrude along a typed POV
    Given a closed circle of radius 5 mm centred at (0, 0, 0) on the floor plan
    And the tool frame vector is 0 % X, 0 % Y, 100 % Z
    When I extrude the circle by 10 mm
    Then the centre of its top face should be approximately at (-7.0711, 0, 7.0711)
    And the solid's volume should be approximately 555.36 mm³

  Scenario: Picking a face gives its canonical POV
    Given a solid with a face tilted 45° rising towards +X
    When I pick that face as the tool frame source
    Then the tool frame vector should be 0 % X, 0 % Y, 100 % Z

  Scenario: Revolve about the N axis of the tool frame
    Given a closed rectangle from (0, 0, 0) to (10, 0, 20) on the Front plane
    And the tool frame vector is 0 % X, 0 % Y, 0 % Z with origin (0, 0, 0)
    When I revolve the rectangle by 360°
    Then the result should be a cylinder of radius 10 mm and height 20 mm
    And its volume should be approximately 6283.19 mm³

  Scenario: Circular array about a POV axis
    Given a point at (10, 0, 0)
    And the tool frame vector is -100 % X, -100 % Y, 0 % Z with origin (0, 0, 0)
    When I create a circular array of 6 copies over 360°
    Then all copies should lie in the plane y = 0 at a distance of 10 mm from the origin

  @undoable
  Scenario: A locked frame survives tool switches
    Given the tool frame vector is 0 % X, 0 % Y, 50 % Z and the frame is locked
    When I switch from the move tool to the extrude tool and then to the revolve tool
    Then the tool frame vector should still be 0 % X, 0 % Y, 50 % Z
