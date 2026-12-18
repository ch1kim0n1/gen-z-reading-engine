# V03: two parameters in the desktop app

Date: 2026-12-18. Debug build of main at 169eea8, macOS, local Qwen3 4B model only. Book: The Art of War (public domain), chapter 11 "Waging War", concept 1 "Cost of war is immense", figure "How war outcome changes with time". The figure is a plot driven by two inputs, days and daily silver cost. It is formula data run by the app's own evaluator, the same one the simulations use.

| Days | Daily cost | By hand | App shows |
| --- | --- | --- | --- |
| 40 | 1,000 | 30,000 - 40 x 1,000 = -10,000 | -10,000 |
| 40 | 1,372 | 30,000 - 40 x 1,372 = -24,880 | -24,880 |

PASS. The second curve, the price index, reads 180 at 40 days (100 + 2 x 40 = 180), and the text description follows the inputs. Screenshot: `desktop-two-parameters.jpg`.

ADR 0007 defines a simulation as declarative data: a scene, plot or equation with ranged controls and formulas. This one is a plot. A scene with two inputs was not run in the app; the unit test `a_simulation_follows_the_reference_calculation` covers it with the same evaluator.

The screenshot shows the second row. The first row was read from the screen and has no screenshot.
