#!/usr/bin/env bash

version="0.5.0"

# build binaries
echo "building linux binaries"
cargo build --package graphemy_editor --release
cargo build --package graphemy_cli --release

echo "building windows binaries"
cargo build --package graphemy_editor --release --target x86_64-pc-windows-gnu
cargo build --package graphemy_cli --release --target x86_64-pc-windows-gnu

# compress binaries
echo "compressing linux binaries"
tar -czf release/graphemy_v${version}_x86_64_linux.tar.gz -C target/release graphemy_cli graphemy_editor
tar -czf release/graphemy_cli_v${version}_x86_64_linux.tar.gz -C target/release graphemy_cli
tar -czf release/graphemy_editor_v${version}_x86_64_linux.tar.gz -C target/release graphemy_editor

echo "compressing windows binaries"
zip -j release/graphemy_v${version}_x86_64_windows.zip target/x86_64-pc-windows-gnu/release/graphemy_cli.exe target/x86_64-pc-windows-gnu/release/graphemy_editor.exe
zip -j release/graphemy_cli_v${version}_x86_64_windows.zip target/x86_64-pc-windows-gnu/release/graphemy_cli.exe
zip -j release/graphemy_editor_v${version}_x86_64_windows.zip target/x86_64-pc-windows-gnu/release/graphemy_editor.exe