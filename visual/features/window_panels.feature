# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The side panels, the header bar and the units behave as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/accessibility.feature,
  features/units.feature, features/undo.feature, features/component_library.feature,
  features/timeline.feature, features/delete_selection.feature): the same behaviour, clicked in
  the window. Each scenario names the BDD scenario it was translated from.

  Panels, buttons and their texts are read as text (@text); a part placed from the library is
  also seen (@visual @text).

  @text
  Scenario: Typed lengths are shown in the document's unit
    Translated from features/units.feature: Lengths are shown in the chosen unit and language
    Translated from features/accessibility.feature: The position of the plane is shown in the document's unit

    Given SketchLinux shows the sample "box" on the "plane" tab, in "cm"
    When I type "12" into "the X field of the Position group"
    Then the screen should show "the X field showing 12 cm, and the lengths in the window in centimetres"

  @text
  Scenario: Nothing to undo at the start
    Translated from features/undo.feature: Nothing to undo

    Given SketchLinux shows the sample "box" on the "view" tab
    When I click "the Undo button"
    Then the screen should show "the box unchanged with 8 vertices, 12 edges and 12 faces, and no error message"

  @text
  Scenario: The outliner, the history and the library panels
    Translated from features/accessibility.feature: The outliner, the selection history, the library and the timeline are accessible

    Given SketchLinux shows the sample "box" on the "view" tab
    When I click "the Outliner panel tab"
    Then the screen should show "the Outliner listing the object Box"
    When I click "the History panel tab"
    Then the screen should show "the History panel, with no selection step yet"
    When I click "the Library panel tab"
    Then the screen should show "the Library panel with categories of parts and a search field"
    When I click "the Properties panel tab"
    Then the screen should show "the Properties panel again, with Nothing selected"

  @text
  Scenario: The Delete tool is only on the Modify tab
    Translated from features/delete_selection.feature: The Delete tool is on the Modify tab only

    Given SketchLinux shows the sample "box" on the "view" tab
    When I click "the Select tab"
    Then the screen should show "the Select tab without a Delete button"
    When I click "the Modify tab"
    Then the screen should show "the Modify tab with a Delete button"
