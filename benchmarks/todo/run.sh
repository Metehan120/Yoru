#!/bin/sh
# usage: run.sh [todos], 5150 by default; 36000 is about 250k elements
# Opens one window per run, each for about 13 seconds. Leave the mouse and keyboard alone.
cd "$(dirname "$0")" || exit 1
cargo build --release || exit 1
# a crate of its own, see its Cargo.toml
cargo build --release --manifest-path egui/Cargo.toml || exit 1
count=${1:-5150}
{
    for run in "4 toggle" "$count scroll" "$count toggle"; do
        # $run is split on purpose
        ./target/release/yoru_todo $run
        if [ "$run" != "4 toggle" ]; then ./target/release/yoru_todo $run plain; fi
        ./target/release/iced_todo $run
        ./target/release/gpui_todo $run
        if [ "$run" != "4 toggle" ]; then ./target/release/gpui_todo $run plain; fi
        ./egui/target/release/egui_todo $run
        if [ "$run" != "4 toggle" ]; then ./egui/target/release/egui_todo $run plain; fi
    done
} | tee "results-$count.txt"
