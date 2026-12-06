# ps2-rust

Rust en la PlayStation 2: programas `no_std` para la Emotion Engine (R5900)
que se enlazan con ps2sdk y corren en consola real y en PCSX2.

- `ps2-rt` — runtime: allocator, panic visible en pantalla, `println!`, `f32` por la FPU.
- `ps2sdk-sys` — bindings de ps2sdk (generados y commiteados).
- `ps2-gs` — GS en crudo: GIF packets tipados, doble buffer, texturas.
- `ps2-pad` — mando DualShock (botones y sticks).
- `ps2-fpu`, `ps2-mmi`, `ps2-vu0`, `ps2-vu1` — FPU, SIMD de 128 bits, VU0 en modo
  macro y microcódigo VU1 ensamblado en `const fn`.
- `iop/echo` — un módulo IRX del IOP (R3000A) escrito en Rust.

## Probar sin compilar

En [Releases](../../releases) están los ELF listos. Ábrelos en PCSX2 o cópialos a
un USB y lánzalos en la consola con uLaunchELF (o el lanzador que uses).

## Requisitos para compilar

- Rust vía `rustup`. El `rust-toolchain.toml` instala solo el nightly y `rust-src`.
- Un toolchain ps2dev para el enlazado, de una de estas formas:
  - **Docker** con la imagen `ps2dev/ps2dev` (se descarga sola), o
  - **WSL** con ps2dev instalado en `/usr/local/ps2dev`. Se usa automáticamente
    si existe; útil en Windows cuando el repo está en una unidad que Docker
    Desktop no monta.

  `PS2_RUNNER=docker` o `PS2_RUNNER=wsl` fuerzan uno.

## Compilar

    cargo xtask build examples/pong --strip

Compila la staticlib de Rust en el host (target `ee.json`, build-std) y enlaza
el ELF con `ee-gcc`. Salida: `target/ps2/pong.elf` y `target/ps2/pong_stripped.elf`.

## Ejemplos

| Ruta | Qué hace |
|---|---|
| `examples/pong` | Pong contra la CPU. Física en `f32` (FPU), sprites del GS. |
| `examples/snake` | Snake. Cuerpo en `VecDeque` (heap), comida aleatoria. |
| `demo/cube` | Cubo texturizado girando a 60 Hz. |
| `examples/triangle` | Triángulo gouraud movido con el stick. |
| `examples/hello` | Hola mundo en pantalla. |
| `examples/suite` | Texto + heap, triángulo, cubo y panic en un ELF (START avanza). |
| `examples/bancos` | Bancos de FPU, MMI, VU0, VU1 y eco SIF con el IOP. |

Los juegos van con cruceta o stick izquierdo; START reinicia. Sin mando
conectado juegan solos.

## Un programa propio

Copia `examples/hello` y ajusta. Cada paquete es una `staticlib` con un
`main.c` mínimo (el crt0 de ps2sdk llama a `main`, que salta a `rust_main`):

```rust
#![no_std]
use ps2_rt::println;

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!("hola desde Rust");
    loop {}
}
```

Las librerías de ps2sdk a enlazar se declaran en el `Cargo.toml`:

    [package.metadata.ps2]
    libs = ["pad", "debug"]

Añade el paquete a `members` del `Cargo.toml` raíz.

## Notas

- Floats: Rust compila hard-float con la misma ABI que `ee-gcc`, y `ps2-rt`
  redirige la aritmética `f32` a la FPU del R5900 (que no es IEEE: sin NaN,
  infinitos ni denormales). Lo verifica `cargo test --package xtask`.
- Los bindings sólo hay que regenerarlos si cambia ps2sdk: `cargo xtask bindgen`.
