#!/usr/bin/env bash
# The checks a pull request must pass. CI runs this file, and also checks the minimum Rust version.
#
#   scripts/gates.sh            every gate
#   scripts/gates.sh fmt test   some of them
#
# Every requested gate runs, also after a failure; the last line names those that failed.
set -uo pipefail
cd "$(dirname "$0")/.."

gate_fmt() { cargo fmt --all --check; }
gate_clippy() { cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; }
gate_test() { cargo test --workspace --all-features --locked --quiet; }
gate_doc() { RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked --quiet; }
gate_text() { cargo xtask check-docs; }
gate_schema() { cargo xtask schemas --check; }
# The crates that run in a browser build for it, and give the same numbers there, bit by bit. The browser build is
# optimised and the native one is not at all, unlike the tests, so this also compares the two profiles.
gate_wasm() {
    local target
    target=$(target) &&
        CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo run --locked --quiet -p agreement >"$target/agreement.txt" &&
        cargo build --locked --quiet --release --target wasm32-unknown-unknown -p agreement &&
        node tools/agreement/compare.mjs "$target/agreement.txt" "$target/wasm32-unknown-unknown/release/agreement.wasm"
}
# The package for browsers prints what the program prints.
gate_browser() {
    build_browser &&
        node crates/thermo-vision-wasm/compare.mjs web/pkg "$(target)/debug/thermo-vision" examples
}
# The page shows what the program prints, in a real browser.
gate_web() {
    build_browser &&
        (
            cd web &&
                bun install --frozen-lockfile &&
                bun run types --check &&
                bun run format --check &&
                bun run lint &&
                bun run typecheck &&
                bun run test &&
                bun run build &&
                PROGRAM="$(target)/debug/thermo-vision" bun run test:browser
        )
}
target() { cargo metadata --format-version 1 --no-deps --locked | sed 's/.*"target_directory":"\([^"]*\)".*/\1/'; }
build_browser() {
    cargo build --locked --quiet -p thermo-vision-cli &&
        wasm-pack --log-level warn build crates/thermo-vision-wasm --profile wasm --target web --no-pack --out-dir ../../web/pkg --locked
}
gate_deny() { cargo deny --locked check; }
gate_book() { mdbook build book; }

all=(fmt clippy test doc text schema wasm browser web deny book)
[ $# -gt 0 ] || set -- "${all[@]}"

failed=()
for gate in "$@"; do
    if ! declare -F "gate_$gate" >/dev/null; then
        echo "unknown gate '$gate'; known: ${all[*]}" >&2
        exit 2
    fi
    echo "== $gate"
    "gate_$gate" || failed+=("$gate")
done

if [ ${#failed[@]} -gt 0 ]; then
    echo "FAILED at $(git rev-parse --short HEAD): ${failed[*]}"
    exit 1
fi
echo "PASSED at $(git rev-parse --short HEAD): $*"
