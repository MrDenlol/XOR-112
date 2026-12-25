# Changelog

## 2.6.0

- Build circuits from truth tables, simplify verified equivalents, compare outputs and convert to NAND or NOR gates.
- Generate canonical forms and follow Boolean reductions one law at a time.
- Browse 32-bit and 64-bit ALU truth tables by operand and operation. Inspect full words and flags, then apply a row to the canvas.
- Save and reopen native binary .bin projects alongside existing .binary files. Export structural Verilog-2001 modules.

## 2.5.0

- Navigate large circuits with an interactive minimap showing orthogonal wires. Toggle it with Ctrl+Shift+M.
- Place movable comments from the library, the context menu or Ctrl+M. Include notes in saved circuits and PNG exports.
- Align and distribute groups, or arrange a selection or an entire circuit by signal flow.
- Speed up layout and routing in expanded 32-bit and 64-bit ALUs.
- Recover unsaved edits from separate background snapshots at 10, 30 or 60 second intervals.
- Right-click the canvas, a group, a gate, a comment or a wire for relevant commands.

## 2.4.0 — 2026-12-18

- Select, move, copy, paste, duplicate and delete groups with internal wiring.
- Import, rename, reorder and remove custom circuit templates in a persistent library.
- Route wires around components, switch to orthogonal wiring, split segments and drag bends. Store manual paths in `.binary` files.
- Navigate full connections in the expanded ALUs with stable rendering order, cached wire meshes and selection highlighting.
- Switch between disconnected truth tables on one canvas. Evaluate up to 48 inputs in pages of 256 rows.
- Export the complete circuit or the visible canvas to PNG with a maximum side of 4096 pixels.
- Added a resizable library and dark mode for every accent color. Refined gate shapes, frame indicators, scrollbars and property controls.

## 2.1.0 — 2026-12-06

- Stable canvas position when toggling sidebars.
- Reconnect existing wires with cancellation and undo/redo.
- Paged truth tables for up to 24 inputs.
- Labeled ALU connection stubs, complete connection lists and endpoint navigation.
- Viewport-aware ALU rendering and hit testing; cached connection indexes.
- Preserved editable gates, `.binary` compatibility, languages and themes.

## 0.2.0 — 2026-11-11

- Redesigned ribbon and rounded panels; one canvas with bottom-only zoom controls and icon-only fit action.
- Persistent independent visibility controls for the library and properties panels.
- Editable three-input majority and eight-input multiplexer examples.
- Circuit templates library: insert any non-ALU example as ordinary editable gates and wires, with snapping and one-step undo/redo.
- Fully blue accents, signals, wires and application icon in the blue theme.
- Rounded Help glyph, standard home/settings/table icons, curved undo/redo arrows, equal library squares and a tinted information icon.
- Fixed black gaps between rounded panels.
- Updated Russian/English documentation and screenshots; added the original XERJ Hub contributor badge.
- Preserved `.binary` compatibility, all three themes, binary-only signals and editable 32/64-bit ALUs.

## 0.1.0 — 2026-11-08

First public release: native Rust/egui binary circuit editor, eight basic gate types, editable 32/64-bit ALUs, save/load, validation, truth tables, undo/redo, two interface languages, three themes and persistent preferences.
