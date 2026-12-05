//! Codificador de instrucciones MMI y `lq`/`sq` del R5900, en `const fn`.
//! El ensamblador de LLVM no las conoce: los kernels las emiten como
//! `.word {}` con un operando `const`. Los registros son numeros GPR (0..31).
//! Las palabras se verifican contra el `as` de ps2dev en los tests.

const fn mmi(rs: u32, rt: u32, rd: u32, sa: u32, funct: u32) -> u32 {
    0x7000_0000 | rs << 21 | rt << 16 | rd << 11 | sa << 6 | funct
}

const MMI0: u32 = 0x08;
const MMI1: u32 = 0x28;
const MMI2: u32 = 0x09;
const MMI3: u32 = 0x29;

/// `lq rt, off(base)`: carga 128 bits (direccion alineada a 16).
pub const fn lq(rt: u32, off: i16, base: u32) -> u32 {
    0x7800_0000 | base << 21 | rt << 16 | (off as u16) as u32
}
/// `sq rt, off(base)`: guarda 128 bits.
pub const fn sq(rt: u32, off: i16, base: u32) -> u32 {
    0x7C00_0000 | base << 21 | rt << 16 | (off as u16) as u32
}

macro_rules! r3 {
    ($($(#[$m:meta])* $name:ident = $class:ident, $sub:literal;)*) => {$(
        $(#[$m])*
        pub const fn $name(rd: u32, rs: u32, rt: u32) -> u32 {
            mmi(rs, rt, rd, $sub, $class)
        }
    )*};
}

r3! {
    /// Suma por byte (modular).
    paddb = MMI0, 0x08;
    /// Resta por byte (modular).
    psubb = MMI0, 0x09;
    /// Suma por halfword (modular).
    paddh = MMI0, 0x04;
    /// Resta por halfword (modular).
    psubh = MMI0, 0x05;
    /// Maximo por halfword con signo.
    pmaxh = MMI0, 0x07;
    /// Intercala los 8 bytes bajos: rs como byte alto, rt como bajo.
    pextlb = MMI0, 0x1A;
    /// Empaqueta los bytes bajos de cada halfword: rs arriba, rt abajo.
    ppacb = MMI0, 0x1B;
    /// Suma por byte sin signo con saturacion.
    paddub = MMI1, 0x18;
    /// Intercala los 8 bytes altos.
    pextub = MMI1, 0x1A;
    /// Minimo por halfword con signo.
    pminh = MMI1, 0x07;
    /// AND de 128 bits.
    pand = MMI2, 0x12;
    /// XOR de 128 bits.
    pxor = MMI2, 0x13;
    /// rd = (rs.lo64 << 64) | rt.lo64.
    pcpyld = MMI2, 0x0E;
    /// OR de 128 bits.
    por = MMI3, 0x12;
    /// rd = (rs.hi64 << 64) | rt.hi64.
    pcpyud = MMI3, 0x0E;
}

macro_rules! sh {
    ($($(#[$m:meta])* $name:ident = $funct:literal;)*) => {$(
        $(#[$m])*
        pub const fn $name(rd: u32, rt: u32, sa: u32) -> u32 {
            mmi(0, rt, rd, sa & 0x1F, $funct)
        }
    )*};
}

sh! {
    /// Desplazamiento logico a la izquierda por halfword.
    psllh = 0x34;
    /// Desplazamiento logico a la derecha por halfword.
    psrlh = 0x36;
    /// Desplazamiento aritmetico a la derecha por halfword.
    psrah = 0x37;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Palabras de `mips64r5900el-ps2-elf-as -march=r5900` (ps2dev, binutils
    /// de gcc 15.2) para el mismo listado. $8..$15 = a4..t3 en N32.
    #[test]
    fn coincide_con_gnu_as() {
        let casos = [
            (lq(8, 0, 13), 0x79a80000),
            (lq(9, 16, 14), 0x79c90010),
            (sq(10, -16, 15), 0x7deafff0),
            (por(10, 8, 9), 0x710954a9),
            (pxor(11, 8, 9), 0x71095cc9),
            (pand(11, 11, 12), 0x716c5c89),
            (psubb(10, 10, 11), 0x714b5248),
            (psrlh(11, 11, 1), 0x700b5876),
            (paddb(10, 8, 9), 0x71095208),
            (paddh(10, 8, 9), 0x71095108),
            (paddub(10, 8, 9), 0x71095628),
            (pextlb(10, 8, 9), 0x71095688),
            (pextub(10, 8, 9), 0x710956a8),
            (ppacb(10, 8, 9), 0x710956c8),
            (pcpyld(10, 8, 9), 0x71095389),
            (pcpyud(10, 8, 9), 0x710953a9),
            (pmaxh(10, 8, 9), 0x710951c8),
            (pminh(10, 8, 9), 0x710951e8),
            (psllh(10, 9, 3), 0x700950f4),
            (psrah(10, 9, 2), 0x700950b7),
        ];
        for (i, (got, want)) in casos.iter().enumerate() {
            assert_eq!(got, want, "caso {i}: {got:#010x} != {want:#010x}");
        }
    }
}
