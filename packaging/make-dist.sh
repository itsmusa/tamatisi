#!/bin/sh
# Build the Linux release tarball from an existing release binary.
# This script builds nothing: run `cargo build --release` first.
set -eu

repo_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_dir"

binary=target/release/tamatisi
if [ ! -x "$binary" ]; then
    echo "make-dist.sh: $binary is missing; run 'cargo build --release' first." >&2
    exit 1
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
if [ -z "$version" ]; then
    echo "make-dist.sh: cannot read the version from Cargo.toml" >&2
    exit 1
fi

name="tamatisi-$version-linux-x86_64"
dist=target/dist
stage="$dist/$name"
tarball="$dist/$name.tar.gz"

rm -rf "$stage" "$tarball" "$tarball.sha256"
mkdir -p "$stage/icons/hicolor"

install -m 755 "$binary" "$stage/tamatisi"
install -m 644 LICENSE THIRD-PARTY.md README.md "$stage/"
install -m 644 packaging/tamatisi.desktop "$stage/tamatisi.desktop"
install -m 644 packaging/io.github.itsmusa.Tamatisi.metainfo.xml "$stage/"

# Keep the Icon Theme layout (scalable/ and NNxNN/apps/*.png).
(cd packaging/icons/hicolor && find . -type f -print) | while IFS= read -r rel; do
    install -D -m 644 "packaging/icons/hicolor/$rel" "$stage/icons/hicolor/$rel"
done

cat > "$stage/install.sh" <<'INSTALL'
#!/bin/sh
# Install Tamatisi for the current user. Run from the unpacked release folder.
set -eu

if [ "$(id -u)" -eq 0 ]; then
    echo "install.sh installs for one user; do not run it as root." >&2
    exit 1
fi

src_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
: "${HOME:?HOME is not set}"
prefix=${PREFIX:-$HOME/.local}
bindir=$prefix/bin
appdir=$prefix/share/applications
icondir=$prefix/share/icons/hicolor
metadir=$prefix/share/metainfo

install -d "$bindir" "$appdir" "$metadir"
install -m 755 "$src_dir/tamatisi" "$bindir/tamatisi"

for f in "$src_dir"/icons/hicolor/*/apps/tamatisi.*; do
    [ -e "$f" ] || continue
    rel=${f#"$src_dir"/icons/hicolor/}
    install -D -m 644 "$f" "$icondir/$rel"
done

# Rewrite Exec to the installed binary, escaping the desktop-entry value.
escaped=$(printf '%s' "$bindir/tamatisi" | sed 's/\\/\\\\/g; s/"/\\"/g; s/`/\\`/g; s/\$/\\$/g')
sed "s|^Exec=.*|Exec=\"$escaped\"|" "$src_dir/tamatisi.desktop" > "$appdir/tamatisi.desktop"

install -m 644 "$src_dir/io.github.itsmusa.Tamatisi.metainfo.xml" "$metadir/"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$appdir" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q "$icondir" >/dev/null 2>&1 || true
fi

printf 'Installed Tamatisi to %s\n' "$bindir/tamatisi"
INSTALL
chmod 755 "$stage/install.sh"

tar -czf "$tarball" -C "$dist" "$name"
(cd "$dist" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")

printf '%s\n' "$tarball"
