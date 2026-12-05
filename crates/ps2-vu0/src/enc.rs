//! Codificador de VU0 en modo macro (COP2) y `lqc2`/`sqc2`, en `const fn`.
//! Como en `ps2-mmi`: LLVM no conoce COP2, los kernels emiten `.word`.
//! `vf` = registro VF (0..31; vf0 = (0,0,0,1) fijo), `gpr` = GPR (0..31).

/// Mascara de componentes destino.
pub const X: u32 = 8;
pub const Y: u32 = 4;
pub const Z: u32 = 2;
pub const W: u32 = 1;
pub const XYZ: u32 = X | Y | Z;
pub const XYZW: u32 = XYZ | W;

/// Componente de broadcast (campo bc).
#[derive(Clone, Copy)]
pub enum Bc {
    X = 0,
    Y = 1,
    Z = 2,
    W = 3,
}

const fn cop2(dest: u32, ft: u32, fs: u32, low11: u32) -> u32 {
    0x4A00_0000 | dest << 21 | ft << 16 | fs << 11 | low11
}

/// `lqc2 vf, off(base)`: carga 4 floats alineados a 16.
pub const fn lqc2(vf: u32, off: i16, base: u32) -> u32 {
    0xD800_0000 | base << 21 | vf << 16 | (off as u16) as u32
}
/// `sqc2 vf, off(base)`.
pub const fn sqc2(vf: u32, off: i16, base: u32) -> u32 {
    0xF800_0000 | base << 21 | vf << 16 | (off as u16) as u32
}
/// `qmtc2 gpr, vf`: los 128 bits de un GPR a un VF.
pub const fn qmtc2(gpr: u32, vf: u32) -> u32 {
    0x48A0_0000 | gpr << 16 | vf << 11
}
/// `qmfc2 gpr, vf`.
pub const fn qmfc2(gpr: u32, vf: u32) -> u32 {
    0x4820_0000 | gpr << 16 | vf << 11
}

macro_rules! op3 {
    ($($(#[$m:meta])* $name:ident = $funct:literal;)*) => {$(
        $(#[$m])*
        pub const fn $name(dest: u32, fd: u32, fs: u32, ft: u32) -> u32 {
            cop2(dest, ft, fs, fd << 6 | $funct)
        }
    )*};
}

op3! {
    /// fd = fs + ft
    vadd = 0x28;
    /// fd = fs - ft
    vsub = 0x2C;
    /// fd = fs * ft
    vmul = 0x2A;
    /// fd = ACC - fs * ft (segunda mitad del producto vectorial)
    vopmsub = 0x2E;
}

/// `vmaddbc fd, fs, ft.bc`: fd = ACC + fs * ft.bc
pub const fn vmadd_bc(dest: u32, fd: u32, fs: u32, ft: u32, bc: Bc) -> u32 {
    cop2(dest, ft, fs, fd << 6 | 0x08 | bc as u32)
}
/// `vmulbc fd, fs, ft.bc`: fd = fs * ft.bc
pub const fn vmul_bc(dest: u32, fd: u32, fs: u32, ft: u32, bc: Bc) -> u32 {
    cop2(dest, ft, fs, fd << 6 | 0x18 | bc as u32)
}
/// `vmulabc ACC, fs, ft.bc`: ACC = fs * ft.bc
pub const fn vmula_bc(dest: u32, fs: u32, ft: u32, bc: Bc) -> u32 {
    cop2(dest, ft, fs, 0x1BC | bc as u32)
}
/// `vmaddabc ACC, fs, ft.bc`: ACC += fs * ft.bc
pub const fn vmadda_bc(dest: u32, fs: u32, ft: u32, bc: Bc) -> u32 {
    cop2(dest, ft, fs, 0x0BC | bc as u32)
}
/// `vopmula ACC, fs, ft` (primera mitad del producto vectorial, xyz).
pub const fn vopmula(fs: u32, ft: u32) -> u32 {
    cop2(XYZ, ft, fs, 0x2FE)
}
/// `vnop`
pub const VNOP: u32 = 0x4A00_02FF;

#[cfg(test)]
mod tests {
    use super::*;

    /// Palabras de `mips64r5900el-ps2-elf-as -march=r5900` (ps2dev).
    #[test]
    fn coincide_con_gnu_as() {
        let casos = [
            (lqc2(1, 0, 13), 0xd9a10000),
            (sqc2(5, 16, 15), 0xf9e50010),
            (vmula_bc(XYZW, 1, 5, Bc::X), 0x4be509bc),
            (vmadda_bc(XYZW, 2, 5, Bc::Y), 0x4be510bd),
            (vmadda_bc(XYZW, 3, 5, Bc::Z), 0x4be518be),
            (vmadd_bc(XYZW, 6, 4, 5, Bc::W), 0x4be5218b),
            (vadd(XYZW, 6, 1, 2), 0x4be209a8),
            (vsub(XYZ, 6, 1, 2), 0x4bc209ac),
            (vmul(XYZW, 6, 1, 2), 0x4be209aa),
            (VNOP, 0x4a0002ff),
            (vopmula(1, 2), 0x4bc20afe),
            (vopmsub(XYZ, 6, 2, 1), 0x4bc111ae),
            (qmtc2(8, 7), 0x48a83800),
            (qmfc2(8, 7), 0x48283800),
        ];
        for (i, (got, want)) in casos.iter().enumerate() {
            assert_eq!(got, want, "caso {i}: {got:#010x} != {want:#010x}");
        }
    }
}
