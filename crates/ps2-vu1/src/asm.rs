//! Ensamblador de microcodigo VU en Rust, evaluado en tiempo de compilacion
//! que sustituye a `dvp-as`.
//!
//! Un programa es una lista de `Op`: pares (upper, lower), etiquetas y saltos
//! a etiqueta. `assemble` resuelve las etiquetas en dos pasadas dentro de una
//! `const fn`, asi que un salto a una etiqueta inexistente o un tamano mal
//! declarado es un error de compilacion:
//!
//! ```ignore
//! const PROG: [u64; 3] = assemble(&[
//!     Op::Label(0),
//!     Op::I(NOP, iaddi(1, 1, -1)),
//!     Op::Br(NOP, Branch::Ibne, 1, 0, 0),
//!     Op::I(NOP_E, NOP_L),
//! ]);
//! ```
//!
//! Las instrucciones upper son las mismas operaciones que el VU0 en modo
//! macro: `upper(ps2_vu0::enc::vadd(..))` quita el prefijo de COP2.
//! El VU no reordena ni rellena delay slots: lo que se escribe es lo que
//! corre (como con `dvp-as`).

/// Una instruccion VU de 64 bits: upper en los 32 altos, lower en los bajos
/// (en memoria va primero el lower).
pub const fn pair(upper: u32, lower: u32) -> u64 {
    (upper as u64) << 32 | lower as u64
}

/// Instruccion upper a partir de su forma macro de COP2 (`ps2_vu0::enc`).
pub const fn upper(cop2: u32) -> u32 {
    cop2 & 0x01FF_FFFF
}
/// Bit E (fin del microprograma, tras la instruccion siguiente).
pub const fn e(upper: u32) -> u32 {
    upper | 1 << 30
}

/// Upper NOP / NOP[E]; lower NOP.
pub const NOP: u32 = 0x0000_02FF;
pub const NOP_E: u32 = NOP | 1 << 30;
pub const NOP_L: u32 = 0x8000_033C;

const fn special2(dest: u32, ft: u32, fs: u32, funct: u32) -> u32 {
    0x8000_0000 | dest << 21 | ft << 16 | fs << 11 | funct
}
const fn special1(it: u32, is: u32, id: u32, funct: u32) -> u32 {
    0x8000_0000 | it << 16 | is << 11 | id << 6 | funct
}
const fn imm11(op: u32, dest: u32, t: u32, s: u32, imm: i32) -> u32 {
    op << 25 | dest << 21 | t << 16 | s << 11 | (imm as u32 & 0x7FF)
}

/// `LQ.dest ft, imm(is)` (direccion en qwords).
pub const fn lq(dest: u32, ft: u32, imm: i32, is: u32) -> u32 {
    imm11(0x00, dest, ft, is, imm)
}
/// `SQ.dest fs, imm(it)`.
pub const fn sq(dest: u32, fs: u32, imm: i32, it: u32) -> u32 {
    imm11(0x01, dest, it, fs, imm)
}
/// `ILW.dest it, imm(is)` (dest: una sola componente).
pub const fn ilw(dest: u32, it: u32, imm: i32, is: u32) -> u32 {
    imm11(0x04, dest, it, is, imm)
}
/// `ISW.dest it, imm(is)`.
pub const fn isw(dest: u32, it: u32, imm: i32, is: u32) -> u32 {
    imm11(0x05, dest, it, is, imm)
}
/// `IADDIU it, is, imm15`.
pub const fn iaddiu(it: u32, is: u32, imm: u32) -> u32 {
    0x08 << 25 | (imm >> 11 & 0xF) << 21 | it << 16 | is << 11 | (imm & 0x7FF)
}
/// `IADD id, is, it`.
pub const fn iadd(id: u32, is: u32, it: u32) -> u32 {
    special1(it, is, id, 0x30)
}
/// `ISUB id, is, it`.
pub const fn isub(id: u32, is: u32, it: u32) -> u32 {
    special1(it, is, id, 0x31)
}
/// `IAND id, is, it`.
pub const fn iand(id: u32, is: u32, it: u32) -> u32 {
    special1(it, is, id, 0x34)
}
/// `IADDI it, is, imm5` (-16..15).
pub const fn iaddi(it: u32, is: u32, imm: i32) -> u32 {
    special1(it, is, imm as u32 & 0x1F, 0x32)
}
/// `LQI.dest ft, (is++)`.
pub const fn lqi(dest: u32, ft: u32, is: u32) -> u32 {
    special2(dest, ft, is, 0x37C)
}
/// `SQI.dest fs, (it++)`.
pub const fn sqi(dest: u32, fs: u32, it: u32) -> u32 {
    special2(dest, it, fs, 0x37D)
}
/// `MOVE.dest ft, fs`.
pub const fn mov(dest: u32, ft: u32, fs: u32) -> u32 {
    special2(dest, ft, fs, 0x33C)
}
/// `MFIR.dest ft, is`.
pub const fn mfir(dest: u32, ft: u32, is: u32) -> u32 {
    special2(dest, ft, is, 0x3FD)
}
/// `DIV Q, fs.fsf, ft.ftf` (fsf/ftf: 0=x..3=w).
pub const fn div(fs: u32, fsf: u32, ft: u32, ftf: u32) -> u32 {
    special2(ftf << 2 | fsf, ft, fs, 0x3BC)
}
/// `WAITQ`.
pub const WAITQ: u32 = 0x8000_03BF;
/// `XGKICK is`: manda al GIF (PATH1) el packet en is.
pub const fn xgkick(is: u32) -> u32 {
    special2(0, 0, is, 0x6FC)
}

/// Saltos del lower, con destino por etiqueta.
#[derive(Clone, Copy)]
pub enum Branch {
    B = 0x20,
    Ibeq = 0x28,
    Ibne = 0x29,
}

/// Elemento de un programa.
#[derive(Clone, Copy)]
pub enum Op {
    /// Par (upper, lower).
    I(u32, u32),
    /// Marca la posicion de la etiqueta n (0..63).
    Label(u8),
    /// upper + salto `op it, is, etiqueta` (B ignora it/is).
    Br(u32, Branch, u32, u32, u8),
}

const MAX_LABELS: usize = 64;

/// Ensambla en tiempo de compilacion. `N` debe ser el numero de
/// instrucciones (todo salvo etiquetas); si no, no compila.
pub const fn assemble<const N: usize>(src: &[Op]) -> [u64; N] {
    // Pasada 1: posiciones de las etiquetas.
    let mut labels = [usize::MAX; MAX_LABELS];
    let mut pos = 0;
    let mut i = 0;
    while i < src.len() {
        match src[i] {
            Op::Label(l) => {
                assert!((l as usize) < MAX_LABELS, "etiqueta fuera de rango");
                assert!(labels[l as usize] == usize::MAX, "etiqueta repetida");
                labels[l as usize] = pos;
            }
            _ => pos += 1,
        }
        i += 1;
    }
    assert!(pos == N, "N no coincide con el numero de instrucciones");

    // Pasada 2: emitir, con los saltos relativos a la instruccion siguiente.
    let mut out = [0u64; N];
    let mut pos = 0;
    let mut i = 0;
    while i < src.len() {
        match src[i] {
            Op::Label(_) => {}
            Op::I(u, l) => {
                out[pos] = pair(u, l);
                pos += 1;
            }
            Op::Br(u, op, it, is, l) => {
                let target = labels[l as usize];
                assert!(target != usize::MAX, "salto a etiqueta no definida");
                let rel = target as i32 - (pos as i32 + 1);
                assert!(rel >= -1024 && rel < 1024, "salto fuera de rango");
                let (it, is) = match op {
                    Branch::B => (0, 0),
                    _ => (it, is),
                };
                out[pos] = pair(u, imm11(op as u32, 0, it, is, rel));
                pos += 1;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps2_vu0::enc::{self as m, Bc, X, XYZ, XYZW};

    /// Programa de prueba ensamblado con `dvp-as` (ps2dev); las palabras de
    /// referencia son pares (lower, upper) tal como salen del .vutext.
    #[test]
    fn coincide_con_dvp_as() {
        let prog: [u64; 28] = assemble(&[
            Op::I(NOP, lq(XYZW, 1, 0, 0)),
            Op::I(NOP, lq(XYZW, 2, 1, 0)),
            Op::I(NOP, ilw(X, 1, 4, 0)),
            Op::I(NOP, iaddiu(2, 0, 5)),
            Op::I(NOP, iadd(3, 2, 1)),
            Op::Label(0),
            Op::I(NOP, lqi(XYZW, 5, 2)),
            Op::I(upper(m::vmula_bc(XYZW, 1, 5, Bc::X)), NOP_L),
            Op::I(upper(m::vmadda_bc(XYZW, 2, 5, Bc::Y)), NOP_L),
            Op::I(upper(m::vmadda_bc(XYZW, 3, 5, Bc::Z)), NOP_L),
            Op::I(upper(m::vmadd_bc(XYZW, 6, 4, 5, Bc::W)), iaddi(1, 1, -1)),
            Op::I(NOP, sqi(XYZW, 6, 3)),
            Op::Br(NOP, Branch::Ibne, 1, 0, 0),
            Op::I(NOP, NOP_L),
            Op::I(NOP_E, NOP_L),
            Op::I(NOP, NOP_L),
            Op::I(upper(m::vadd(XYZ, 6, 1, 2)), isw(X, 1, 4, 0)),
            Op::I(upper(m::vmul(XYZW, 6, 1, 2)), iaddiu(2, 0, 1000)),
            Op::Br(0x01e20980, Branch::B, 0, 0, 0), // ADDx.xyzw VF06, VF01, VF02x
            Op::I(upper(m::vmul_bc(XYZW, 6, 1, 2, Bc::X)), xgkick(3)),
            Op::I(upper(m::vsub(XYZW, 6, 1, 2)), sq(XYZW, 6, 3, 2)),
            Op::I(upper(m::vopmula(1, 2)), iaddi(1, 1, 7)),
            Op::I(upper(m::vopmsub(XYZ, 6, 2, 1)), isub(1, 2, 3)),
            Op::I(NOP, div(1, 0, 2, 1)),
            Op::I(0x01e0099c, WAITQ), // MULq.xyzw VF06, VF01, Q
            Op::I(NOP, mov(XYZW, 7, 6)),
            Op::Br(NOP, Branch::Ibeq, 1, 0, 0),
            Op::I(0x01e6317d, NOP_L), // FTOI4.xyzw VF06, VF06
            Op::I(0x01e6313c, NOP_L), // ITOF0.xyzw VF06, VF06
        ]);
        let dvp: [(u32, u32); 28] = [
            (0x01e10000, 0x000002ff),
            (0x01e20001, 0x000002ff),
            (0x09010004, 0x000002ff),
            (0x10020005, 0x000002ff),
            (0x800110f0, 0x000002ff),
            (0x81e5137c, 0x000002ff),
            (0x8000033c, 0x01e509bc),
            (0x8000033c, 0x01e510bd),
            (0x8000033c, 0x01e518be),
            (0x80010ff2, 0x01e5218b),
            (0x81e3337d, 0x000002ff),
            (0x520107f9, 0x000002ff),
            (0x8000033c, 0x000002ff),
            (0x8000033c, 0x400002ff),
            (0x8000033c, 0x000002ff),
            (0x0b010004, 0x01c209a8),
            (0x100203e8, 0x01e209aa),
            (0x400007f3, 0x01e20980),
            (0x80001efc, 0x01e20998),
            (0x03e23003, 0x01e209ac),
            (0x800109f2, 0x01c20afe),
            (0x80031071, 0x01c111ae),
            (0x80820bbc, 0x000002ff),
            (0x800003bf, 0x01e0099c),
            (0x81e7333c, 0x000002ff),
            (0x500107eb, 0x000002ff),
            (0x8000033c, 0x01e6317d),
            (0x8000033c, 0x01e6313c),
        ];
        // IAND y MFIR del listado de dvp-as, sueltas.
        for i in 0..28 {
            let (l, u) = dvp[i];
            assert_eq!(
                prog[i],
                pair(u, l),
                "instruccion {i}: {:#018x} != {:#018x}",
                prog[i],
                pair(u, l)
            );
        }
        assert_eq!(iand(1, 2, 3), 0x80031074);
        assert_eq!(mfir(X, 7, 1), 0x81070bfd);
        assert_eq!(e(NOP), NOP_E);
    }
}
