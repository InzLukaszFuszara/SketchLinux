# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M1
Feature: Rendering the 3D object and orbiting it with a quaternion trackball
  As a designer
  I want to see my object in 3D and turn it like in other 3D graphics programs
  So that I can inspect it from any side without the view flipping

  Background:
    Given the sample torus is open
    And the camera looks at the origin from the Front view

  @render
  Scenario: The 3D object is rendered in the main window
    Then the viewport should match the reference image "torus-front.png"

  Scenario: A drag on the trackball rotates by the angle between the sphere points
    When I drag from the viewport centre horizontally by 70.71 % of the trackball radius
    Then the camera should have orbited by 45° about the view's vertical axis

  Scenario: Returning to the press point restores the view exactly
    When I drag in a circle and release at the point where I pressed
    Then the camera orientation should equal the orientation before the drag

  Scenario: Orbiting over the top never flips the view
    When I orbit upwards in 36 keyboard steps of 10°
    Then the camera orientation should equal the starting orientation within 1e-9
    And the view's up axis should never change by more than 10.5° between two steps

  Scenario: The camera quaternion stays a unit quaternion
    When I perform 10000 random trackball drags
    Then the camera quaternion length should be 1 within 1e-12

  Scenario: Standard views are reached by slerp
    When I click the "Top" face of the navigation cube
    Then halfway through the animation the camera orientation should equal slerp(Front, Top, 0.5)
    And at the end the camera should look straight down at the floor plan

  Scenario: Zooming keeps the point under the cursor
    When I zoom in by a factor of 1.8 at pixel (620, 150)
    Then the point that was under the cursor should still be at pixel (620, 150)

  Scenario: Zooming in and out again restores the view
    When I zoom in by a factor of 1.8 at pixel (620, 150)
    And I zoom in by a factor of 0.5556 at pixel (620, 150)
    Then the camera distance should be within 0.1 % of the distance before zooming

  @pending @ui
  Scenario: Reduced motion switches views instantly
    Given the system asks for reduced motion
    When I click the "Top" face of the navigation cube
    Then the camera should look straight down at the floor plan immediately

  Scenario: Turntable mode keeps Z up
    Given the orbit mode is "turntable"
    When I perform 100 random trackball drags
    Then the view's up axis should stay in the plane spanned by the world Z axis and the view direction

  @pending
  Scenario: Orbit pivots around the point under the cursor
    When I press the middle button over the top of the torus and drag
    Then the point of the torus under the cursor should stay at the same place on screen
