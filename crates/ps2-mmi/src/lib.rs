//! SIMD MMI del R5900 (128 bits enteros) desde Rust seguro (tarea 7.2).
//!
//! Los registros de proposito general de la EE miden 128 bits; LLVM solo ve
//! los 64 bajos, asi que un valor de 128 bits no puede vivir en una variable
//! de Rust entre dos `asm!`. Cada kernel es un bloque `asm!` completo que
//! carga (`lq`), opera y guarda (`sq`) sobre memoria alineada a 16 (`Q`), con
//! registros fijos ($8..$12 datos, $13..$15 punteros, $24 contador). Las
//! instrucciones salen de `enc` como `.word`.

#![no_std]
#![cfg_attr(target_arch = "mips64", feature(asm_experimental_arch))]

pub mod enc;

/// 16 bytes alineados a 16: la unidad de `lq`/`sq`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Q(pub [u8; 16]);

/// Mascara 0x7F por byte para `avg_round`.
static MASK_7F: Q = Q([0x7F; 16]);

/// `dst[i] = (a[i] + b[i] + 1) >> 1` por byte: la media con redondeo de la
/// compensacion de movimiento bidireccional de MPEG.
/// Identidad sin ensanchar: `(a | b) - (((a ^ b) >> 1) & 0x7F)`.
/// Version de referencia (y la que corre fuera de la EE).
pub fn avg_round_scalar(dst: &mut [Q], a: &[Q], b: &[Q]) {
    for ((d, a), b) in dst.iter_mut().zip(a).zip(b) {
        for i in 0..16 {
            d.0[i] = ((a.0[i] as u16 + b.0[i] as u16 + 1) >> 1) as u8;
        }
    }
}

/// Como `avg_round_scalar`, con MMI: 16 bytes por iteracion.
pub fn avg_round(dst: &mut [Q], a: &[Q], b: &[Q]) {
    let n = dst.len().min(a.len()).min(b.len());
    if n == 0 {
        return;
    }
    #[cfg(target_arch = "mips64")]
    unsafe {
        use enc::*;
        core::arch::asm!(
            ".set noreorder",
            ".word {mask}",
            "2:",
            ".word {la}",
            ".word {lb}",
            ".word {or}",
            ".word {xor}",
            ".word {shr}",
            ".word {and}",
            ".word {sub}",
            ".word {st}",
            "addiu $13, $13, 16",
            "addiu $14, $14, 16",
            "addiu $24, $24, -1",
            "bne $24, $0, 2b",
            "addiu $15, $15, 16",
            ".set reorder",
            mask = const lq(12, 0, 25),
            la = const lq(8, 0, 13),
            lb = const lq(9, 0, 14),
            or = const por(10, 8, 9),
            xor = const pxor(11, 8, 9),
            shr = const psrlh(11, 11, 1),
            and = const pand(11, 11, 12),
            sub = const psubb(10, 10, 11),
            st = const sq(10, 0, 15),
            inout("$13") a.as_ptr() => _,
            inout("$14") b.as_ptr() => _,
            inout("$15") dst.as_mut_ptr() => _,
            inout("$24") n => _,
            in("$25") &MASK_7F,
            out("$8") _, out("$9") _, out("$10") _, out("$11") _, out("$12") _,
            options(nostack),
        );
    }
    #[cfg(not(target_arch = "mips64"))]
    avg_round_scalar(&mut dst[..n], &a[..n], &b[..n]);
}
