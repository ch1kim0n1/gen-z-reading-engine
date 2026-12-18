# V01: flowchart filter and zoom in the desktop app

Date: 2026-12-18. Debug build of main at 169eea8, macOS, local Qwen3 4B model only. Book: The Art of War (public domain), chapter 13 "Tactical Dispositions", concept 9 "Military Planning Stages", flowchart "The Flow of Military Planning" (5 boxes).

| Check | Result | Evidence |
| --- | --- | --- |
| Select "Calculation", press "Linked only" | PASS. "Estimation of Quantity" and "Balancing of Chances" stay; "Measurement" and "Victory" fade out with their arrows. The note under the chart explains the selected box | `desktop-linked-only.jpg` |
| Press zoom in twice | PASS. The drawing doubles in size inside its frame and scrolls sideways; zoom out becomes available | `desktop-zoom.jpg` |

Defect found in this run: the rule that sizes the drawing also stretched the icons of the card's buttons and page badge. Both screenshots show it. The screenshots are from before the fix. Fixed in `ui/src/styles.css` (the rule now applies to `.diagram-view svg` only).
