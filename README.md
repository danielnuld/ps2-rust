# ps2-rust

Rust sobre la Emotion Engine de la PlayStation 2, construido demo-driven: un
cubo texturizado a 60 Hz dibujado por GIF packets tipados, y los crates de
infraestructura (`ps2-rt`, `ps2sdk-sys`, `ps2-gs`) que el demo exige.

## Uso

    cargo xtask build examples/hello --strip

Compila la staticlib en el host (nightly + build-std, target `ee.json`) y
enlaza el ELF con `ee-gcc` dentro del contenedor `ps2dev/ps2dev`. Salida en
`target/ps2/hello.elf` (y `hello_stripped.elf`). Requisitos: Rust (el
`rust-toolchain.toml` trae nightly solo) y Docker corriendo.

En Windows enlaza con el ps2dev de WSL (`/usr/local/ps2dev`) si existe, porque
Docker Desktop no monta `D:`; `PS2_RUNNER=docker` (o `wsl`) fuerza uno.

Para probar todo en consola de una vez: `cargo xtask build examples/suite --strip`
→ `target/ps2/suite_stripped.elf` (texto + heap, triángulo con pad, cubo, panic;
START avanza, o 20 s por etapa sin mando).

Más allá del demo (tareas 6.3 y 7.x): `ps2-fpu` (FPU en línea; además `ps2-rt` manda
todo el `f32` de Rust a la FPU), `ps2-mmi` (SIMD de 128 bits), `ps2-vu0` (VU0 en modo
macro), `ps2-vu1` (ensamblador de microcódigo en `const fn`) y módulos IRX del IOP en
Rust (`iop/echo`, target `iop.json`). Sus pruebas, en un ELF: `cargo xtask build
examples/bancos --strip`.

Cada paquete de PS2 declara sus librerías de ps2sdk en su `Cargo.toml`:

    [package.metadata.ps2]
    libs = ["debug"]

Los bindings de ps2sdk (`crates/ps2sdk-sys`) están generados y commiteados;
sólo hace falta regenerarlos si cambia la imagen ps2dev:

    cargo xtask bindgen

La política de floats (Rust en hard-float con la ABI de ee-gcc; `ps2-fpu` para
aritmética nativa de la FPU)
se verifica con `cargo test --package xtask`.

El plan completo vive en OpenSpec:

    openspec show rust-ee-demo-foundation

- `openspec/changes/rust-ee-demo-foundation/proposal.md` — qué y por qué
- `.../design.md` — las siete decisiones técnicas (N32, floats, errata, GS en crudo)
- `.../tasks.md` — las fases 0–6, cada una con su criterio verificable

Prototipo previo que valida el toolchain: `ps2-rust-hello` (hello world
enlazado, +208 bytes de `.text` respecto al C equivalente).
