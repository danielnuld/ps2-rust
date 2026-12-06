# Contributing

Thanks for your interest in ps2-rust! Bug reports, fixes, new examples and
crate improvements are all welcome.

## Getting set up

Follow the build requirements in the [README](README.md): `rustup` plus a
ps2dev toolchain (Docker or WSL). Check everything works with:

    cargo xtask build examples/hello --strip
    cargo test --package xtask

## Making a change

1. Fork the repo and create a branch from `master`.
2. Make your change. Keep it focused: one topic per pull request.
3. Match the surrounding code style and run `cargo test --package xtask`.
4. Build every example your change touches with `cargo xtask build <dir> --strip`.
5. Open a pull request describing what changed and how you tested it.

`master` is protected: all changes go through pull requests and are merged
with squash or rebase (linear history).

## Testing on hardware

PCSX2 is not a perfect PS2. If your change touches timing, the GS, DMA, the
VUs or the IOP, please say in the PR whether you tested it in PCSX2, on a real
console, or both. A real-console test is the one that counts.

Two hardware quirks worth knowing:

- Short busy-wait loops can hang a real R5900 (a CPU erratum) while working
  fine in PCSX2. Keep loop bodies above 6 instructions; see `crates/ps2-gs/src/hw.rs`.
- The R5900 FPU is not IEEE 754: no NaN, infinities or denormals, and it
  rounds toward zero. Don't rely on those in `f32` code.

## New examples

New examples go in `examples/<name>/`, copied from `examples/hello`. Add the
package to `members` in the root `Cargo.toml` and a line to the examples table
in the README. Examples that read the controller should still do something
sensible with no controller plugged in.

## Reporting bugs

Open an issue with what you ran, what you expected, what happened, and where
(PCSX2 version or console model). A photo of an on-screen panic helps a lot.

## Language

Existing code comments are in Spanish. New comments can be in English or Spanish.

## Code of conduct and license

This project follows the [Code of Conduct](CODE_OF_CONDUCT.md). By
contributing, you agree that your contributions are licensed under the
[MIT License](LICENSE).
