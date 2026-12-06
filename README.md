# ps2-rust

Rust on the PlayStation 2: `no_std` programs for the Emotion Engine (R5900)
that link against ps2sdk and run on real hardware and in PCSX2.

- `ps2-rt` — runtime: allocator, on-screen panics, `println!`, `f32` on the FPU.
- `ps2sdk-sys` — ps2sdk bindings (generated and committed).
- `ps2-gs` — raw GS access: typed GIF packets, double buffering, textures.
- `ps2-pad` — DualShock controller (buttons and sticks).
- `ps2-fpu`, `ps2-mmi`, `ps2-vu0`, `ps2-vu1` — FPU, 128-bit SIMD, VU0 macro mode
  and VU1 microcode assembled in `const fn`.
- `iop/echo` — an IOP (R3000A) IRX module written in Rust.

## Try it without building

Prebuilt ELFs are in [Releases](../../releases). Open them in PCSX2, or copy
them to a USB stick and launch them on the console with uLaunchELF (or your
launcher of choice).

## Build requirements

- Rust via `rustup`. `rust-toolchain.toml` installs the nightly and `rust-src` for you.
- A ps2dev toolchain for linking, either:
  - **Docker** with the `ps2dev/ps2dev` image (pulled automatically), or
  - **WSL** with ps2dev installed at `/usr/local/ps2dev`. Used automatically
    when present; handy on Windows when the repo lives on a drive Docker
    Desktop doesn't mount.

  `PS2_RUNNER=docker` or `PS2_RUNNER=wsl` forces one.

## Building

    cargo xtask build examples/pong --strip

Builds the Rust staticlib on the host (target `ee.json`, build-std) and links
the ELF with `ee-gcc`. Output: `target/ps2/pong.elf` and `target/ps2/pong_stripped.elf`.

## Examples

| Path | What it does |
|---|---|
| `examples/pong` | Pong against the CPU. `f32` physics (FPU), GS sprites. |
| `examples/snake` | Snake. Body in a `VecDeque` (heap), random food. |
| `demo/cube` | Textured cube spinning at 60 Hz. |
| `examples/triangle` | Gouraud triangle moved with the stick. |
| `examples/hello` | Hello world on screen. |
| `examples/suite` | Text + heap, triangle, cube and panic in one ELF (START advances). |
| `examples/bancos` | FPU, MMI, VU0, VU1 benchmarks and a SIF echo with the IOP. |

The games use the D-pad or left stick; START restarts. With no controller
plugged in, they play themselves.

## Your own program

Copy `examples/hello` and adapt it. Each package is a `staticlib` with a tiny
`main.c` (ps2sdk's crt0 calls `main`, which jumps to `rust_main`):

```rust
#![no_std]
use ps2_rt::println;

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!("hello from Rust");
    loop {}
}
```

The ps2sdk libraries to link are declared in `Cargo.toml`:

    [package.metadata.ps2]
    libs = ["pad", "debug"]

Then add the package to `members` in the root `Cargo.toml`.

## Notes

- Floats: Rust is compiled hard-float with the same ABI as `ee-gcc`, and
  `ps2-rt` routes `f32` arithmetic to the R5900 FPU (which isn't IEEE: no NaN,
  infinities or denormals). Checked by `cargo test --package xtask`.
- Code comments are in Spanish.
- Bindings only need regenerating if ps2sdk changes: `cargo xtask bindgen`.
- Projects that link their own ELF with `ee-gcc` should run
  `cargo xtask fixup <elf>` on it afterwards: it rewrites the unordered FPU
  compares the R5900 lacks and fails if other unsupported COP1 instructions remain.

## License

[MIT](LICENSE)
