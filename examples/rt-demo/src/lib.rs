//! Verifica el runtime: heap funcional (Vec de 1 MiB integro) y panic
//! visible en pantalla con mensaje formateado y ubicacion.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use ps2_rt::println;

const ELEMS: usize = 262_144; // 262144 * 4 bytes = 1 MiB

fn hash(i: u32) -> u32 {
    i.wrapping_mul(2_654_435_761)
}

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!();
    println!();
    println!("  ps2-rt");
    println!("  --------------");
    println!();

    let mut v: Vec<u32> = Vec::new();
    for i in 0..ELEMS as u32 {
        v.push(hash(i));
    }
    println!("  Vec de 1 MiB en {:p}, {} elementos", v.as_ptr(), v.len());

    let corruptos = (0..ELEMS as u32)
        .filter(|&i| v[i as usize] != hash(i))
        .count();
    let suma = v.iter().fold(0u32, |a, &x| a.wrapping_add(x));
    println!(
        "  verificacion: {} corruptos, suma = {:#010x}",
        corruptos, suma
    );
    assert_eq!(corruptos, 0);

    drop(v);
    println!("  drop: ok");
    println!();
    println!("  ahora, el panic handler en accion:");

    panic!("panic deliberado tras {} elementos", ELEMS);
}
