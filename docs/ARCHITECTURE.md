# Architecture

The simulator is a library; the native egui/eframe editor is the binary. Graph evaluation does not depend on the renderer.

| Module | Responsibility |
|---|---|
| `model.rs` | Gate types, graph validation, topological evaluation, truth tables |
| `circuit_examples.rs` | Majority, multiplexer and editable template insertion with unique IDs |
| `shell_view.rs` | Library, status bar and reusable panel presentation |
| `netlist.rs` | Fully expanded ALU generator and arithmetic regression tests |
| `auto_layout.rs` | Level assignment, ordering and placement of disconnected circuit components |
| `workspace_tools.rs` | Canvas notes, cached minimap, context actions and group layout |
| `recovery.rs` | Per-window file locks, background recovery snapshots and restore dialog |
| `storage.rs`, `binfile.rs` | JSON and binary project storage, CRC32 validation for BIN and atomic file replacement |
| `logic.rs`, `logic_lab.rs` | Bit-parallel logic analysis, synthesis, conversions and symbolic simplification |
| `alu_table.rs`, `alu_truth_view.rs` | Evaluate and navigate 64 ALU assignments per page |
| `verilog.rs` | Structural Verilog-2001 module generation |
| `editor.rs`, `ribbon.rs` | Canvas interaction, history and commands |
| `netlist_view.rs` | Large-graph navigation, input buses and evaluation cache |
| `preferences.rs`, `settings_view.rs` | Persistent preferences and legacy migration |
| `appearance.rs`, `i18n.rs`, `translations.json` | Themes and Russian/English text |
| `groups.rs`, `user_library.rs` | Selection, clipboard transfers, reusable circuits and library ordering |
| `routing.rs`, `wire_edit.rs` | Obstacle checks and editable wire paths |
| `alu_routing.rs`, `compact_wires.rs` | ALU layout, visible connection index and cached wire geometry |
| `truth_parts.rs` | Connected components for separate truth tables |
| `png_export.rs` | Offscreen egui rendering, software rasterization and PNG output |
| `wire_animation.rs` | Decorative animation of high signals |
| `alu64.rs`, `alu_view.rs` | Compatibility with older functional ALU files |

## Data and evaluation

All wires carry one bit. A disconnected or invalid result is diagnostic absence, not a third logic value. Connections are validated for source/destination types, pin bounds, single input drivers and cycles. Evaluation follows a topological order.

The generated ALUs use ripple-carry arithmetic, partial products, restoring division and paired-bit integer square root. The `netlist` field holds bus labels and navigation metadata; it never substitutes for gate evaluation.

`.binary` is UTF-8 JSON. Signal values serialize as `"0"` or `"1"`. Identifiers and coordinates are metadata. Formats 1, 2 and 3 are supported; format 3 is used by expanded ALUs. The optional `wire_paths` array stores manual routing points. Loading rejects files over 128 MiB, more than 250,000 nodes or 600,000 wires.

The renderer culls invisible geometry and simplifies large graphs at low zoom. Large-graph undo history keeps six snapshots. Neither optimization changes circuit evaluation.

## Portability

The UI uses eframe/egui with OpenGL; rfd supplies native/portal file dialogs. Platform-specific settings paths are isolated in `preferences.rs`. CI builds and tests Windows, Linux and macOS; inspect its current results before claiming support for a specific environment.
