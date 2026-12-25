<p align="center"><img src="docs/images/banner.svg" alt="XOR-112" width="100%"></p>

<p align="center">
  <a href="https://github.com/MrDenlol/XOR-112/releases/latest"><img src="https://img.shields.io/github/v/release/MrDenlol/XOR-112" alt="Release" height="20"></a>
  <a href="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml"><img src="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml/badge.svg" alt="Desktop builds" height="20"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-16834a" alt="MIT license" height="20"></a>
  <img src="https://img.shields.io/badge/Rust-2021-orange" alt="Rust 2021" height="20">
  <img src="https://img.shields.io/badge/interface-RU%20%2F%20EN-blue" alt="Russian and English" height="20">
  <a href="https://hub.xerj.org/contributors/MrDenlol"><img src="https://hub.xerj.org/contributors/MrDenlol/badge.svg" alt="XERJ Corpus Hub contributor" height="20"></a>
</p>

<p align="center"><a href="README.md">Русский</a> &nbsp; / &nbsp; <strong>English</strong> &nbsp; | &nbsp; <a href="docs/USER_GUIDE.en.md">User guide</a> &nbsp; | &nbsp; <a href="https://github.com/MrDenlol/XOR-112/issues">Feedback</a></p>

<p align="center"><a href="https://github.com/MrDenlol/XOR-112/releases/tag/v2.6.0"><strong>Download XOR-112 2.6.0 for Windows, Linux and macOS</strong></a></p>

**XOR-112** is a desktop editor for combinational logic circuits built in Rust. Connect gates, toggle inputs between `0` and `1`, and follow the signals along each wire. The built-in 32-bit and 64-bit ALUs expose every gate and connection for editing.

![Half adder in XOR-112 2.6.0](docs/images/home-blue-en.png)

## First run

Open the release page above and choose your archive under **Assets**. Each package includes six editable circuits and both user guides. No Rust installation is required.

| Platform | Archive | How to start |
|---|---|---|
| Windows x64 | `XOR-112-v2.6.0-windows-x64.zip` | Extract the ZIP and open `xor-112.exe`. |
| Linux x86-64 | `XOR-112-v2.6.0-linux-x64.tar.gz` | Extract the archive and run `./xor-112` from the extracted `XOR-112` directory. |
| macOS on Apple Silicon | `XOR-112-v2.6.0-macos-arm64.zip` | Extract the ZIP, move `XOR-112.app` to Applications and open it. |

The macOS app has an ad hoc signature and is not notarized by Apple. macOS may block the first launch. The Linux build targets Ubuntu 22.04 and compatible systems with glibc 2.35 or later. A graphical desktop and OpenGL are required. If the X11 keyboard library is missing on Ubuntu, run `sudo apt install libxkbcommon-x11-0`.

In the starter half adder, switch both inputs to `1`. Sum becomes `0` and Carry becomes `1`. Open **Home → Table** to see all four combinations and press **Ctrl+S** to save.

[Changelog](CHANGELOG.md)

## What's new in 2.6.0

### Logic tab

| Tool | What you can do |
|---|---|
| **From table** | Set output bits and insert an editable circuit. For XOR, keep two inputs and set the output column to `0, 1, 1, 0`. |
| **Simplify** | Compare gate counts before and after a reduction. The editor offers a replacement only when it uses fewer gates and matches every output. |
| **Compare** | Select two independent circuits on the canvas or open a second file. Comparing AND with OR shows differences at `01` and `10`. |
| **NAND / NOR** | Rebuild a circuit with a single gate type. Edit the result or undo the conversion with **Ctrl+Z**. |
| **PDNF / PCNF** | Choose an output and copy its canonical disjunctive or conjunctive normal form. |
| **Laws** | Follow each step of a symbolic reduction and see which Boolean law applies. |

Table synthesis supports up to 8 inputs and 4 outputs. Canonical forms support up to 10 inputs. Analysis of ordinary circuits supports up to 16 inputs, 64 outputs and 4,096 elements. Simplification does not guarantee a globally minimal circuit.

### ALU truth table

Open an ALU example and choose **Home → Table**. Enter `A = 1001` and `B = 11`, then choose division `011`. The row shows the quotient `R = 11` and remainder `REM = 0`. Select **Apply to ALU** to test those inputs on the canvas.

![64-bit ALU truth table with the selected row and status flags](docs/images/alu-table.en.png)

The table calculates up to 64 rows at a time using the actual gates and wires, including your edits. Jump to specific operands, filter by operation or browse every opcode. The selected row shows all bits and six status flags below the table.

### Saving and exporting

Use the arrow next to **Save** to choose a format.

| Format | Purpose |
|---|---|
| `.binary` | Editable JSON project. Existing circuits open as before. |
| `.bin` | Native XOR-112 binary project with a CRC32 checksum. Preserves components, wire paths, comments and buses. Requires version 2.6.0 or later. |
| `.v` | Structural Verilog-2001 for simulation and synthesis. The `xor112` module describes the circuit connections. Keep a project file for further editing. |
| `.png` | Image of the entire circuit or the current view. |

## Working on the canvas

- Drag a selection box and use **Ctrl+C**, **Ctrl+V** and **Ctrl+D** to copy, paste and duplicate groups. Auto layout arranges components in signal order.
- Drag wire segments, reconnect pins and add your own circuits to the library.
- Toggle the minimap with **Ctrl+Shift+M** and add comments with **Ctrl+M**. Recovery snapshots are available at intervals of 10, 30 or 60 seconds.
- Choose English or Russian, a green, blue or gray accent, and light or dark mode.

## From a single gate to an ALU

Place inputs, outputs and eight gate types — **AND, OR, NOT, NAND, NOR, XOR, XNOR, BUF**. Drag on the background to select components. Pan with the middle or right mouse button. Press **F** to fit the circuit or **F1** for shortcuts.

**Circuit templates** includes a half adder, full adder, three-input majority circuit and 8:1 multiplexer. Select one and click the canvas to insert an editable copy. To open either ALU, use the arrow beside Save.

| Example | Components including inputs and outputs | Single-bit wires |
|---|---:|---:|
| 32-bit ALU | 18,777 | 37,263 |
| 64-bit ALU | 73,617 | 146,671 |

The ALUs operate on unsigned binary numbers. Jump to a section in the library and select a gate or wire to dim unrelated connections. For older layouts, use **Arrange ALU wires**. Press **Ctrl+Z** to undo the layout change.

| Opcode | Operation | Outputs |
|---|---|---|
| `000` | Addition | Sum R and carry |
| `001` | Subtraction | Difference R and borrow |
| `010` | Multiplication | Full product HI:R |
| `011` | Integer division | Quotient R and remainder REM |
| `100` | Square root of A | Integer root R rounded down and remainder REM |

Division by zero has a dedicated flag. The simulation excludes propagation delays, feedback loops, flip-flops and memory. For a detailed ALU illustration, zoom in and export the visible area.

## Build from source

Install stable Rust and the native build tools for your platform. On Windows use Visual Studio Build Tools with C++ and the Windows SDK, or MinGW-w64. On macOS install Xcode Command Line Tools. For Ubuntu or Debian, install the following packages.

```sh
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libgl1-mesa-dev libxcursor-dev libxi-dev libxrandr-dev xdg-desktop-portal xdg-desktop-portal-gtk
```

Run these commands from the repository root.

```sh
cargo build --release --locked
cargo run --release --locked
cargo test --release --locked
```

Find the executable in `target/release/`. Run `cargo run --release --locked --example export_examples` to generate all six examples in `examples/circuits/`. Check Windows, Linux and macOS results in [GitHub Actions](https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml).

## Documentation and contributing

[User guide](docs/USER_GUIDE.en.md) &nbsp; | &nbsp; [Architecture](docs/ARCHITECTURE.md) &nbsp; | &nbsp; [Tests](docs/TESTING.md) &nbsp; | &nbsp; [Contributing](CONTRIBUTING.md) &nbsp; | &nbsp; [Report a bug](https://github.com/MrDenlol/XOR-112/issues/new/choose)

XOR-112 is listed on [XERJ Corpus Hub](https://hub.xerj.org/contributors/MrDenlol). Released under the [MIT license](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt).
