#!/bin/sh

# Exit on error
set -e

# OUT_DIR is specified by the rust build environment
if [ -z "$OUT_DIR" ]; then
    echo "OUT_DIR not specified"
    exit 1
fi
# TARGET is specified by the rust build environment
if [ -z "$TARGET" ]; then
    echo "TARGET not specified"
    exit 1
fi

RAPIDSNARK_VERSION=v0.1.0
BASE_URL=${RAPIDSNARK_DOWNLOAD_BASE_URL:-https://github.com/iden3/rapidsnark/releases/download/$RAPIDSNARK_VERSION}

BUILD_DIR=$OUT_DIR/rapidsnark
LIB_DIR=$BUILD_DIR/$TARGET

REQUIRED_LIBS="librapidsnark.a libfr.a libfq.a libgmp.a libbls12381fr.a libbls12381fq.a"

ARCH=$(echo "$TARGET" | cut -d'-' -f1)

# Apple assets are universal archives, which rustc rejects when bundling a static
# library ("Unsupported archive identifier"), so thin them to LIPO_ARCH.
#
# build.rs asks for both static and dylib, which rustc resolves to one
# -lrapidsnark after -lstdc++. GNU ld cannot satisfy that from the archive, so
# Linux also needs SHARED_LIB. https://github.com/zkmopro/rust-rapidsnark/pull/11
LIPO_ARCH=
SHARED_LIB=
case "$TARGET" in
    aarch64-apple-ios)
        SLUG=iOS
        LIPO_ARCH=arm64
        ;;
    aarch64-apple-ios-sim)
        SLUG=iOS-Simulator
        LIPO_ARCH=arm64
        ;;
    # Rejected by ensure_arch: the simulator libfr.a and libfq.a are arm64 only.
    x86_64-apple-ios)
        SLUG=iOS-Simulator
        LIPO_ARCH=x86_64
        ;;
    aarch64-apple-darwin)
        SLUG=macOS-arm64
        LIPO_ARCH=arm64
        ;;
    x86_64-apple-darwin)
        SLUG=macOS-x86_64
        LIPO_ARCH=x86_64
        ;;
    aarch64-linux-android) SLUG=android-arm64 ;;
    x86_64-linux-android) SLUG=android-x86_64 ;;
    *)
        case "$ARCH" in
            aarch64 | arm64)
                SLUG=linux-arm64
                SHARED_LIB=librapidsnark.so
                ;;
            x86_64 | amd64)
                SLUG=linux-x86_64
                SHARED_LIB=librapidsnark.so
                ;;
            *)
                echo "No rapidsnark prebuilt covers target $TARGET (architecture $ARCH)."
                echo "Set RAPIDSNARK_LIB_DIR to a directory containing $REQUIRED_LIBS to build against your own."
                exit 1
                ;;
        esac
        echo "No prebuilt matches $TARGET exactly, falling back to the generic $SLUG build."
        ;;
esac

ASSET=rapidsnark-$SLUG-$RAPIDSNARK_VERSION.zip

# Regenerate with:
#   gh api repos/iden3/rapidsnark/releases/tags/$RAPIDSNARK_VERSION \
#     --jq '.assets[] | "\(.name) \(.digest)"'
case "$SLUG" in
    iOS) SHA256=775ffffb58fed4704b585a1f7481c83fda6b620d94876fb737f9770798ee6956 ;;
    iOS-Simulator) SHA256=fcea04dfd45586c7015f001827d5dcdf51a858983cb2fb28d8cd760d05d5870c ;;
    macOS-arm64) SHA256=796bb2a6dfb62319ebb3fb48459d5c246c1cb1981ebd31a9ffce662c0f962aa0 ;;
    macOS-x86_64) SHA256=7d10b054a1a1a3a0a60f59ff78b79b7953f206cabfb71e36a8e4f22fc1da6195 ;;
    android-arm64) SHA256=8a060df6d45eba9ebe25b5b638c985051c00412c35c0120d8379b5c1add45873 ;;
    android-x86_64) SHA256=41c605a5ba976b826bfb9b73dfa1ed22b2aac86508b2d4759128f88ef7cb4901 ;;
    linux-arm64) SHA256=c6e6858111c6518a8ea5808b43e6900091b1d5d006c4fbe8a61727bf1c13a4b5 ;;
    linux-x86_64) SHA256=b0a57c58a0d6ec39f2d5f1930411a56ca21d2d49030ce0216c70e14a5a33f392 ;;
esac

verify_checksum() {
    zip_file="$1"
    expected="$2"

    if command -v shasum > /dev/null 2>&1; then
        actual=$(shasum -a 256 "$zip_file" | cut -d' ' -f1)
    else
        actual=$(sha256sum "$zip_file" | cut -d' ' -f1)
    fi

    if [ "$actual" != "$expected" ]; then
        echo "Checksum mismatch for $zip_file"
        echo "  expected $expected"
        echo "  actual   $actual"
        return 1
    fi
}

# Upstream coverage is uneven per library, so reject a mismatch here rather than
# leave it to surface when an app links the rlib.
ensure_arch() {
    lib_file="$1"
    arch_name="$2"

    info=$(lipo -info "$lib_file" 2> /dev/null) || return 0

    case "$info" in
        'Architectures in the fat file'*)
            if ! echo "$info" | tr ' ' '\n' | grep -qx "$arch_name"; then
                echo "$(basename "$lib_file") in $ASSET has no $arch_name slice."
                report_missing_arch "$arch_name"
                return 1
            fi
            lipo -thin "$arch_name" -output "$lib_file.thin" "$lib_file" || return 1
            mv "$lib_file.thin" "$lib_file"
            ;;
        *)
            actual=${info##*: }
            if [ "$actual" != "$arch_name" ]; then
                echo "$(basename "$lib_file") in $ASSET is $actual, but $TARGET needs $arch_name."
                report_missing_arch "$arch_name"
                return 1
            fi
            ;;
    esac
}

report_missing_arch() {
    echo "Upstream does not publish an $1 build of every library in $ASSET."
    echo "Set RAPIDSNARK_LIB_DIR to a directory holding $1 builds of $REQUIRED_LIBS to build this target."
}

# Every library, so an interrupted build cannot look finished.
unpacked=yes
for lib in $REQUIRED_LIBS $SHARED_LIB; do
    if [ ! -f "$LIB_DIR/$lib" ]; then
        unpacked=no
        break
    fi
done
if [ "$unpacked" = yes ]; then
    exit 0
fi
rm -rf "$LIB_DIR"

mkdir -p "$LIB_DIR"
ZIP_FILE=$BUILD_DIR/$ASSET

echo "Downloading $ASSET from $BASE_URL"
if ! curl -fSL -o "$ZIP_FILE" "$BASE_URL/$ASSET"; then
    echo "Failed to download $BASE_URL/$ASSET"
    echo "Set RAPIDSNARK_DOWNLOAD_BASE_URL to use a mirror, or RAPIDSNARK_LIB_DIR to build against local libraries."
    exit 1
fi

verify_checksum "$ZIP_FILE" "$SHA256"

EXTRACT_DIR=$BUILD_DIR/extract-$SLUG
rm -rf "$EXTRACT_DIR"
mkdir -p "$EXTRACT_DIR"

echo "Unzipping $ASSET"
unzip -q "$ZIP_FILE" -d "$EXTRACT_DIR"

# The iOS assets keep these at the top level, other platforms nest them in lib/.
for lib in $REQUIRED_LIBS $SHARED_LIB; do
    src=$(find "$EXTRACT_DIR" -type f -name "$lib" | head -1)
    if [ -z "$src" ]; then
        echo "$ASSET does not contain $lib"
        rm -rf "$LIB_DIR" "$EXTRACT_DIR"
        exit 1
    fi
    cp "$src" "$LIB_DIR/$lib"

    if [ -n "$LIPO_ARCH" ] && ! ensure_arch "$LIB_DIR/$lib" "$LIPO_ARCH"; then
        rm -rf "$LIB_DIR" "$EXTRACT_DIR"
        exit 1
    fi
done

rm -rf "$EXTRACT_DIR" "$ZIP_FILE"

echo "rapidsnark libraries for $TARGET ready in $LIB_DIR"
