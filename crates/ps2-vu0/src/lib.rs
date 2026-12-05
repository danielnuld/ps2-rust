//! VU0 en modo macro (COP2) desde Rust seguro (tarea 7.3): matematica de
//! 4 floats por instruccion para camara y fisica.
//!
//! Como en `ps2-mmi`, cada kernel es un `asm!` completo: los registros VF
//! no existen para LLVM, asi que nada vive en ellos entre dos llamadas. En
//! modo macro el hardware hace interlock: no hay que contar ciclos. La
//! aritmetica es la del VU (no IEEE, redondeo hacia cero), como la del C
//! que usa VU0 en ps2sdk.

#![no_std]
#![cfg_attr(target_arch = "mips64", feature(asm_experimental_arch))]

pub mod enc;

/// 4 floats alineados a 16: la unidad de `lqc2`/`sqc2`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Vec4(pub [f32; 4]);

/// Matriz 4x4 por columnas: `m * v = c0*v.x + c1*v.y + c2*v.z + c3*v.w`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Mat4(pub [Vec4; 4]);

/// Referencia escalar de `transform` (y la que corre fuera de la EE).
pub fn transform_scalar(m: &Mat4, src: &[Vec4], dst: &mut [Vec4]) {
    for (v, d) in src.iter().zip(dst) {
        for i in 0..4 {
            d.0[i] = m.0[0].0[i] * v.0[0]
                + m.0[1].0[i] * v.0[1]
                + m.0[2].0[i] * v.0[2]
                + m.0[3].0[i] * v.0[3];
        }
    }
}

/// `dst[i] = m * src[i]` en VU0: 4 instrucciones por vector.
pub fn transform(m: &Mat4, src: &[Vec4], dst: &mut [Vec4]) {
    let n = src.len().min(dst.len());
    if n == 0 {
        return;
    }
    #[cfg(target_arch = "mips64")]
    unsafe {
        use enc::*;
        core::arch::asm!(
            ".set noreorder",
            ".word {m0}", ".word {m1}", ".word {m2}", ".word {m3}",
            "2:",
            ".word {ld}",
            ".word {ax}",
            ".word {ay}",
            ".word {az}",
            ".word {aw}",
            ".word {st}",
            "addiu $13, $13, 16",
            "addiu $24, $24, -1",
            "bne $24, $0, 2b",
            "addiu $15, $15, 16",
            ".set reorder",
            m0 = const lqc2(1, 0, 25),
            m1 = const lqc2(2, 16, 25),
            m2 = const lqc2(3, 32, 25),
            m3 = const lqc2(4, 48, 25),
            ld = const lqc2(5, 0, 13),
            ax = const vmula_bc(XYZW, 1, 5, Bc::X),
            ay = const vmadda_bc(XYZW, 2, 5, Bc::Y),
            az = const vmadda_bc(XYZW, 3, 5, Bc::Z),
            aw = const vmadd_bc(XYZW, 6, 4, 5, Bc::W),
            st = const sqc2(6, 0, 15),
            inout("$13") src.as_ptr() => _,
            inout("$15") dst.as_mut_ptr() => _,
            inout("$24") n => _,
            in("$25") m,
            options(nostack),
        );
    }
    #[cfg(not(target_arch = "mips64"))]
    transform_scalar(m, &src[..n], &mut dst[..n]);
}
