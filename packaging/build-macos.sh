#!/usr/bin/env bash
# Baut den macOS-Installer (.pkg, nur Apple Silicon) aus target/bundled.
# Aufruf: packaging/build-macos.sh <version>
set -euo pipefail

VERSION="${1:?Version fehlt}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUNDLED="$ROOT/target/bundled"
NAME="thisismade CSEQ-B"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$WORK/vst3" "$WORK/clap" "$ROOT/dist"
cp -R "$BUNDLED/$NAME.vst3" "$WORK/vst3/"
cp -R "$BUNDLED/$NAME.clap" "$WORK/clap/"

# Ad-hoc-Signatur (keine Apple-Developer-ID vorhanden)
codesign --force --deep --sign - "$WORK/vst3/$NAME.vst3"
codesign --force --deep --sign - "$WORK/clap/$NAME.clap"

pkgbuild --root "$WORK/vst3" --identifier de.thisismade.cseqb.vst3 --version "$VERSION" \
  --install-location "/Library/Audio/Plug-Ins/VST3" "$WORK/vst3.pkg"
pkgbuild --root "$WORK/clap" --identifier de.thisismade.cseqb.clap --version "$VERSION" \
  --install-location "/Library/Audio/Plug-Ins/CLAP" "$WORK/clap.pkg"

cat > "$WORK/distribution.xml" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>thisismade CSEQ-B $VERSION</title>
  <options customize="allow" require-scripts="false" hostArchitectures="arm64"/>
  <domains enable_localSystem="true"/>
  <choices-outline>
    <line choice="vst3"/>
    <line choice="clap"/>
  </choices-outline>
  <choice id="vst3" title="VST3"><pkg-ref id="de.thisismade.cseqb.vst3"/></choice>
  <choice id="clap" title="CLAP"><pkg-ref id="de.thisismade.cseqb.clap"/></choice>
  <pkg-ref id="de.thisismade.cseqb.vst3" version="$VERSION">vst3.pkg</pkg-ref>
  <pkg-ref id="de.thisismade.cseqb.clap" version="$VERSION">clap.pkg</pkg-ref>
</installer-gui-script>
EOF

productbuild --distribution "$WORK/distribution.xml" --package-path "$WORK" \
  "$ROOT/dist/thisismade-CSEQ-B-$VERSION-macOS.pkg"
echo "dist/thisismade-CSEQ-B-$VERSION-macOS.pkg"
