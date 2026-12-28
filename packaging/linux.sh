#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 022
export VERSION="${1:-0.1.0}"
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
tools=target/pack-tools
mkdir -p "$tools" target/dist
fetch() {
  local asset="$tools/$1"
  if [[ ! -f $asset ]]; then
    curl -fLsS --retry 3 "$2" -o "$asset.part"
    mv "$asset.part" "$asset"
  fi
  echo "$3  $asset" | sha256sum --check
}
fetch nfpm.tgz https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz 494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
fetch appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03
fetch runtime https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46
tar -xzf "$tools/nfpm.tgz" -C "$tools" nfpm
chmod +x "$tools/appimagetool"
out="target/dist/SkillDock-$VERSION-linux-x86_64"
for fmt in deb rpm; do
  "$tools/nfpm" package -f packaging/nfpm.yaml -p "$fmt" -t "$out.$fmt"
done
dir=$(mktemp -d target/SkillDock.AppDir.XXXXXX)
chmod 755 "$dir"
install -Dm755 target/release/skilldock "$dir/usr/bin/skilldock"
install -m644 packaging/skilldock.{desktop,svg} "$dir/"
ln -s usr/bin/skilldock "$dir/AppRun"
ln -s skilldock.svg "$dir/.DirIcon"
ARCH=x86_64 "$tools/appimagetool" --appimage-extract-and-run --runtime-file "$tools/runtime" -n "$dir" "$out.AppImage"
