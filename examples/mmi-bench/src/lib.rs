//! Banco MMI. Media con redondeo de dos bloques de 16x16 (la
//! compensacion de movimiento bidireccional de MPEG): C escalar (ee-gcc),
//! Rust escalar, y Rust con `ps2-mmi`. Verifica que los tres coinciden.

#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use core::hint::black_box;
use ps2_mmi::{avg_round, avg_round_scalar, Q};
use ps2_rt::{cycles, println};

extern "C" {
    fn c_avg_round(d: *mut u8, a: *const u8, b: *const u8, n: u32);
}

const BLOQUE: usize = 16; // 16 filas de 16 bytes
const REPS: u32 = 4096;

fn datos(semilla: u32) -> Vec<Q> {
    let mut x = semilla;
    (0..BLOQUE)
        .map(|_| {
            Q(core::array::from_fn(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (x >> 16) as u8
            }))
        })
        .collect()
}

/// Ciclos por bloque de 16x16.
fn medir(mut f: impl FnMut()) -> u32 {
    let t0 = cycles();
    for _ in 0..REPS {
        f();
    }
    cycles().wrapping_sub(t0) / REPS
}

#[cfg(feature = "main")]
#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    run();
    #[allow(clippy::empty_loop)]
    loop {}
}

/// Corre la prueba, la imprime y devuelve si paso.
pub fn run() -> bool {
    println!("\n\n  ps2-rust: MMI (7.2), media con redondeo 16x16\n");

    let (a, b) = (datos(1), datos(2));
    let mut d_c = vec![Q::default(); BLOQUE];
    let mut d_s = vec![Q::default(); BLOQUE];
    let mut d_m = vec![Q::default(); BLOQUE];

    let c = medir(|| unsafe {
        c_avg_round(
            d_c.as_mut_ptr().cast(),
            a.as_ptr().cast(),
            b.as_ptr().cast(),
            (BLOQUE * 16) as u32,
        );
        black_box(&d_c);
    });
    let s = medir(|| {
        avg_round_scalar(&mut d_s, &a, &b);
        black_box(&d_s);
    });
    let m = medir(|| {
        avg_round(&mut d_m, &a, &b);
        black_box(&d_m);
    });

    let ok = d_c == d_s && d_s == d_m;
    println!("  C escalar (ee-gcc)   {:>5} ciclos/bloque", c);
    println!("  Rust escalar         {:>5} ciclos/bloque", s);
    println!("  Rust ps2-mmi         {:>5} ciclos/bloque", m);
    println!(
        "\n  RESULTADO: {}",
        if ok {
            "TODO OK (los tres coinciden)"
        } else {
            "FALLA: resultados distintos"
        }
    );
    ok
}
