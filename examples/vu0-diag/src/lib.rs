//! Diagnostico de la 7.3 en consola real: el banco VU0 se quedaba en el
//! titulo. Cada paso se imprime ANTES de ejecutarse, asi que la ultima linea
//! en pantalla dice donde se trabo. Lee VPU-STAT y, si el VU0 esta ocupado
//! (modo micro de algo anterior: en modo macro la EE esperaria para siempre),
//! lo reinicia por FBRST y sigue.

#![no_std]
#![feature(asm_experimental_arch)]

extern crate alloc;

use alloc::{vec, vec::Vec};
use core::arch::asm;
use core::hint::black_box;
use ps2_rt::{cycles, println};
use ps2_vu0::enc::*;
use ps2_vu0::{transform, transform_scalar, Mat4, Vec4};

extern "C" {
    fn c_transform(m: *const f32, src: *const f32, dst: *mut f32, n: u32);
}

/// cfc2 sin interlock: no espera al VU0 aunque este ocupado.
fn vpu_stat() -> u32 {
    let s: u32;
    unsafe { asm!(".word 0x4848E800", out("$8") s, options(nomem, nostack)) }; // cfc2 $8, $vi29
    s
}

/// FBRST (vi28): bit 1 = reset del VU0 (y bit 0 = force break).
fn vu0_reset() {
    unsafe { asm!(".word 0x48C8E000", in("$8") 0x3u32, options(nomem, nostack)) };
    // ctc2 $8, $vi28
}

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!("\n\n  ps2-rust: diagnostico VU0 (7.3)\n");

    println!("  [1] VPU-STAT...");
    let st = vpu_stat();
    println!("      = {:#06x} (bit0 VBS0 ocupado: {})", st, st & 1);
    if st & 1 != 0 {
        println!("  [1b] VU0 ocupado: reset por FBRST...");
        vu0_reset();
        println!("      VPU-STAT ahora = {:#06x}", vpu_stat());
    }

    println!("  [2] lqc2/vadd/sqc2 de un vector...");
    let a = Vec4([1.0, 2.0, 3.0, 4.0]);
    let b = Vec4([10.0, 20.0, 30.0, 40.0]);
    let mut r = Vec4::default();
    unsafe {
        asm!(
            ".word {l1}", ".word {l2}", ".word {add}", ".word {st}",
            l1 = const lqc2(1, 0, 13),
            l2 = const lqc2(2, 0, 14),
            add = const vadd(XYZW, 3, 1, 2),
            st = const sqc2(3, 0, 15),
            in("$13") &a, in("$14") &b, in("$15") &mut r,
            options(nostack),
        )
    };
    println!("      = {:?}", r.0);

    let m = Mat4([
        Vec4([0.8, 0.6, 0.0, 0.0]),
        Vec4([-0.6, 0.8, 0.0, 0.0]),
        Vec4([0.0, 0.0, 2.0, 0.0]),
        Vec4([10.0, -5.0, 3.0, 1.0]),
    ]);

    println!("  [3] transform de 4 vectores en VU0...");
    let src4 = [Vec4([1.0, 0.0, 0.0, 1.0]); 4];
    let mut dst4 = [Vec4::default(); 4];
    transform(&m, &src4, &mut dst4);
    println!("      [0] = {:?}", dst4[0].0);

    const N: usize = 1024;
    let src: Vec<Vec4> = (0..N)
        .map(|i| {
            let f = i as f32;
            Vec4([f * 0.5, 100.0 - f * 0.25, f * 0.125 - 7.0, 1.0])
        })
        .collect();
    let mut d = vec![Vec4::default(); N];

    println!("  [4] C con FPU, {} vectores...", N);
    let t = cycles();
    unsafe {
        c_transform(
            m.0.as_ptr().cast(),
            src.as_ptr().cast(),
            d.as_mut_ptr().cast(),
            N as u32,
        )
    };
    println!("      {} ciclos", cycles().wrapping_sub(t));

    println!("  [5] Rust f32, {} vectores...", N);
    let t = cycles();
    transform_scalar(&m, &src, &mut d);
    black_box(&d);
    println!("      {} ciclos", cycles().wrapping_sub(t));

    println!("  [6] VU0, {} vectores...", N);
    let t = cycles();
    transform(&m, &src, &mut d);
    black_box(&d);
    println!("      {} ciclos", cycles().wrapping_sub(t));

    println!("\n  FIN: no se trabo.");
    #[allow(clippy::empty_loop)]
    loop {}
}
