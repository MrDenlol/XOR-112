# XOR-112 2.6.0 user guide

[Русский](USER_GUIDE.ru.md) | [Project overview](../README.en.md)

## ALU truth table

Use the arrows between First and Last to navigate pages. A colored bar marks the selected row. Below the table, bits are grouped in bytes for readability. Hover over each status flag for its meaning.

Open a 32-bit or 64-bit ALU example and choose **Home → Table**. The first rows use the current A and B. Up to 64 combinations are evaluated per page using the actual editable gates and wiring. Extra inputs outside the buses keep their current values.

- Enter binary A and B, select an operation or All operations and click Go. For A = 1001, B = 11 and OP = 011 expect R = 11 and REM = 0. Spaces are accepted. Use the arrows to change pages. OP changes first, then B, then A. Fixing an operation iterates B and A only.
- Codes 000, 001, 010, 011 and 100 select addition, subtraction, multiplication, integer division and integer square root of A. The other codes set BAD_OP. Check DIV0 and VALID for division by zero.
- R, HI and REM show the low word, high word and remainder. The six flag bits are CARRY, BORROW, OVERFLOW, DIV0, BAD_OP, VALID in that order. In compact mode an ellipsis marks shortened values. Click a row to read the complete words below the grid or enable All bits.
- Apply to ALU transfers the selected inputs and operation to the canvas. Ctrl+Z undoes the change. Browsing alone leaves the circuit intact.

Use the arrow to the right of **Save** in the **File** group.

- **Save as BIN (.bin)** creates a native binary XOR-112 project with the layout, gate state, connections, wire paths, comments and buses. It has an XOR112 signature and CRC32 checksum. Use XOR-112 2.6.0 or newer to open the file. Ctrl+O opens either project format, Ctrl+S preserves the current one and Save as… still creates .binary files.
- **Export Verilog (.v)** writes a structural Verilog-2001 module named `xor112`. It leaves the project path intact. Connect all gate pins and add at least one output. Ordinary ports use in_ or out_, the unique element ID and the safe portion of the label. Comments preserve original labels. ALU inputs are A, B and OP. Outputs are R, HI, REM and six flags. Bit 0 is the least significant bit. The file is for external simulation and synthesis. Keep a project file for editing.

## Logic in 2.6.0

Open the **Logic** tab between Home and Settings. All operations run locally. Save the editable circuit as `.binary` or `.bin`.

1. **From table**. Choose 1–8 inputs and 1–4 outputs. Rename the columns and click output bits to toggle them. Try 0, 1, 1, 0 for XOR. Choose Insert on canvas and click a position, or choose Replace circuit. The gates remain editable. Removing an input keeps the rows where that input is zero.
2. **Simplify**. The search shares equivalent signals and prunes unused branches. For up to 10 inputs it also tries synthesis with two different variable orders. Only smaller verified candidates are offered. The search does not guarantee a global minimum.
3. **Compare**. Place two disconnected circuits on the canvas or open another file with Open file B. Both circuits need equal input and output counts. Matching sets of names are paired by name. Other sets are paired in creation order. Check the displayed mapping. Difference rows use circuit A’s pin order. AND and OR differ at 01 and 10.
4. **NAND / NOR**. Choose a universal gate type. All operations are rebuilt in that basis. Both conversions and simplification check every input assignment before you apply the new layout and wiring to the entire canvas. Ctrl+Z restores the original.
5. **PDNF / PCNF**. Choose an output and copy its canonical form for up to 10 inputs. PDNF uses the rows with a high output. PCNF uses the rows with a low output.
6. **Laws**. Choose an output to see symbolic reductions. For example, (A & B) | (A & ¬B) becomes A & (B | ¬B), then A & 1, then A. Symbolic reductions can differ from the search for fewer gates. Expanded expressions support up to 256 nodes and 64 levels.

Analysis supports fully connected combinational circuits with 1–16 inputs, 1–64 outputs and up to 4096 elements. Large ALU examples are outside the exhaustive analysis limits. The existing Home truth table is unchanged.

## Try the 2.5.0 features

- Choose **Comment** in the **Elements** section and click the canvas. You can also right-click empty space and choose **Add comment**, or press **Ctrl+M**. Click **Apply** or press **Ctrl+Enter**. Drag the note to move it, double-click to edit, or press **Delete** to remove it. Comments are saved in the circuit and exported to PNG. Files containing comments require 2.5.0 or later.
- Click empty space and choose **Arrange circuit** in Properties, or select a group and choose **Auto layout**. This arranges gates from left to right and reroutes internal wires. Undo restores manual paths. Use group properties to align them in a row or column. Three or more elements can be distributed horizontally or vertically. **Ctrl+Z** undoes the entire operation.
- Right-click an element, group, wire or comment for its menu. Removing a wire now requires choosing the command. Right-drag still pans the canvas.
- Open an ALU and click or drag on the bottom-right minimap to navigate. The map shows right-angle connections. Toggle it with **Ctrl+Shift+M** or under **Home → Display**.
- **Settings → Recovery** controls automatic snapshots of modified circuits. Choose 10, 30 (default) or 60 seconds. On Windows the folder is `%APPDATA%\XOR-112\recovery`. After a crash, choose to restore, defer or delete the snapshot. Use **Ctrl+S** to save the recovered copy under a new name. Saving or explicitly discarding the edits removes the current recovery copy.

## First circuit

The editor opens a half adder. Click inputs A and B to switch between `0` and `1`. XOR computes the sum and AND computes the carry. With both inputs high, Sum is `0` and Carry is `1`.

Use **Ctrl+N** to start a new circuit. Choose a component in the library and click the canvas. Click an output pin and then an input pin to connect them. Click a component label to rename it. Validation lists unconnected inputs. A dash means that the output cannot yet be calculated.

## Selection and wiring

- Drag a selection box on the background. **Shift-click** or **Ctrl-click** to add or remove a component. Drag a selected component to move the group.
- **Ctrl+C** and **Ctrl+V** copy a group with its internal connections. **Ctrl+D** duplicates it immediately. **Delete** removes the selection. Use **Ctrl+Z** to undo and **Ctrl+Y** to redo.
- Select a wire and drag a segment or handle. **Ctrl-click** splits a segment. In Properties, reset wire routing or reconnect either end. **Esc** cancels reconnection.
- Enable **Orthogonal wires** for right-angle routing. If no clear path is available, move components apart.
- Zoom with the wheel and pan with the middle or right mouse button. **F** fits the circuit and **F1** opens shortcut help. On macOS use Command in place of Ctrl.

## Reusing circuits

Open any of the six examples with the arrow beside Save. To add a fragment to the current document, select one of the four Circuit templates and click the canvas. Undo removes the entire insertion in one step.

In **Custom circuits**, click **Import custom circuit…** and choose a `.binary` file. The library stores a separate copy. Drag entries to reorder them or use the menu to rename or remove an entry. The original file and previously inserted components stay intact.

## Truth tables and ALUs

**Table** creates a separate truth table for each disconnected component with an output. Select a circuit in the list. Tables support up to 48 inputs and display 256 rows per page, so the editor can evaluate a page without materializing every combination.

The 32-bit and 64-bit ALUs are evaluated gate by gate. Enter binary operands A and B in Properties and choose an operation. Square root uses A. See the [opcode and output table](../README.en.md#from-a-single-gate-to-an-alu). Jump to a section or search for a gate by name or ID. Select a wire to dim other connections. **Arrange ALU wires** updates older layouts and can be undone.

## Files and appearance

Use **Ctrl+S** to save, **Ctrl+Shift+S** to save a copy and **Ctrl+O** to open a project. The `.binary` format stores components, labels and custom wire paths. Use version 2.4.0 or later for projects with manually routed wires.

To export a PNG, click the arrow beside Save and choose the entire circuit or visible area. The export uses the current theme, signal states, grid and frame options. Controls and selection highlights are omitted. The longest side is limited to 4096 pixels. Zoom into an ALU section before exporting a detailed view.

In **Settings → Theme**, choose the accent color and toggle Dark mode independently. Interface preferences persist automatically. Save circuit edits manually.
