#!/bin/sh
# Builds the Rust core as build/lib/libpce.a (and macpce-cli).
#   scripts/build-core.sh              this Mac's architecture
#   PROFILE=quick scripts/build-core.sh  the same, in seconds, and a little slower to run
#   UNIVERSAL=1 scripts/build-core.sh  Apple silicon and Intel
set -e
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=26.0
mkdir -p build/lib build/bin
if [ -n "$UNIVERSAL" ]; then
    for t in aarch64-apple-darwin x86_64-apple-darwin; do cargo build --release --target $t -p pce-ffi -p macpce-cli; done
    lipo -create target/aarch64-apple-darwin/release/libpce.a target/x86_64-apple-darwin/release/libpce.a -output build/lib/libpce.new
    lipo -create target/aarch64-apple-darwin/release/macpce-cli target/x86_64-apple-darwin/release/macpce-cli -output build/bin/macpce-cli
else
    PROFILE=${PROFILE:-release}
    cargo build --profile "$PROFILE" -p pce-ffi -p macpce-cli
    cp "target/$PROFILE/libpce.a" build/lib/libpce.new
    cp "target/$PROFILE/macpce-cli" build/bin/
fi
# SwiftPM doesn't notice when a library it links changes, so make it link again.
if cmp -s build/lib/libpce.new build/lib/libpce.a; then
    rm build/lib/libpce.new
else
    mv build/lib/libpce.new build/lib/libpce.a
    rm -f .build/out/Products/*/MacPCE .build/out/Products/*/macpce-mcp
    rm -rf .build/out/Products/*/*.xctest
fi
