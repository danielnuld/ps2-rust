//! Primer modulo IOP en Rust: el "eco SIF". El shim C
//! (`main.c`) registra un servidor RPC de SIF; cada llamada de la EE llega
//! aqui con el buffer: se invierte en el sitio y se devuelve su suma de
//! comprobacion (FNV-1a de los bytes recibidos).
//!
//! Sin allocator ni formateo: el IOP tiene 2 MiB y el modulo debe ser
//! pequeno. Un panic se queda en bucle (el shim ya imprimio que arranco).

#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn fnv1a(data: &[u8]) -> u32 {
    data.iter().fold(0x811C_9DC5u32, |h, &b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    })
}

/// Llamado desde el handler RPC del shim con el cuerpo del mensaje.
///
/// # Safety
/// `buf` apunta a `len` bytes validos y exclusivos durante la llamada.
#[no_mangle]
pub unsafe extern "C" fn rust_echo(buf: *mut u8, len: i32) -> u32 {
    let data = core::slice::from_raw_parts_mut(buf, len.max(0) as usize);
    let h = fnv1a(data);
    data.reverse();
    h
}
