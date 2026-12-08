# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Component library
  As a designer
  I want a library of ready parts and my own folders of parts
  So that I can furnish a model without drawing every chair

  Background:
    Given a new empty document

  Scenario: The bundled library holds 100 parts in 7 categories
    Then the library should list 100 bundled parts
    And the library should have the categories "Furniture", "Kitchen", "Food", "Household", "Garden and nature", "Vehicles" and "Buildings and street"
    And the category "Furniture" should hold 18 parts

  @i18n
  Scenario Outline: The library is searched in the interface language
    When I search the library for "<text>"
    Then the library should show the part "<part>"

    Examples:
      | text  | part  |
      | Chair | Chair |
      | cup   | Cup   |

  @i18n
  Scenario: Parts and categories are named in the interface language
    When I search the library for the translated name of "Teapot"
    Then the library should show the part "Teapot" with its translated name
    When I search the library for the translated name of "Vehicles"
    Then the library should show 9 parts, all in the category "Vehicles"

  @undoable @persist
  Scenario: An inserted part is a component standing on the active plane
    When I insert the library part "Chair" at (100, 50, 0)
    Then the document should hold a component "Chair" from the library part "furniture/chair"
    And the component should stand on the active plane centred at (100, 50, 0)
    And the component should be selected

  @undoable
  Scenario: A part inserted again reuses its definition
    When I insert the library part "Chair" at (0, 0, 0)
    And I insert the library part "Chair" at (100, 0, 0)
    Then the document should hold 2 instances of one definition from "furniture/chair"

  @undoable
  Scenario: A part inserted on a tilted plane turns with the plane
    Given the library part "Brick" stands on the floor plan at (0, 0, 0)
    And a plane "Ramp" with vector 0 % X, 100 % Y, 0 % Z
    And I make the plane "Ramp" active
    When I insert the library part "Brick" at the plane's origin
    Then the new brick should be the first brick turned into the plane "Ramp"

  Scenario: Parts from a folder of my own
    Given a folder of my own with a part "garden/bird_house.skl"
    When I add the folder to the library
    Then the library should show the part "Bird house" in the category "Garden and nature"
    When I insert the library part "Bird house" at (0, 0, 0)
    Then the document should hold a component "Bird house" from my folder
    When I remove the folder from the library
    Then the library should not show the part "Bird house"

  @i18n
  Scenario: A damaged file in my folder is refused with a message
    Given a folder of my own with a damaged part "broken.skl"
    When I add the folder to the library
    And I try to insert the library part "Broken"
    Then I should see the message "The file is not a SketchLinux document"
    And the document should be empty

  @i18n
  Scenario: A folder that does not exist is refused
    When I try to add the folder "/no/such/folder" to the library
    Then I should see the message "The folder does not exist"
