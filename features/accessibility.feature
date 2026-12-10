# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
@M1 @a11y
Feature: Every control can be used with a screen reader and the keyboard
  As a designer who uses Orca or works without a mouse
  I want every control of SketchLinux to have a name and to be reachable with the keyboard
  So that I can use the whole program (ROADMAP §5.5)

  Scenario Outline: Every control of the main window has an accessible name
    When the main window opens in "<locale>" at 1280 × 860 px
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And every ribbon button should have a tooltip

    Examples:
      | locale |
      | en     |
      | pl     |

  Scenario Outline: Every tab of the ribbon has accessible controls
    When the main window opens on the "<tab>" tab
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And the captions of the ribbon buttons should make one line

    Examples:
      | tab     |
      | view    |
      | plane   |
      | section |
      | select  |
      | modify  |

  Scenario Outline: Dialogs have accessible controls
    When the main window opens with the action "<action>"
    Then every control should have an accessible name
    And every control should be reachable with the keyboard

    Examples:
      | action              |
      | win.command-palette |
      | win.preferences     |
      | win.diagnostics     |
      | win.appearance      |
      | win.welcome         |

  Scenario: A message can be closed with a named button
    When the main window opens with the action "win.select-all,win.delete,win.undo"
    Then the texts of the report should include "Undone: Delete" and "Units: mm"
    And every control should have an accessible name

  Scenario Outline: The size of the floor grid is set in the preferences
    When the main window opens with the action "win.appearance" in "<locale>"
    Then there should be controls named "Grid and axes", "Floor grid spacing" and "Floor grid size"

    Examples:
      | locale |
      | en     |
      | pl     |

  Scenario: A narrow window keeps every control named
    When the main window opens in "en" at 560 × 800 px
    Then every control should have an accessible name
    And every control should be reachable with the keyboard

  @i18n
  Scenario: A phone-sized window has the tabs as a menu and a ribbon that scrolls with arrows
    When the main window opens at 360 × 640 px
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And the ribbon tabs should be a menu naming the "View" tab
    And the ribbon should offer the arrow "Scroll the ribbon right" but not "Scroll the ribbon left"

  Scenario: The empty document offers the component library
    When the main window opens without a document
    Then every control should have an accessible name
    And there should be controls named "Library", "Component library" and "Start on the empty floor plan"

  @M2
  Scenario Outline: The outliner, the selection history, the library and the timeline are accessible
    When the main window opens the reference file "v0-table.skl" on the "<panel>" panel with the timeline
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be a control named "<control>"
    And there should be a control named "Add body"
    And the timeline should show the newest feature first

    Examples:
      | panel    | control       |
      | outliner | Leg           |
      | history  | All           |
      | library  | Chair         |

  @M2
  Scenario Outline: A document named on the command line opens with its title
    When the main window opens the reference file "v0-table.skl" in "<locale>"
    Then the window title should name the document "v0-table"
    And every control should have an accessible name

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The plane tools and the gizmo can be used with a screen reader
    When the main window opens on the "plane" tab in "<locale>"
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be controls named "Look at plane", "Plane grid" and "Save plane"
    And the 3D view should describe the plane gizmo and its keyboard keys

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The Plane tab sets the position; the gizmo turns the plane
    When the main window opens on the "plane" tab in "<locale>"
    Then the position fields of the plane should show "0 mm", "0 mm" and "0 mm"
    And there should be no control named "Pick origin"
    And there should be no control named "Gizmo"
    And there should be no control named "Turn"
    And there should be no control named "Front"
    And there should be no control named "45° slope"
    And there should be no control labelled "Plane origin"
    And there should be no control labelled "Angle unit"
    And the plane should have no angle fields

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The position of the plane is shown in the document's unit
    When the main window opens on the "plane" tab in "<locale>" with the plane "<plane>"
    Then the position fields of the plane should show "<x>", "<y>" and "<z>"

    Examples:
      | locale | plane                | x       | y     | z      |
      | en     | origin 0; 0; 1 cm    | 0 mm    | 0 mm  | 10 mm  |
      | pl     | 12.5; 50; 100        | 12,5 mm | 50 mm | 100 mm |

  @M3
  Scenario: A new document starts in the unit chosen last time
    When the main window opens on the "view" tab after "cm" was chosen as the unit
    Then the units should be "cm"
    When the main window opens on the "plane" tab after "cm" was chosen as the unit
    Then the position fields of the plane should show "0 cm", "0 cm" and "0 cm"

  @M3
  Scenario: The Plane tab has no scale of 100 % and no tilt readout
    When the main window opens on the "plane" tab
    Then there should be no control labelled "Scale of 100 %"
    And there should be no control named "Tilt"

  @M3
  Scenario Outline: The angle unit chosen last time is on the View tab
    When the main window opens on the "view" tab in "<locale>" with the plane "angles 90; 0; 0" after "<unit>" was chosen as the angle unit
    Then the angle unit should be "<symbol>"

    Examples:
      | locale | unit | symbol |
      | en     | deg  | °      |
      | pl     | rad  | rad    |

  Scenario Outline: The section mode and the slab are announced
    When the main window opens on the "section" tab in "<locale>" with the section mode "<mode>"
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be controls named "Slice forward", "Follow view" and "Isolate"
    And there should be no control named "Select in slab"
    And there should be no control named "Slab"
    And the ribbon button "Isolate" should stand right after "Cut"
    And the 3D view should announce the section mode "<mode>" and the slab keys

    Examples:
      | locale | mode  |
      | en     | Cut   |
      | pl     | X-ray |

  Scenario: Isolating the slab with the section off is announced as the mode Off, isolated
    When the main window opens on the "section" tab in "en" with the section mode "Off+Isolate"
    Then the 3D view should announce the section mode "Off" with the slab isolated
    And the texts of the report should include "Section: Off, isolated" and "Units: mm"

  @M3
  Scenario Outline: The Select tab is reachable with a screen reader and has no soft selection
    When the main window opens on the "select" tab in "<locale>"
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be no control named "Box select"
    And there should be no control labelled "Outer radius"
    And there should be no control named "Soft selection"

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The tool frame widget is reachable with the keyboard and announced
    When the main window opens on the "modify" tab in "<locale>"
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be controls labelled "Tool frame source" and "Array"
    And the tool frame should have position fields for X, Y and Z
    And there should be no control labelled "Angle unit"
    And the tool frame should have no angle fields
    And there should be no control labelled "Tool frame vector"
    And there should be no control labelled "Tool frame scale of 100 %"
    And there should be controls named "Lock"
    And there should be controls named "Move", "Scale" and "Cut out"
    And there should be no control named "Rotate"
    And there should be controls named "Mirror", "Array" and "Copy"
    And the tool frame source should be described as "Frame: Active plane (0 mm; 0 mm; 0 mm · 0°; 0°; 0°)"

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The tool buttons of the Modify tab choose a tool without stopping the program
    # Pressing a button re-renders the view while the tool changes; this once aborted 0.3.0.
    When the main window opens on the "modify" tab and the buttons "<buttons>" are pressed
    Then the chosen tool should be "<tool>"
    And every control should have an accessible name

    Examples:
      | buttons                       | tool   |
      | move                          | move   |
      | scale, array                  | scale  |
      | move, select                  | select |

  @M3
  Scenario Outline: A named plane is deleted from the Plane tab and the floor plan stays
    When the main window opens on the "plane" tab with the plane "<plane>" and the actions "<actions>"
    Then the planes should be "<planes>" with "<active>" active
    And there should be controls named "Delete plane"

    Examples:
      | plane          | actions                                        | planes               | active     |
      | -100; -100; 0  | save-plane, delete-plane                       | Floor plan           | Floor plan |
      | -100; -100; 0  | save-plane, delete-plane, delete-plane         | Floor plan           | Floor plan |
      | -100; -100; 0  | save-plane, delete-plane, undo                 | Floor plan, Plane 1  | Plane 1    |

  @M3
  Scenario: The Section tab slices the model into section planes
    When the main window opens on the "section" tab with the plane "0; 0; 0" and the actions "section-plane-series"
    Then the window should list section planes from "Section plane 1" on
    And there should be controls named "Slice into planes"

  @M3
  Scenario Outline: A section plane is added on the plane chosen on the Plane tab
    # The slab lies on the active plane, so the cut lies there too.
    When the main window opens on the "section" tab with the plane "<plane>" and the actions "<actions>"
    Then the section plane "Section plane 1" should have the vector "<vector>"

    Examples:
      | plane            | actions                       | vector     |
      | angles 0; -45; 0 | save-plane, add-section-plane | 0; 0; 100  |
      | angles 0; -45; 0 | add-section-plane             | 0; 0; 100  |

  @M3
  Scenario Outline: The open group or component and its breadcrumbs are announced
    When the main window opens the "table" sample in "<locale>" with the object 202 open
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And the 3D view should announce that "Table › Leg" is open and how to close it

    Examples:
      | locale |
      | en     |
      | pl     |

  @M3
  Scenario Outline: The physics tags for MuJoCo can be typed with a screen reader
    When the main window opens the "table" sample in "<locale>" with the object 101 selected
    Then every control should have an accessible name
    And every control should be reachable with the keyboard
    And there should be controls named "Mass (kg)", "Density (kg/m³)" and "Contact dimension"
    And there should be controls named "Joint", "Gravity (m/s²)" and "Time step (s)"

    Examples:
      | locale |
      | en     |
      | pl     |

  Scenario: The report says which toggles are on, where the controls are and what texts the window shows
    When the main window opens on the "plane" tab
    Then every toggle in the report should say whether it is on
    And the texts of the report should include "Position" and "Plane"
    And every control of the ribbon should have its place inside the window

  Scenario: A running window writes the report whenever it is asked
    When the main window runs on the "plane" tab and writes the report on request
    And the report is asked for twice
    Then each answer should be a complete report of the window

  Scenario: The inspector counts the faces of the box as a person sees them
    When the main window shows the "box" sample and is asked for its report
    Then the texts of the report should include "Vertices, edges, faces" and "8, 12, 6"
