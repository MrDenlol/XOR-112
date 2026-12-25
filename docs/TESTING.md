# Testing XOR-112 2.6.0

Run `cargo test --release --locked` to check the editor, file formats and simulator. The logic tests cover all 256 three-input Boolean functions. ALU cases check both word widths, edited wiring and page boundaries. The BIN tests exercise round trips and damaged files. Verilog tests check port names, expressions and changes to ALU connections.


Run these checks at the repository root with stable Rust and rustfmt installed.

```sh
cargo fmt --all -- --check
cargo test --release --locked
cargo build --release --locked
```

The suite covers gate evaluation, expanded ALU arithmetic, grouped editing, custom-library management, wire routing, truth table paging and switching, preferences, ribbon rendering and PNG export. Some preview and benchmark helpers only produce output when their environment variables are set.

Run the 2.5.0 checks with `cargo test --release --locked --bin xor-112 v250`. Set `XOR_PREVIEW_250` to an output folder to render light and dark screenshots during the test. The tests use temporary directories to exercise timed recovery, the active-window lock, restoring an abandoned copy, manual saving and discarding a write in progress. UI tests exercise wire actions, comments, group layout, minimap navigation and PNG rendering.

To reproduce the README previews, set `BINARY_LOGIC_RENDER_DIR` to an absolute output directory and `BINARY_LOGIC_RENDER_FILTER` to `home-wide,dark-blue`. Run `cargo test --release --locked --bin xor-112 render_ui_previews_when_requested` to export the egui meshes and textures as JSON.

For a manual check, open a half adder, duplicate it and verify that the table selector offers two independent circuits. Move a wire segment, save and reopen the file, then export the viewport to PNG. Try both languages and restart after toggling dark mode. Native file dialogs and hardware-specific frame rates require manual verification.

[Desktop build results](https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml)

## ALU layout timing

Set XOR_LAYOUT_BENCH=1 and run cargo test --release --locked --bin xor-112 benchmark_alu_selection_layout -- --nocapture. The benchmark simulates a button click on three groups of eight nodes in each expanded ALU. It records wall time from mouse release through CPU preparation of the first frame and averages the next five frames. It does not measure native GPU presentation time. It also checks affected paths for collisions, blocked connections and loss of data after undo.
