jobs := "4"

dev: _toolchain
    WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-$(ls -t "$XDG_RUNTIME_DIR" | grep -m1 '^wayland-[0-9]*$')}" \
    PATH="$HOME/.local/bin:$PATH" cargo run -j {{jobs}}

check: _toolchain
    rustfmt --edition 2024 $(find crates -name '*.rs')
    cargo-clippy clippy -j {{jobs}} --workspace --all-targets -- -D warnings
    cargo test -j {{jobs}} --workspace

# Wayland finds a window's icon by its app_id, corvo, in the desktop entry of the same name.
install: _toolchain
    cargo build -j {{jobs}} --release -p corvo
    install -Dm755 target/release/corvo ~/.local/bin/corvo
    install -d ~/.local/share/applications
    sed "s|^Exec=corvo|Exec=$HOME/.local/bin/corvo|" assets/corvo.desktop > ~/.local/share/applications/corvo.desktop
    install -Dm644 assets/icon/corvo.svg ~/.local/share/icons/hicolor/scalable/apps/corvo.svg
    for size in 16 24 32 48 64 128 256 512; do install -Dm644 assets/icon/png/corvo-$size.png ~/.local/share/icons/hicolor/${size}x${size}/apps/corvo.png; done

# Cargo never deletes what it built: whatever went two weeks untouched was left behind by dependencies since changed.
sweep:
    cargo sweep --time 14

# A new rustc rebuilds everything anyway; the old build goes before it, not beside it.
_toolchain:
    #!/usr/bin/env sh
    now="$(rustc -vV)"
    if [ -f target/.rustc ] && [ "$(cat target/.rustc)" != "$now" ]; then cargo clean; fi
    mkdir -p target && printf '%s\n' "$now" > target/.rustc
