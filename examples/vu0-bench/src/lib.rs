//! Banco VU0 en modo macro. Transformar 1024 vectores por una
//! matriz 4x4: C con la FPU (ee-gcc), Rust escalar (f32 por software) y
//! Rust con `ps2-vu0`. VU0 redondea distinto que la FPU: se compara con
//! tolerancia relativa.

#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use core::hint::black_box;
use ps2_rt::{cycles, println};
use ps2_vu0::{transform, transform_scalar, Mat4, Vec4};

extern "C" {
    fn c_transform(m: *const f32, src: *const f32, dst: *mut f32, n: u32);
}

const N: usize = 1024;
const REPS: u32 = 64;

fn medir(mut f: impl FnMut()) -> u32 {
    let t0 = cycles();
    for _ in 0..REPS {
        f();
    }
    cycles().wrapping_sub(t0) / REPS
}

fn cerca(a: &[Vec4], b: &[Vec4]) -> bool {
    a.iter().zip(b).all(|(a, b)| {
        a.0.iter().zip(&b.0).all(|(&x, &y)| {
            let d = if x > y { x - y } else { y - x };
            let m = if x < 0.0 { -x } else { x };
            d <= 1e-4 * (m + 1.0)
        })
    })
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
    println!(
        "\n\n  ps2-rust: VU0 macro (7.3), matriz 4x4 x {} vectores\n",
        N
    );

    // Rotacion + escala + traslacion cualquiera, por columnas.
    let m = Mat4([
        Vec4([0.8, 0.6, 0.0, 0.0]),
        Vec4([-0.6, 0.8, 0.0, 0.0]),
        Vec4([0.0, 0.0, 2.0, 0.0]),
        Vec4([10.0, -5.0, 3.0, 1.0]),
    ]);
    let src: Vec<Vec4> = (0..N)
        .map(|i| {
            let f = i as f32;
            Vec4([f * 0.5, 100.0 - f * 0.25, f * 0.125 - 7.0, 1.0])
        })
        .collect();
    let mut d_c = vec![Vec4::default(); N];
    let mut d_s = vec![Vec4::default(); N];
    let mut d_v = vec![Vec4::default(); N];

    let c = medir(|| unsafe {
        c_transform(
            m.0.as_ptr().cast(),
            src.as_ptr().cast(),
            d_c.as_mut_ptr().cast(),
            N as u32,
        );
        black_box(&d_c);
    });
    let s = medir(|| {
        transform_scalar(&m, &src, &mut d_s);
        black_box(&d_s);
    });
    let v = medir(|| {
        transform(&m, &src, &mut d_v);
        black_box(&d_v);
    });

    let ok = cerca(&d_c, &d_s) && cerca(&d_c, &d_v);
    println!(
        "  C con FPU (ee-gcc)   {:>7} ciclos ({} por vector)",
        c,
        c / N as u32
    );
    println!(
        "  Rust f32 (a*b+c)     {:>7} ciclos ({} por vector)",
        s,
        s / N as u32
    );
    println!(
        "  Rust ps2-vu0         {:>7} ciclos ({} por vector)",
        v,
        v / N as u32
    );
    println!("  muestra [7]: C {:?}", d_c[7].0);
    println!("               VU0 {:?}", d_v[7].0);
    println!(
        "\n  RESULTADO: {}",
        if ok {
            "TODO OK (coinciden con tolerancia)"
        } else {
            "FALLA: resultados distintos"
        }
    );
    ok
}
