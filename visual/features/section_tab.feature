# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
Feature: The Section tab cuts and slices the model as the BDD suite says
  Visual versions of scenarios of the BDD suite (features/section_rendering.feature,
  features/section_planes.feature, features/selection_slabs.feature,
  features/accessibility.feature): the same behaviour, clicked in the window. Each scenario
  names the BDD scenario it was translated from.

  How a section mode draws the model can only be seen (@visual); which mode is on, what the 3D
  view announces and which section planes exist can also be read as text (@visual @text).

  Background:
    Given SketchLinux shows the sample "box" on the "section" tab

  @visual @text
  Scenario: Each section mode draws the box its own way
    Translated from features/section_rendering.feature: How each section mode draws the object
    Translated from features/accessibility.feature: The section mode and the slab are announced

    When I click "the Highlight button"
    Then the screen should show "the slab around the sketch plane highlighted on the box, the Highlight button pressed, and the 3D view announcing the section mode Highlight"
    When I click "the X-ray button"
    Then the screen should show "the box drawn see-through outside the slab, the X-ray button pressed"
    When I click "the Cut button"
    Then the screen should show "the box cut at the slab, with a cap on the cut, the Cut button pressed"
    When I click "the Off button"
    Then the screen should show "the whole box drawn as at the start, the Off button pressed"
    And the sequence should follow the preferred behaviours

  @visual @text
  Scenario: Isolate works on its own, also with the section off
    Translated from features/section_rendering.feature: Isolate works on its own, whatever the section mode

    When I click "the Isolate button"
    Then the screen should show "only the slab of the box around the sketch plane drawn, the Isolate button pressed and the Off button still pressed"
    When I click "the Isolate button"
    Then the screen should show "the whole box drawn again, the Isolate button released"

  @visual
  Scenario: Cut mode caps the section
    Translated from features/section_rendering.feature: Cut mode caps the section

    When I click "the Cut button"
    Then the screen should show "the box cut open at the slab, the cut face closed by a cap of its own colour, no hole into the box"

  @visual @text
  Scenario: Slicing forward and back moves the slab
    Translated from features/selection_slabs.feature: Slicing through the model adds slice after slice
    Translated from features/selection_slabs.feature: The section slab is centred on the sketch plane and moves with it

    When I click "the Highlight button"
    And I click "the Slice forward button"
    Then the screen should show "the highlighted slab moved up the box by one section depth"
    When I click "the Slice back button"
    Then the screen should show "the highlighted slab back where it was"

  @visual @text
  Scenario: Adding a section plane shows its whole slab
    Translated from features/section_planes.feature: Adding a section plane shows its whole slab, on both sides of it
    Translated from features/accessibility.feature: A section plane is added on the plane chosen on the Plane tab

    When I click "the Add section plane button"
    Then the screen should show "a section plane added on the floor plan, its slab shown on both sides of it, and the new section plane named in the window"

  @visual @text
  Scenario: Slicing the model into section planes
    Translated from features/section_planes.feature: Slicing the model into section planes one section depth apart
    Translated from features/accessibility.feature: The Section tab slices the model into section planes

    When I click "the Slice into planes button"
    Then the screen should show "a series of section planes through the box, one section depth (1 mm) apart, and no error message"
    When I click "the Undo button"
    Then the screen should show "the section planes gone again in one step"

  @text
  Scenario: A new document's section is one of its unit deep
    Translated from features/section_planes.feature: A new document's section is one of its unit deep

    Then the screen should show "the Depth field showing 1 mm"
