# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M2
Feature: Autosave and crash recovery
  As a designer
  I want my work saved in the background
  So that a crash never costs me more than a few edits

  Scenario: After a crash the next start recovers the work
    Given a second SketchLinux that autosaves after every edit
    And in it a box is added and moved by 10 mm along X
    When that SketchLinux is killed
    Then its autosave should be listed
    And recovering it should give the same state hash with unsaved changes

  Scenario: A clean save removes the autosave
    Given a second SketchLinux that autosaves after every edit
    And in it a box is added and moved by 10 mm along X
    When it saves the document
    Then it should leave no autosave behind
