<p align="center"><img src="docs/images/banner.svg" alt="XOR-112" width="100%"></p>

<p align="center">
  <a href="https://github.com/MrDenlol/XOR-112/releases/latest"><img src="https://img.shields.io/github/v/release/MrDenlol/XOR-112" alt="Release" height="20"></a>
  <a href="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml"><img src="https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml/badge.svg" alt="Desktop builds" height="20"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-16834a" alt="MIT license" height="20"></a>
  <img src="https://img.shields.io/badge/Rust-2021-orange" alt="Rust 2021" height="20">
  <img src="https://img.shields.io/badge/interface-RU%20%2F%20EN-blue" alt="Russian and English" height="20">
  <a href="https://hub.xerj.org/contributors/MrDenlol"><img src="https://hub.xerj.org/contributors/MrDenlol/badge.svg" alt="XERJ Corpus Hub contributor" height="20"></a>
</p>

<p align="center"><a href="README.md">Русский</a> &nbsp; / &nbsp; <strong>English</strong> &nbsp; | &nbsp; <a href="https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/XOR-112-v2.4.0-windows-x64.zip"><strong>Download 2.4.0 for Windows x64</strong></a> &nbsp; | &nbsp; <a href="docs/USER_GUIDE.en.md">User guide</a> &nbsp; | &nbsp; <a href="https://github.com/MrDenlol/XOR-112/issues">Feedback</a></p>

**XOR-112** is a desktop editor for combinational logic circuits, built in Rust. Connect gates, toggle inputs between `0` and `1`, and trace signals all the way to the outputs. The built-in 32-bit and 64-bit ALUs expose every gate and wire for editing.

![A half adder in XOR-112 2.4.0 with the blue accent in dark mode](docs/images/home-blue-en.png)

## First run

1. Download the [Windows x64 archive](https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/XOR-112-v2.4.0-windows-x64.zip), extract it and run **xor-112.exe**. No Rust installation is required.
2. Switch both inputs of the starter half adder to `1`. The Sum output becomes `0` and Carry becomes `1`.
3. Click **Table** to compare all four input combinations. Press **Ctrl+S** to save an editable `.binary` file.

The [2.4.0 release](https://github.com/MrDenlol/XOR-112/releases/tag/v2.4.0) includes a Windows archive with six examples and a [SHA-256 checksum](https://github.com/MrDenlol/XOR-112/releases/download/v2.4.0/SHA256SUMS.txt).

## What's new in 2.4.0

| Task | How to do it |
|---|---|
| Move or reuse part of a circuit | Drag a selection box. Move the group or use **Ctrl+C**, **Ctrl+V** and **Ctrl+D**. Internal wires stay connected. |
| Build a personal library | Choose **Custom circuits → Import custom circuit…**. Rename or remove entries and drag them to change their order. |
| Route a wire around a gate | Enable **Orthogonal wires** or drag a segment manually. **Ctrl-click** to split a segment. |
| Test independent circuits on one canvas | Switch between connected components in the truth table window. Each circuit with an output supports up to **48 inputs** and **256 rows per page**. |
| Save an illustration | Use the arrow beside Save to export the entire circuit or the visible area as PNG. The longest side is limited to 4096 pixels. |
| Customize the workspace | Resize the library or hide either side panel. In **Settings → Theme**, combine dark mode with green, blue or gray. |

[Full changelog](CHANGELOG.md) &nbsp; | &nbsp; [Light mode preview](docs/images/home.png)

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
sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcursor-dev libxi-dev libxrandr-dev xdg-desktop-portal xdg-desktop-portal-gtk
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
