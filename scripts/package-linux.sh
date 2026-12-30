#!/bin/bash
# Builds Linux release assets (deb, rpm, Arch package, AppImage, tar.gz and a
# raw binary for the in-app updater). Works on Ubuntu/Debian runners.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${VERSION:-$(grep '^version = "' "$ROOT/Cargo.toml" | head -1 | cut -d'"' -f2)}"
# Debian, RPM and Arch package metadata do not accept Cargo's hyphen prerelease form.
DEB_VERSION="${VERSION//-/\~}"
RPM_VERSION="${VERSION%%-*}"
RPM_RELEASE=1
if [[ "$VERSION" == *-* ]]; then
    RPM_RELEASE="0.${VERSION#*-}"
    RPM_RELEASE="${RPM_RELEASE//-/.}"
fi
# pacman takes 0.2.0alpha.1 for older than 0.2.0, but 0.2.0.alpha.1 for newer.
ARCH_VERSION="${VERSION/-/}"
ARCH_VERSION="${ARCH_VERSION//-/.}"
GLIBC_MIN="${GLIBC_MIN:-2.39}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN="${1:-$TARGET/release/Kurotify}"
CLI="${2:-$TARGET/release/kurotify-cli}"
OUT="${OUT:-$ROOT/dist/linux}"

test -f "$BIN" || { echo "missing binary: $BIN"; exit 1; }
test -f "$CLI" || { echo "missing CLI: $CLI"; exit 1; }
mkdir -p "$OUT"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
COMMON="$WORK/common"
mkdir -p "$COMMON/usr/bin" "$COMMON/usr/share/applications" \
         "$COMMON/usr/share/icons/hicolor/512x512/apps" \
         "$COMMON/usr/share/metainfo" \
         "$COMMON/usr/share/doc/kurotify"

install -m 755 "$BIN" "$COMMON/usr/bin/Kurotify"
install -m 755 "$CLI" "$COMMON/usr/bin/kurotify-cli"
strip --strip-unneeded "$COMMON/usr/bin/Kurotify" "$COMMON/usr/bin/kurotify-cli" 2>/dev/null || true
install -m 755 "$COMMON/usr/bin/Kurotify" "$OUT/Kurotify-${VERSION}-linux-x86_64"
install -m 644 "$ROOT/assets/kurotify_logo_512.png" "$COMMON/usr/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png"
install -m 644 "$ROOT/packaging/linux/io.github.kurozu.Kurotify.desktop" "$COMMON/usr/share/applications/io.github.kurozu.Kurotify.desktop"
install -m 644 "$ROOT/packaging/linux/io.github.kurozu.Kurotify.metainfo.xml" "$COMMON/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml"
KIND=""
if [[ "$VERSION" == *-* ]]; then
    KIND=' type="development"'
fi
sed -i -E "s|<release version=\"[^\"]*\" date=\"[^\"]*\"( type=\"[^\"]*\")?|<release version=\"$VERSION\" date=\"$(date -u +%F)\"$KIND|" \
    "$COMMON/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml"
install -m 644 "$ROOT/README.md" "$COMMON/usr/share/doc/kurotify/README.md"
install -m 644 "$ROOT/LINUX.md" "$COMMON/usr/share/doc/kurotify/LINUX.md"
install -m 644 "$ROOT/LICENSE" "$COMMON/usr/share/doc/kurotify/LICENSE"
if [ -f "$ROOT/crates/kurotify-core/src/playplay/data/NOTICE.md" ]; then
    install -m 644 "$ROOT/crates/kurotify-core/src/playplay/data/NOTICE.md" "$COMMON/usr/share/doc/kurotify/PLAYPLAY_NOTICE.md"
fi

cat > "$COMMON/usr/share/doc/kurotify/copyright" <<EOF
Kurotify ${VERSION}
Copyright (c) 2026 Kurozu (Kurozu Heavy)

MIT License (full text in /usr/share/doc/kurotify/LICENSE)

Third-party notices:
The compiled binary embeds PlayPlay clean-room resources derived from
SpotiRip-Lossless (https://github.com/mcbabel/SpotiRip-Lossless), licensed
CC BY-NC-SA 4.0 (https://creativecommons.org/licenses/by-nc-sa/4.0/).
See PLAYPLAY_NOTICE.md.
EOF

# Debian / Ubuntu
cp -a "$COMMON" "$WORK/deb"
mkdir -p "$WORK/deb/DEBIAN"
SIZE=$(du -sk "$COMMON" | cut -f1)
cat > "$WORK/deb/DEBIAN/control" <<EOF
Package: kurotify
Version: ${DEB_VERSION}
Section: sound
Priority: optional
Architecture: amd64
Maintainer: Kurozu (Kurozu Heavy) <kurozu-z@users.noreply.github.com>
Installed-Size: ${SIZE}
Depends: libc6 (>= ${GLIBC_MIN}), libasound2t64, libssl3t64, libgcc-s1, libzstd1, zlib1g, libxkbcommon0, libx11-6, libwayland-client0, libvulkan1
Recommends: xdg-utils, zenity | kdialog, mesa-vulkan-drivers
Description: Independent Spotify client with Liquid Glass UI
 Kurotify is a native Spotify client built in Rust with its own playback engine.
 It supports browsing, search, library, playlists, queue/autoplay, lyrics,
 equalizer with effects, local files and Discord Rich Presence.
EOF
dpkg-deb --build --root-owner-group "$WORK/deb" "$OUT/kurotify_${VERSION}_amd64.deb" >/dev/null

# RPM
mkdir -p "$WORK/rpm-src/kurotify-${VERSION}" "$WORK/rpmbuild/SPECS" "$WORK/rpmbuild/SOURCES"
cp -a "$COMMON/." "$WORK/rpm-src/kurotify-${VERSION}/"
tar -C "$WORK/rpm-src" -czf "$WORK/rpmbuild/SOURCES/kurotify-${VERSION}.tar.gz" "kurotify-${VERSION}"
cat > "$WORK/rpmbuild/SPECS/kurotify.spec" <<EOF
%global debug_package %{nil}
Name: kurotify
Version: ${RPM_VERSION}
Release: ${RPM_RELEASE}
Summary: Independent Spotify client with Liquid Glass UI
License: MIT AND CC-BY-NC-SA-4.0
BuildArch: x86_64
Source0: kurotify-${VERSION}.tar.gz
Requires: glibc >= ${GLIBC_MIN}, alsa-lib, openssl-libs, libgcc, zstd, zlib, libxkbcommon, libX11, wayland-client, vulkan-loader
%description
Kurotify is a native Spotify client built in Rust with its own playback engine.
It supports browsing, search, library, playlists, queue/autoplay, lyrics,
equalizer with effects, local files and Discord Rich Presence.
%prep
%setup -q -n kurotify-${VERSION}
%build
%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications %{buildroot}/usr/share/metainfo %{buildroot}/usr/share/icons/hicolor/512x512/apps %{buildroot}/usr/share/doc/kurotify
install -m 0755 usr/bin/Kurotify %{buildroot}/usr/bin/Kurotify
install -m 0755 usr/bin/kurotify-cli %{buildroot}/usr/bin/kurotify-cli
install -m 0644 usr/share/applications/io.github.kurozu.Kurotify.desktop %{buildroot}/usr/share/applications/io.github.kurozu.Kurotify.desktop
install -m 0644 usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml %{buildroot}/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml
install -m 0644 usr/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png %{buildroot}/usr/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png
cp -a usr/share/doc/kurotify/. %{buildroot}/usr/share/doc/kurotify/
%files
/usr/bin/Kurotify
/usr/bin/kurotify-cli
/usr/share/applications/io.github.kurozu.Kurotify.desktop
/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml
/usr/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png
/usr/share/doc/kurotify
%changelog
* Wed Dec 30 2026 Kurozu (Kurozu Heavy) <kurozu-z@users.noreply.github.com> - ${RPM_VERSION}-${RPM_RELEASE}
- Kurotify ${VERSION}
EOF
rpmbuild --define "_topdir $WORK/rpmbuild" -bb "$WORK/rpmbuild/SPECS/kurotify.spec" > "$WORK/rpmbuild.log" 2>&1 || { tail -60 "$WORK/rpmbuild.log"; exit 1; }
cp "$(find "$WORK/rpmbuild/RPMS" -name '*.rpm' | head -1)" "$OUT/kurotify-${VERSION}-1.x86_64.rpm"

# Portable tar.gz
mkdir -p "$WORK/tar/kurotify-${VERSION}-linux-x86_64"
cp "$COMMON/usr/bin/Kurotify" "$COMMON/usr/bin/kurotify-cli" "$ROOT/assets/kurotify_logo_512.png" \
   "$COMMON/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml" \
   "$ROOT/README.md" "$ROOT/LINUX.md" "$ROOT/LICENSE" "$COMMON/usr/share/doc/kurotify/copyright" \
   "$WORK/tar/kurotify-${VERSION}-linux-x86_64/"
if [ -f "$COMMON/usr/share/doc/kurotify/PLAYPLAY_NOTICE.md" ]; then
    cp "$COMMON/usr/share/doc/kurotify/PLAYPLAY_NOTICE.md" "$WORK/tar/kurotify-${VERSION}-linux-x86_64/"
fi
cat > "$WORK/tar/kurotify-${VERSION}-linux-x86_64/install.sh" <<'EOF'
#!/bin/sh
set -eu
DIR="$(cd "$(dirname "$0")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin"
case "${XDG_DATA_HOME:-}" in
    /*) DATA="$XDG_DATA_HOME" ;;
    *) DATA="$PREFIX/share" ;;
esac
# A backslash is needed once for the quotes of Exec and once more for the value they are in.
EXEC="$(printf '%s' "$BIN/Kurotify" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')"
mkdir -p "$BIN" "$DATA/applications" "$DATA/metainfo" "$DATA/icons/hicolor/512x512/apps"
install -m 755 "$DIR/Kurotify" "$BIN/Kurotify"
install -m 755 "$DIR/kurotify-cli" "$BIN/kurotify-cli"
install -m 644 "$DIR/kurotify_logo_512.png" "$DATA/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png"
install -m 644 "$DIR/io.github.kurozu.Kurotify.metainfo.xml" "$DATA/metainfo/io.github.kurozu.Kurotify.metainfo.xml"
cat > "$DATA/applications/io.github.kurozu.Kurotify.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Kurotify
GenericName=Music Player
Comment=Independent Spotify client
Exec="$EXEC"
Icon=io.github.kurozu.Kurotify
Terminal=false
Categories=AudioVideo;Audio;Player;
Keywords=music;spotify;player;streaming;
StartupNotify=true
StartupWMClass=io.github.kurozu.Kurotify
DESKTOP
chmod 644 "$DATA/applications/io.github.kurozu.Kurotify.desktop"
echo "Installed: $BIN/Kurotify"
EOF
chmod 755 "$WORK/tar/kurotify-${VERSION}-linux-x86_64/Kurotify" "$WORK/tar/kurotify-${VERSION}-linux-x86_64/kurotify-cli" "$WORK/tar/kurotify-${VERSION}-linux-x86_64/install.sh"
tar -C "$WORK/tar" -czf "$OUT/kurotify-${VERSION}-linux-x86_64.tar.gz" "kurotify-${VERSION}-linux-x86_64"

# AppImage
APPDIR="$WORK/AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/metainfo" "$APPDIR/usr/share/doc/kurotify"
cp -a "$COMMON/." "$APPDIR/"
cp "$COMMON/usr/share/applications/io.github.kurozu.Kurotify.desktop" "$APPDIR/io.github.kurozu.Kurotify.desktop"
cp "$ROOT/assets/kurotify_logo_512.png" "$APPDIR/io.github.kurozu.Kurotify.png"
cp "$ROOT/assets/kurotify_logo_512.png" "$APPDIR/.DirIcon"
printf '#!/bin/sh\nset -e\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/usr/bin/Kurotify" "$@"\n' > "$APPDIR/AppRun"
chmod 755 "$APPDIR/AppRun"
TOOLS="${TOOLS:-$ROOT/dist/.cache-tools}"
mkdir -p "$TOOLS"
APPIMAGETOOL="${APPIMAGETOOL:-$TOOLS/appimagetool-x86_64.AppImage}"
if [ ! -x "$APPIMAGETOOL" ]; then
    curl -L --fail --retry 3 -m 180 -o "$APPIMAGETOOL" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
    chmod +x "$APPIMAGETOOL"
fi
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" --no-appstream "$APPDIR" "$OUT/Kurotify-${VERSION}-x86_64.AppImage" > "$WORK/appimagetool.log" 2>&1 || { cat "$WORK/appimagetool.log"; exit 1; }

# Arch Linux
AROOT="$WORK/arch"
mkdir -p "$AROOT/usr/bin" "$AROOT/usr/share/applications" "$AROOT/usr/share/metainfo" "$AROOT/usr/share/icons/hicolor/512x512/apps" "$AROOT/usr/share/doc/kurotify"
cp "$COMMON/usr/bin/Kurotify" "$COMMON/usr/bin/kurotify-cli" "$AROOT/usr/bin/"
cp "$COMMON/usr/share/applications/io.github.kurozu.Kurotify.desktop" "$AROOT/usr/share/applications/"
cp "$COMMON/usr/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml" "$AROOT/usr/share/metainfo/"
cp "$COMMON/usr/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png" "$AROOT/usr/share/icons/hicolor/512x512/apps/"
cp -a "$COMMON/usr/share/doc/kurotify/." "$AROOT/usr/share/doc/kurotify/"
BUILDDATE=$(date +%s)
SIZE=$(du -sb "$AROOT" | cut -f1)
cat > "$AROOT/.PKGINFO" <<EOF
# Generated by package script
pkgname = kurotify
pkgbase = kurotify
pkgver = ${ARCH_VERSION}-1
pkgdesc = Independent Spotify client with Liquid Glass UI
builddate = ${BUILDDATE}
packager = Kurozu (Kurozu Heavy) <kurozu-z@users.noreply.github.com>
size = ${SIZE}
arch = x86_64
license = MIT
license = CC-BY-NC-SA-4.0
depend = glibc>=${GLIBC_MIN}
depend = alsa-lib
depend = openssl
depend = gcc-libs
depend = zstd
depend = zlib
depend = libxkbcommon
depend = libx11
depend = wayland
depend = vulkan-icd-loader
optdepend = xdg-utils: open links in browser
optdepend = zenity: folder picker
optdepend = kdialog: folder picker
optdepend = mesa: software Vulkan fallback
EOF
cat > "$AROOT/.BUILDINFO" <<EOF
format = 2
pkgname = kurotify
pkgbase = kurotify
pkgver = ${ARCH_VERSION}-1
pkgarch = x86_64
packager = Kurozu (Kurozu Heavy) <kurozu-z@users.noreply.github.com>
builddate = ${BUILDDATE}
builddir = /build
EOF
(cd "$AROOT" && LC_ALL=C.UTF-8 bsdtar --format=mtree --options='!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link' --uid 0 --gid 0 -czf "$WORK/mtree" .)
mv "$WORK/mtree" "$AROOT/.MTREE"
tar --zstd --numeric-owner --owner=0 --group=0 -cf "$OUT/kurotify-${VERSION}-1-x86_64.pkg.tar.zst" -C "$AROOT" .PKGINFO .BUILDINFO .MTREE usr

(
  cd "$OUT"
  sha256sum "kurotify_${VERSION}_amd64.deb" \
            "kurotify-${VERSION}-1.x86_64.rpm" \
            "kurotify-${VERSION}-1-x86_64.pkg.tar.zst" \
            "kurotify-${VERSION}-linux-x86_64.tar.gz" \
            "Kurotify-${VERSION}-x86_64.AppImage" \
            "Kurotify-${VERSION}-linux-x86_64" > SHA256SUMS.txt
)
ls -lh "$OUT" | tail -12
