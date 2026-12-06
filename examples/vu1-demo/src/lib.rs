//! Microcodigo VU1 ensamblado en tiempo de compilacion por
//! `ps2_vu1::asm` (sin dvp-as). El programa transforma N vectores por una
//! matriz 4x4 dentro del VU1; el resultado se compara con el mismo calculo
//! en VU0 (`ps2_vu0::transform`) y se mide cuanto tarda el VU1.

#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use ps2_rt::{cycles, println};
use ps2_vu0::enc::{self as m, Bc, X, XYZW};
use ps2_vu0::{transform, Mat4, Vec4};
use ps2_vu1::asm::*;

/// Memoria de datos del VU1, en qwords: matriz 0..3, contador en 4.x,
/// entrada desde 5, salida a continuacion.
const N: usize = 500;
const SRC: usize = 5;
const DST: usize = SRC + N;

const LOOP: u8 = 0;

/// vf1..vf4 = columnas; vi1 = contador, vi2 = entrada, vi3 = salida.
/// Las NOP de relleno separan cada escritura de VI de su primer uso.
const PROG: [u64; 18] = assemble(&[
    Op::I(NOP, lq(XYZW, 1, 0, 0)),
    Op::I(NOP, lq(XYZW, 2, 1, 0)),
    Op::I(NOP, lq(XYZW, 3, 2, 0)),
    Op::I(NOP, lq(XYZW, 4, 3, 0)),
    Op::I(NOP, ilw(X, 1, 4, 0)),
    Op::I(NOP, iaddiu(2, 0, SRC as u32)),
    Op::I(NOP, NOP_L),
    Op::I(NOP, iadd(3, 2, 1)),
    Op::Label(LOOP),
    Op::I(NOP, lqi(XYZW, 5, 2)),
    Op::I(upper(m::vmula_bc(XYZW, 1, 5, Bc::X)), NOP_L),
    Op::I(upper(m::vmadda_bc(XYZW, 2, 5, Bc::Y)), NOP_L),
    Op::I(upper(m::vmadda_bc(XYZW, 3, 5, Bc::Z)), NOP_L),
    Op::I(upper(m::vmadd_bc(XYZW, 6, 4, 5, Bc::W)), iaddi(1, 1, -1)),
    Op::I(NOP, sqi(XYZW, 6, 3)),
    Op::Br(NOP, Branch::Ibne, 1, 0, LOOP),
    Op::I(NOP, NOP_L), // delay slot
    Op::I(NOP_E, NOP_L),
    Op::I(NOP, NOP_L), // la instruccion tras [E] tambien corre
]);

fn words(v: &[Vec4]) -> Vec<u32> {
    v.iter().flat_map(|q| q.0.map(f32::to_bits)).collect()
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
    println!("\n\n  ps2-rust: VU1 (7.4), microcodigo ensamblado por rustc\n");
    println!(
        "  programa: {} instrucciones, palabra 0 = {:#018x}",
        PROG.len(),
        PROG[0]
    );

    let mat = Mat4([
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

    ps2_vu1::load_micro(0, &PROG);
    ps2_vu1::write_data(0, &words(&mat.0));
    ps2_vu1::write_data(4, &[N as u32, 0, 0, 0]);
    ps2_vu1::write_data(SRC, &words(&src));
    ps2_vu1::write_data(DST, &vec![0; N * 4]);

    let t0 = cycles();
    ps2_vu1::start(0);
    ps2_vu1::wait();
    let dt = cycles().wrapping_sub(t0);

    let mut raw = vec![0u32; N * 4];
    ps2_vu1::read_data(DST, &mut raw);
    let vu1: Vec<Vec4> = raw
        .chunks_exact(4)
        .map(|c| {
            Vec4([
                f32::from_bits(c[0]),
                f32::from_bits(c[1]),
                f32::from_bits(c[2]),
                f32::from_bits(c[3]),
            ])
        })
        .collect();

    let mut vu0 = vec![Vec4::default(); N];
    transform(&mat, &src, &mut vu0);

    // VU0 y VU1 son el mismo FMAC: deben coincidir bit a bit.
    let distintos = vu0.iter().zip(&vu1).filter(|(a, b)| a != b).count();
    println!(
        "  VU1: {} vectores en {} ciclos de EE ({} por vector)",
        N,
        dt,
        dt / N as u32
    );
    println!("  muestra [7]: VU0 {:?}", vu0[7].0);
    println!("               VU1 {:?}", vu1[7].0);
    println!("  distintos de VU0: {}", distintos);
    println!(
        "\n  RESULTADO: {}",
        if distintos == 0 { "TODO OK" } else { "FALLA" }
    );
    distintos == 0
}
