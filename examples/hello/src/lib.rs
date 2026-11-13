//! El programa mas pequeno posible: texto en pantalla via ps2-rt.
//! (El acceso FFI crudo que vivia aqui es hoy `ps2sdk-sys`; los ejemplos
//! no contienen `unsafe` — spec gs-rendering.)

#![no_std]

use ps2_rt::println;

/// Suma en Rust idiomatico, para que el binario contenga algo mas que una
/// llamada a print: iteradores monomorfizados a codigo MIPS.
fn suma_cuadrados(n: u32) -> u32 {
    (1..=n).map(|x| x * x).sum()
}

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!();
    println!();
    println!("  Hola PS2, desde Rust (ps2-rust)");
    println!("  -------------------------------");
    println!();
    println!("  sum(x*x for x in 1..=10) = {}", suma_cuadrados(10));
    println!("  size_of::<usize>() = {} bytes", size_of::<usize>());

    #[allow(clippy::empty_loop)]
    loop {}
}
