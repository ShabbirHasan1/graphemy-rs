#!/usr/bin/env bash

version="0.3.0"

origin=${pwd}
cd ../..

# build binaries
cargo build --package graphemy_editor --release --target x86_64-pc-windows-gnu
cargo build --package graphemy_cli --release --target x86_64-pc-windows-gnu

# compress binaries
zip -j release/graphemy_v${version}_x86_64_windows.tar.gz target/x86_64-pc-windows-gnu/release/graphemy_cli.exe target/x86_64-pc-windows-gnu/release/graphemy_editor.exe
zip -j release/graphemy_cli_v${version}_x86_64_windows.tar.gz target/x86_64-pc-windows-gnu/release/graphemy_cli.exe
zip -j release/graphemy_editor_v${version}_x86_64_windows.tar.gz target/x86_64-pc-windows-gnu/release/graphemy_editor.exe

cd $origin