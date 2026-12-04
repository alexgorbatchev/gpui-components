set positional-arguments

# Where setup links libraries whose -dev packages are not installed.
export LIBRARY_PATH := justfile_directory() / ".cache/linkdeps"

default:
    @just --list

# Prepare development dependencies
setup: link
    cargo fetch --locked

# Make the linked system libraries available
[private]
link:
    bash scripts/link-linux-libs.sh

# Run the tests; a name filters them
test *filter: link
    cargo test --locked --lib --examples "$@"
    cargo test --locked --doc

# Open an example in a window
example name="column_tree": link
    cargo run --locked --example "$1"

# List, capture, or open a gpui-screenshots scene for an example
screenshots name +args: link
    example=$1; shift; cargo run --locked --example "$example" -- "$@"

# Apply formatting
fmt:
    cargo fmt --all

# Fail on unformatted files without rewriting them
fmt-check:
    cargo fmt --all -- --check

# Run Clippy with warnings as errors
lint: link
    cargo clippy --locked --all-targets -- -D warnings

# Require 90% line and function coverage
coverage: link
    cargo llvm-cov --locked --lib --ignore-filename-regex '/tests\.rs' --fail-under-lines 90 --fail-under-functions 90

# Validate without modifying files
check: fmt-check lint test

# Remove ignored, reinstallable outputs and expired scratch files
clean:
    #!/bin/sh
    set -eu
    git config --no-includes --file .cleanup --list >/dev/null
    targets=$(git config --no-includes --file .cleanup --get-all clean.path) || test "$?" -eq 1
    printf '%s\n' "$targets" | while IFS= read -r target; do
        case "$target" in
            '') continue ;;
            /*|../*|*/../*|*/..|..|.|./*|*/./*) exit 1 ;;
            */) [ -d "$target" ] && [ ! -L "${target%/}" ] || continue ;;
            *) [ -f "$target" ] && [ ! -L "$target" ] || continue ;;
        esac
        git --literal-pathspecs clean -fdX -- "$target"
    done
    if [ -d .tmp ] && [ ! -L .tmp ] && git check-ignore -q -- .tmp/; then
        find .tmp -xdev -mindepth 1 -maxdepth 1 -type f -mtime +0 -ctime +0 \
            -exec git --literal-pathspecs clean -fX -- {} +
    fi
