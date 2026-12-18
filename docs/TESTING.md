# Testing XOR-112 2.4.0

Run these checks at the repository root with stable Rust and rustfmt installed.

```sh
cargo fmt --all -- --check
cargo test --release --locked
cargo build --release --locked
```

The Windows release candidate passed 29 library tests, 57 editor tests and 3 integration tests. These cover gate evaluation, expanded ALU arithmetic, grouped editing, custom-library management, wire routing, truth table paging and switching, preferences, ribbon rendering and PNG export. Some preview and benchmark helpers only produce output when their environment variables are set.

To reproduce the README previews, set `BINARY_LOGIC_RENDER_DIR` to an absolute output directory and `BINARY_LOGIC_RENDER_FILTER` to `home-wide,dark-blue`. Run `cargo test --release --locked --bin xor-112 render_ui_previews_when_requested` to export the egui meshes and textures as JSON.

For a manual check, open a half adder, duplicate it and verify that the table selector offers two independent circuits. Move a wire segment, save and reopen the file, then export the viewport to PNG. Try both languages and restart after toggling dark mode. Native file dialogs and hardware-specific frame rates require manual verification.

[Desktop build results](https://github.com/MrDenlol/XOR-112/actions/workflows/build.yml)
