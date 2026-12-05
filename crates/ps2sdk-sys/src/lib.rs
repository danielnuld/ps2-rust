//! Bindings crudos de ps2sdk, generados con `cargo xtask bindgen` dentro del
//! contenedor ps2dev y commiteados (no editar a mano; ver bindings/VERSION).
//!
//! Cada modulo es una feature: los crates declaran que superficie del SDK
//! tocan. Floats: Rust compila hard-float con la ABI de ee-gcc (tarea 6.3),
//! asi que `f32`/`f64` pueden cruzar el FFI; `xtask/tests/float_policy.rs`
//! impide volver a soft-float.
//!
//! Los modulos son autocontenidos: un mismo typedef de ps2sdk aparece en
//! varios modulos como tipos Rust *distintos*. Si algun dia una firma cruza
//! tipos entre modulos, tocara unificar; hoy no ocurre.

#![no_std]

#[cfg(feature = "kernel")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod kernel {
    include!("bindings/kernel.rs");
}

#[cfg(feature = "debug")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod debug {
    include!("bindings/debug.rs");
}

#[cfg(feature = "dma")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod dma {
    include!("bindings/dma.rs");
}

#[cfg(feature = "pad")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod pad {
    include!("bindings/pad.rs");
}

#[cfg(feature = "sif")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod sif {
    include!("bindings/sif.rs");
}

#[cfg(feature = "libc")]
#[allow(nonstandard_style, improper_ctypes, unused, clippy::all)]
pub mod libc {
    include!("bindings/libc.rs");
}
