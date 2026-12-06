# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M1 @core
Feature: Metric and US customary units
  As a designer in Europe or in the United States
  I want to type and read lengths in my own units
  So that I never have to convert by hand

  Scenario Outline: Typed lengths are converted to millimetres
    When I enter the length "<text>" with the default unit "<unit>"
    Then the length should be <mm> mm

    Examples:
      | text      | unit | mm     |
      | 25.4 mm   | mm   | 25.4   |
      | 2,5 cm    | mm   | 25     |
      | 0.5 m     | mm   | 500    |
      | 1 in      | mm   | 25.4   |
      | 1 1/2"    | in   | 38.1   |
      | 3' 6"     | ft   | 1066.8 |
      | 3 ft 6 in | mm   | 1066.8 |
      | 12        | in   | 304.8  |
      | 5 cali    | mm   | 127    |

  Scenario Outline: Lengths are shown in the chosen unit and language
    When I format 1066.8 mm in "<unit>" for the "<language>" language
    Then the text should be "<text>"

    Examples:
      | unit | language | text       |
      | mm   | en       | 1066.8 mm  |
      | cm   | pl       | 106,68 cm  |
      | m    | en       | 1.07 m     |
      | in   | en       | 42 in      |
      | ft   | en       | 3' 6"      |

  @i18n
  Scenario: Text that is not a length is refused
    When I enter the length "two metres" with the default unit "mm"
    Then I should see the message "Not a length"

  @undoable
  Scenario: The document keeps its units
    Given a new empty document
    When I set the document units to "in"
    Then the document units should be "in"
    And the length "2" typed without a unit should be 50.8 mm
