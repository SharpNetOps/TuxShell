#!/bin/bash
# Called by xtask with a fresh staging directory and the Cargo version.
set -euo pipefail
stage=$1
version=$2
out="$stage/out"
mkdir -p "$out"
install -Dm755 "$stage/tuxshell" "$stage/usr/bin/tuxshell"
install -Dm644 LICENSE "$stage/usr/share/licenses/tuxshell/LICENSE"
install -Dm644 packaging/tuxshell.desktop "$stage/usr/share/applications/tuxshell.desktop"
icon="$stage/usr/share/icons/hicolor/256x256/apps/tuxshell.png"
mkdir -p "$(dirname "$icon")"
convert 'assets/TuxShell.ico[6]' -strip "$icon"
desktop-file-validate "$stage/usr/share/applications/tuxshell.desktop"
tar --owner=0 --group=0 -C "$stage" -czf "$out/TuxShell-v$version-linux-x86_64.tar.gz" usr

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<EOF
Package: tuxshell
Version: $version-1
Architecture: amd64
Section: net
Priority: optional
Maintainer: SharpNetOps <SharpNetOps@users.noreply.github.com>
Homepage: https://github.com/SharpNetOps/TuxShell
Depends: libc6 (>= 2.36), libgcc-s1, libsecret-1-0, libgl1, libegl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1, fonts-dejavu-core
Recommends: gnome-keyring, xdg-desktop-portal, fonts-dejavu-extra
Description: SSH client with saved hosts and tabbed terminals
EOF
mkdir "$stage/deb"
cp -al "$stage/usr" "$stage/DEBIAN" "$stage/deb/"
dpkg-deb --root-owner-group --build "$stage/deb" "$out/tuxshell_${version}-1_amd64.deb"
rpmbuild -bb --define "_topdir $stage/rpm" --define "_rpmdir $out" \
    --define "_rpmfilename %{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}.rpm" \
    --define "appversion $version" --define "payload $stage/usr" packaging/tuxshell.spec
dpkg-deb --contents "$out"/*.deb > /dev/null
rpm -K "$out"/*.rpm
tar -tzf "$out"/*.tar.gz > /dev/null
mkdir -p dist
mv "$out"/* dist/
