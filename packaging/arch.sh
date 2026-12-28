#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^pkgver=//p' packaging/PKGBUILD)
cd dist
archive="TuxShell-v$version-linux-x86_64.tar.gz"
digest=$(sha256sum "$archive" | cut -d' ' -f1)
sed "s/ARCHIVE_SHA256/$digest/" ../packaging/PKGBUILD > PKGBUILD
makepkg --cleanbuild --clean --force --nodeps
