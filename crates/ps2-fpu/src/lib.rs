//! Aritmetica f32 en la FPU del R5900 (COP1), por `asm!`.
//!
//! LLVM 23 compila la EE en hard-float con la ABI de ee-gcc (f32 en $f12..,
//! f64 en GPR), pero manda add/sub/mul/div/sqrt a rutinas de software
//! (`__mulsf3`...) porque esta FPU no es IEEE 754: no tiene NaN, infinitos ni
//! denormales, y satura en +-MAX. Comparaciones, conversiones y negacion si
//! salen nativas. Para los bucles calientes, estas funciones emiten la
//! instruccion de la FPU directamente — con la semantica del hardware (la
//! misma que obtiene el C de ps2sdk compilado con ee-gcc).

#![no_std]
#![feature(asm_experimental_arch)]

use core::arch::asm;

macro_rules! op2 {
    ($(#[$m:meta])* $name:ident, $ins:literal) => {
        $(#[$m])*
        #[inline(always)]
        pub fn $name(a: f32, b: f32) -> f32 {
            let r: f32;
            // Seguro: una instruccion de COP1 sobre registros, sin memoria.
            unsafe {
                asm!(concat!($ins, " {0}, {1}, {2}"), out(freg) r, in(freg) a, in(freg) b,
                     options(pure, nomem, nostack));
            }
            r
        }
    };
}

op2!(
    /// `add.s`
    add,
    "add.s"
);
op2!(
    /// `sub.s`
    sub,
    "sub.s"
);
op2!(
    /// `mul.s`
    mul,
    "mul.s"
);
op2!(
    /// `div.s` (sin excepcion por cero: el R5900 satura)
    div,
    "div.s"
);

/// `sqrt.s`. En el R5900 el operando va en el campo `ft` (bits 20..16), no
/// en `fs` como en MIPS IV; el ensamblador de LLVM lo codifica en `fs` y la
/// consola lee otro registro. Se emite a mano, igual que ee-gcc:
/// `0x460C0004` = sqrt.s $f0, $f12.
#[inline(always)]
pub fn sqrt(a: f32) -> f32 {
    let r: f32;
    unsafe { asm!(".word 0x460C0004", out("$f0") r, in("$f12") a, options(pure, nomem, nostack)) };
    r
}
