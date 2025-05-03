#!/usr/bin/env bash

version="0.3.0"

# build binaries
cargo build --package graphemy_editor --release
cargo build --package graphemy_cli --release

if [ -n "$IN_NIX_SHELL" ]; then
    patchelf --set-interpreter "/lib/ld-linux.so.2" target/release/graphemy_editor
    patchelf --set-interpreter "/lib/ld-linux.so.2" target/release/graphemy_cli
fi

# compress binaries
tar -czf release/graphemy_v${version}_x86_64_linux.tar.gz -C target/release graphemy_cli graphemy_editor
tar -czf release/graphemy_cli_v${version}_x86_64_linux.tar.gz -C target/release graphemy_cli
tar -czf release/graphemy_editor_v${version}_x86_64_linux.tar.gz -C target/release graphemy_editor