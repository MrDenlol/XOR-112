# Verification for 2.1.0

Tests cover stable node screen positions at three zoom levels when either sidebar is hidden/restored; endpoint reconnection, undo/redo and cancellation; invalid reconnection rollback and save/load; first, middle and final pages of a 24-input parity circuit; and all pages of the 11-input multiplexer compared with the main evaluator.

Local Windows verification. Cross-platform builds run separately in GitHub Actions. Automated egui input/painting checks do not replace manual native-window testing.

ALU wiring: 32- and 64-bit netlists checked for compact fan-out, exact branch counts, selectable destination stubs, hidden-route hit rejection, full selected-route hit testing, reconnect/undo, and unchanged circuit data after rendering.

Performance regression checks: candidate coverage compared to exhaustive wire visibility across five ALU sections, three zoom levels and moved gates; adjacency checked after reconnect/delete. Same 30-frame benchmark before/after: 32-bit inputs 38.391→5.505 ms, ADD 38.118→5.794 ms; 64-bit inputs 181.249→18.864 ms, ADD 208.101→19.605 ms. Headless egui CPU timings, no GPU/native-window FPS claim.

2.1.0 Windows verification (2026-12-06): formatting check, all 54 test entries and release build passed; ZIP integrity and checksum verified. GitHub cross-platform jobs have not run yet.
