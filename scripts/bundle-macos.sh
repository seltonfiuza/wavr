#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Wavr"
BIN_NAME="wavr"
BUNDLE_ID="dev.wavr.app"
VERSION="$(awk -F'"' '/^version =/{print $2; exit}' "$ROOT_DIR/Cargo.toml")"

INSTALL=false
TARGET=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --install)
            INSTALL=true
            shift
            ;;
        --target)
            TARGET="${2:?Missing argument for --target}"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [--target <rust-triple>] [--install]"
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 1
            ;;
    esac
done

ARCH_SUFFIX=""
if [[ -n "$TARGET" ]]; then
    case "$TARGET" in
        aarch64-apple-darwin) ARCH_SUFFIX="arm64" ;;
        x86_64-apple-darwin)  ARCH_SUFFIX="x86_64" ;;
        *)                    ARCH_SUFFIX="$TARGET" ;;
    esac
else
    HOST_ARCH="$(uname -m)"
    if [[ "$HOST_ARCH" == "arm64" ]]; then
        ARCH_SUFFIX="arm64"
    else
        ARCH_SUFFIX="$HOST_ARCH"
    fi
fi

DIST_DIR="$ROOT_DIR/dist"
APP_BUNDLE="$DIST_DIR/${APP_NAME}.app"
CONTENTS_DIR="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"
ICONSET_DIR="$DIST_DIR/AppIcon.iconset"
SOURCE_ICON="$ROOT_DIR/assets/wavr-icon.png"
MASKED_PNG="$DIST_DIR/icon_masked_1024.png"

cd "$ROOT_DIR"

CARGO_ARGS=(build --release)
if [[ -f "$ROOT_DIR/Cargo.lock" ]]; then
    CARGO_ARGS+=(--locked)
fi
if [[ -n "$TARGET" ]]; then
    CARGO_ARGS+=(--target "$TARGET")
    BINARY_PATH="$ROOT_DIR/target/$TARGET/release/$BIN_NAME"
else
    BINARY_PATH="$ROOT_DIR/target/release/$BIN_NAME"
fi

echo "==> Building optimized release binary ($BIN_NAME v$VERSION · $ARCH_SUFFIX)..."
cargo "${CARGO_ARGS[@]}"

echo "==> Generating macOS app icon for ${APP_NAME}..."
mkdir -p "$DIST_DIR"
rm -rf "$ICONSET_DIR" "$APP_BUNDLE"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR" "$ICONSET_DIR"

if [[ ! -f "$SOURCE_ICON" ]]; then
    echo "Error: missing source icon at $SOURCE_ICON" >&2
    exit 1
fi

TMP_RESIZED="$DIST_DIR/icon_src_1024.png"
sips -s format png -z 1024 1024 "$SOURCE_ICON" --out "$TMP_RESIZED" >/dev/null

python3 - "$TMP_RESIZED" "$MASKED_PNG" <<'PYEOF'
import math, struct, sys, zlib

src_path, dst_path = sys.argv[1], sys.argv[2]

def read_png_rgba(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos = 8
    idat = bytearray()
    w = h = bd = ct = 0
    while pos < len(data):
        length = struct.unpack(">I", data[pos:pos+4])[0]
        tag = data[pos+4:pos+8]
        chunk = data[pos+8:pos+8+length]
        pos += 12 + length
        if tag == b"IHDR":
            w, h, bd, ct = struct.unpack(">IIBB", chunk[:10])
        elif tag == b"IDAT":
            idat.extend(chunk)
        elif tag == b"IEND":
            break
    assert bd == 8 and ct in (2, 6), f"Unsupported PNG format: bd={bd}, ct={ct}"
    bpp = 4 if ct == 6 else 3
    raw = zlib.decompress(bytes(idat))
    stride = w * bpp
    recon = bytearray(h * stride)

    def paeth(a, b, c):
        p = a + b - c
        pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
        if pa <= pb and pa <= pc:
            return a
        return b if pb <= pc else c

    i = 0
    for y in range(h):
        ftype = raw[i]
        i += 1
        row_start = y * stride
        prev_start = (y - 1) * stride
        for x in range(stride):
            val = raw[i]
            i += 1
            a = recon[row_start + x - bpp] if x >= bpp else 0
            b = recon[prev_start + x] if y > 0 else 0
            c = recon[prev_start + x - bpp] if (y > 0 and x >= bpp) else 0
            if ftype == 0:
                r = val
            elif ftype == 1:
                r = (val + a) & 0xFF
            elif ftype == 2:
                r = (val + b) & 0xFF
            elif ftype == 3:
                r = (val + ((a + b) >> 1)) & 0xFF
            elif ftype == 4:
                r = (val + paeth(a, b, c)) & 0xFF
            else:
                raise ValueError(f"Unknown PNG filter {ftype}")
            recon[row_start + x] = r
    return w, h, bpp, recon

w, h, bpp, pixels = read_png_rgba(src_path)

out_rows = []
inset = 0.085
scale = 1.0 - 2.0 * inset
half = 0.5 * scale
radius = 0.225 * scale

def clamp(v, lo=0.0, hi=1.0):
    return lo if v < lo else hi if v > hi else v

def smoothstep(e0, e1, x):
    t = clamp((x - e0) / (e1 - e0))
    return t * t * (3.0 - 2.0 * t)

for y in range(h):
    row = bytearray([0])
    ny = (y + 0.5) / h
    sy = int(clamp((ny - inset) / scale) * (h - 1))
    src_y_off = sy * w * bpp
    for x in range(w):
        nx = (x + 0.5) / w
        cx, cy = abs(nx - 0.5), abs(ny - 0.5)
        qx = max(cx - (half - radius), 0.0)
        qy = max(cy - (half - radius), 0.0)
        sdf = math.hypot(qx, qy) - radius
        alpha_mask = 1.0 - smoothstep(-0.002, 0.002, sdf)

        if alpha_mask <= 0.001:
            row.extend((0, 0, 0, 0))
            continue

        sx = int(clamp((nx - inset) / scale) * (w - 1))
        idx = src_y_off + sx * bpp
        r, g, b = pixels[idx], pixels[idx + 1], pixels[idx + 2]
        a = pixels[idx + 3] if bpp == 4 else 255
        out_a = int(round(a * alpha_mask))
        row.extend((r, g, b, out_a))
    out_rows.append(bytes(row))

def make_chunk(tag, payload):
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

png = (
    b"\x89PNG\r\n\x1a\n"
    + make_chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    + make_chunk(b"IDAT", zlib.compress(b"".join(out_rows), 6))
    + make_chunk(b"IEND", b"")
)
with open(dst_path, "wb") as f:
    f.write(png)
PYEOF

for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$MASKED_PNG" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$MASKED_PNG" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null
done

python3 - "$ICONSET_DIR" "$RESOURCES_DIR/AppIcon.icns" <<'PYEOF'
import os, struct, sys

iconset_dir, out_icns = sys.argv[1], sys.argv[2]
entries = [
    (b"icp4", "icon_16x16.png"),
    (b"icp5", "icon_32x32.png"),
    (b"icp6", "icon_32x32@2x.png"),
    (b"ic07", "icon_128x128.png"),
    (b"ic08", "icon_256x256.png"),
    (b"ic09", "icon_512x512.png"),
    (b"ic10", "icon_512x512@2x.png"),
    (b"ic11", "icon_16x16@2x.png"),
    (b"ic12", "icon_32x32@2x.png"),
    (b"ic13", "icon_128x128@2x.png"),
    (b"ic14", "icon_256x256@2x.png"),
]

chunks = bytearray()
for tag, fname in entries:
    data = open(os.path.join(iconset_dir, fname), "rb").read()
    chunks.extend(tag)
    chunks.extend(struct.pack(">I", len(data) + 8))
    chunks.extend(data)

with open(out_icns, "wb") as f:
    f.write(b"icns")
    f.write(struct.pack(">I", len(chunks) + 8))
    f.write(chunks)
PYEOF
rm -rf "$ICONSET_DIR" "$TMP_RESIZED" "$MASKED_PNG"

echo "==> Assembling ${APP_BUNDLE}..."
cp "$BINARY_PATH" "$MACOS_DIR/$BIN_NAME"
chmod +x "$MACOS_DIR/$BIN_NAME"

cat > "$CONTENTS_DIR/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

echo "==> Ad-hoc signing ${APP_BUNDLE}..."
codesign --force --deep --sign - "$APP_BUNDLE"

DMG_PATH="$DIST_DIR/${APP_NAME}-v${VERSION}-macos-${ARCH_SUFFIX}.dmg"
ZIP_PATH="$DIST_DIR/${APP_NAME}-v${VERSION}-macos-${ARCH_SUFFIX}.zip"
DMG_STAGE="$DIST_DIR/dmg_stage"
rm -rf "$DMG_STAGE" "$DMG_PATH" "$ZIP_PATH"
mkdir -p "$DMG_STAGE"
cp -R "$APP_BUNDLE" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"

echo "==> Creating macOS zip archive ${ZIP_PATH}..."
ditto -c -k --sequesterRsrc --keepParent "$APP_BUNDLE" "$ZIP_PATH"

echo "==> Creating installer disk image ${DMG_PATH}..."
if hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null 2>&1; then
    DMG_READY="yes"
else
    DMG_READY="no"
fi
rm -rf "$DMG_STAGE"

echo ""
echo "Done! Production artifacts:"
echo "  App bundle:  $APP_BUNDLE"
echo "  Zip archive: $ZIP_PATH"
if [[ "$DMG_READY" == "yes" ]]; then
    echo "  Installer:   $DMG_PATH"
fi
echo "  CLI binary:  $BINARY_PATH"

if [[ "$INSTALL" == "true" ]]; then
    echo "==> Installing to /Applications/${APP_NAME}.app..."
    rm -rf "/Applications/${APP_NAME}.app"
    cp -R "$APP_BUNDLE" "/Applications/${APP_NAME}.app"
    echo "Installed! Launch from Spotlight or: open /Applications/${APP_NAME}.app"
fi
