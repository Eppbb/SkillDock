# SkillDock inspection workspace

The original library repeated the add action. Updates reused the library empty state. Dark fields lacked contrast and export fell below the fold. Review separated warnings from source lines and scrolled the commit away.

Use a 4 px grid. Keep navigation at 184 px, a 192 px file or skill list and a flexible reader. Pin the full SHA above independent scroll areas. Leave 16 px around the work surface, 8 px between controls and 4 px between related lines. Wrap long paths and source at the reader edge.

    SkillDock  | Inspect skill    owner/repository
    Installed  | Commit  40 hexadecimal digits
    GitHub     | files         | scripts/setup.sh
    Updates    | SKILL.md      |  1  #!/bin/sh
    Settings   | scripts/      |  2  ! Network command
               |   setup.sh    |     curl ...
               |               |  3  ...
               | Destinations    Install skill

JetBrains Mono NL, OFL. Regular 13 px for source and input, medium 12 px for metadata and 14 px for controls, bold 20 px for headings. Use black ink on white or white on black, #888 for dividers and #eee or #222 for secondary surfaces. Keep strokes at pane boundaries and inputs. Controls use 2 px corners. Invert selection and primary actions, underline keyboard focus with a contrasting stroke, lighten disabled text toward the surface. Pair each warning with a line and reason. Use signed gray diff rows. Show measured work only. Use 160 ms ease-out transitions after navigation, panel changes and list edits. Reduce motion removes transitions. Request frames only during work or transitions.
