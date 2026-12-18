# Windows integration

This fork starts from [MasterKPG/rust-glass v0.4.0](https://github.com/MasterKPG/rust-glass/commit/92ca11a5902f4804cac4dda4d287b0f44c18914d). Keep both upstream licenses. The crate is intended for Git dependencies. The upstream release workflow is gated to its original repository and the library has publishing disabled.

## Build and test

Use 64-bit Windows, Git, the MSVC Rust toolchain (Rust 1.90 or newer), the Visual Studio C++ build tools with a Windows SDK, and a DirectX 12 or Vulkan driver. Development checks use rustfmt, Clippy and cargo-audit.

```powershell
rustup component add rustfmt clippy
cargo install cargo-audit --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo audit --deny unmaintained
cargo doc --locked -p rust-glass --no-deps
cargo build --release --locked -p showcase --bin showcase
./target/release/showcase.exe --capture target/pages
./tools/measure-idle.ps1 -Check
```

The last command needs an interactive desktop and PowerShell 7. It briefly puts a fresh showcase window on top under the pointer. Leave the mouse still until the window closes. It sends simulated Windows mouse moves only to this process. It counts trace entries after presentation, checks that settled background and same-row movement submit no frames, and requires hover transitions across rows. It reports process CPU time, working set, and summed per-process Windows 3D engine usage when available. It prints the location of the trace, including adapter and backend. This measures app submissions, not display refreshes.

## Using the framework

- In `crates/rust-glass/src/app.rs`, the winit host filters passive pointer motion before requesting a frame. `context.rs` resolves hits from the last layout, including clips, overlays and scroll areas. For a custom chart, call `ui.ctx.track_pointer(plot.intersect(ui.clip))` on each frame it needs position feedback. Ordinary hover and captured drags work automatically.
- `widgets/slider.rs` limits presses and hover to a thumb target of at least 44 × 38 logical points. Allow room for the full control in the parent layout. Drag from the edge, release beyond either end and check that distant track clicks do nothing. Use Tab and arrows, Home or End. Double-click the thumb or press Enter while focused to type a number. Enter commits, Escape cancels. Give every slider an accessible label using `ui.ctx.access_label(response.id, "Volume")`.
- `widgets/scroll.rs` smooths wheel steps, cancels pending travel on reversal and clamps at both ends. Custom hosts should send `Event::ScrollPixels` for direct device deltas. Hosts matching the event enum exhaustively need to handle this variant.
- `examples/showcase/src/main.rs` demonstrates live Clear–Matte adjustment with `ctx.theme.glass_tint`. It saves the changed value on normal window close in `%LOCALAPPDATA%\RustGlassShowcase\finish.txt`. Set `RUST_GLASS_SHOWCASE_DIR` to isolate test preferences. Headless captures ignore preferences. Apps should store the setting with their own preferences.
- Native decorations stay enabled by default. Use `Options { decorations: false, ..Default::default() }` and `App::window_created` for an app-owned Windows header. Applications own caption hit testing, resizing, corner checks, Settings, signed updates and file handling. This framework owns its wgpu render passes and does not plug into an existing egui or Glow renderer.

## Dependencies

- The [pinned upstream cosmic-text revision](https://github.com/pop-os/cosmic-text/commit/f9a7e68750a19b0128723791143f7851954b8fa8) uses fontdb 0.24, which removes the old ttf-parser path. Replace the Git pin with a compatible released version once available. Retest shaping, fallback fonts, selection, editing, and the showcase captures.
- winit keeps its native Windows and macOS backends, X11 and Wayland. The Wayland client-side decoration feature omits title text to avoid a separate ab_glyph → owned_ttf_parser path. Restore upstream decorations when that path is maintained.
- accesskit_winit keeps the Windows UI Automation and macOS adapters. Its optional Unix AT-SPI adapter still resolves discontinued zbus_names, zvariant and zvariant_derive packages. Unix screen-reader integration is unavailable in this configuration. Recheck upstream before targeting Linux and restore it when the D-Bus migration lands.
- On upgrades inspect `cargo tree --locked --target all` and `cargo tree --locked --target x86_64-pc-windows-msvc -e features`. Confirm accesskit_windows remains present. Run the full audit and the checks above, then verify that a Windows UI Automation client can find the named glass-finish slider, set a value and read it back after restart. Check the application's own lockfile too, since Cargo unifies features across its dependencies.
