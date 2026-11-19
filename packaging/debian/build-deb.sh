#!/bin/sh
# Builds packaging/debian/vvim_<ver>_<arch>.deb from this checkout. Run it on the
# Debian/Ubuntu release the .deb is for (it links that release's GTK and glibc).
#   sudo apt install build-essential pkg-config libgtk-4-dev dpkg-dev git   # + Rust >= 1.85 (rustup)
#   packaging/debian/build-deb.sh && sudo apt install ./packaging/debian/vvim_*.deb
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
here="$root/packaging/debian"
export CARGO_TARGET_DIR="$here/target"

cargo build --locked --release -p vvim --manifest-path "$root/Cargo.toml"

# Cargo's 0.8.0-alpha.26 → 0.8.0~alpha26, so alphas sort before the release.
ver="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n1 | sed 's/-\([a-z]*\)\.\?/~\1/')"
arch="$(dpkg --print-architecture)"
stage="$here/stage"
rm -rf "$stage"
install -Dm755 "$CARGO_TARGET_DIR/release/vvim" "$stage/usr/bin/vvim"
install -Dm644 "$root/crates/vvim/data/dev.vvim.VVIM.desktop" "$stage/usr/share/applications/dev.vvim.VVIM.desktop"
install -Dm644 "$root/crates/vvim/data/dev.vvim.VVIM.svg" "$stage/usr/share/icons/hicolor/scalable/apps/dev.vvim.VVIM.svg"
install -Dm644 "$root/README.md" "$stage/usr/share/doc/vvim/README.md"
install -Dm644 "$root/CHANGELOG.md" "$stage/usr/share/doc/vvim/CHANGELOG.md"
install -Dm644 "$root/LICENSE" "$stage/usr/share/doc/vvim/copyright"
install -Dm644 "$root/crates/vvim/data/codicon.ttf" "$stage/usr/share/fonts/truetype/vvim/codicon.ttf"
install -Dm644 "$root/crates/vvim/data/codicon.LICENSE" "$stage/usr/share/doc/vvim/codicons-CC-BY-4.0"

# dpkg-shlibdeps reads the library packages from this release, so Depends fits it.
mkdir -p "$stage/DEBIAN" "$here/shlibs/debian"
printf 'Source: vvim\n\nPackage: vvim\nArchitecture: any\n' > "$here/shlibs/debian/control"
libs="$(cd "$here/shlibs" && dpkg-shlibdeps -O "$stage/usr/bin/vvim" | sed 's/^shlibs:Depends=//')"

# Neovim is Recommends, not Depends: Ubuntu 24.04's apt has only 0.9, so its users
# install a newer Neovim by hand, which apt can't see.
cat > "$stage/DEBIAN/control" <<EOF
Package: vvim
Version: $ver
Architecture: $arch
Maintainer: fordgarcia <https://github.com/fordgarcia/vvim>
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Depends: $libs, git
Recommends: neovim (>= 0.10), fonts-jetbrains-mono, curl
Suggests: tree-sitter-cli, python3-jupyter-client, python3-ipykernel, python3-debugpy, python3-pytest, gdb, libwebkitgtk-6.0-4, gstreamer1.0-plugins-bad, gstreamer1.0-libav, libpoppler-glib8t64
Section: editors
Priority: optional
Homepage: https://github.com/fordgarcia/vvim
Description: Versatile vim: Neovim in a tiling, riceable window
 VVIM runs real Neovim (nvim --embed) in a GTK 4 window that owns the
 layout, the chrome and the Alt keys. Needs Neovim 0.10 or newer.
EOF

dpkg-deb --root-owner-group --build "$stage" "$here/vvim_${ver}_${arch}.deb"
rm -rf "$stage" "$here/shlibs"
