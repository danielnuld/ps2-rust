//! Registros generales del GS (los que viajan por GIF packet, no por MMIO)
//! y constructores puros de sus valores. Layouts segun GS User's Manual.
//!
//! Nota de la politica de floats: el campo Q de RGBAQ es el patron de bits
//! de 1.0f (0x3F80_0000) como constante u64 — ningun f32 cruza nada.

/// Direcciones de registro para el modo A+D del GIF.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Reg {
    Prim = 0x00,
    RgbaQ = 0x01,
    Uv = 0x03,
    Xyz2 = 0x05,
    Tex0_1 = 0x06,
    Tex1_1 = 0x14,
    XyOffset1 = 0x18,
    PrModeCont = 0x1A,
    TexFlush = 0x3F,
    Scissor1 = 0x40,
    Dither = 0x45,
    ColClamp = 0x46,
    Test1 = 0x47,
    Frame1 = 0x4C,
    Zbuf1 = 0x4E,
    BitBltBuf = 0x50,
    TrxPos = 0x51,
    TrxReg = 0x52,
    TrxDir = 0x53,
}

/// Tipos de primitiva (campo PRIM, bits 0-2).
pub const PRIM_TRIANGLE: u64 = 3;
pub const PRIM_TRISTRIP: u64 = 4;
pub const PRIM_SPRITE: u64 = 6;
/// Sombreado gouraud (IIP, bit 3).
pub const PRIM_GOURAUD: u64 = 1 << 3;
/// Texturizado (TME, bit 4).
pub const PRIM_TEXTURED: u64 = 1 << 4;
/// Coordenadas de textura UV enteras (FST, bit 8): mapeado afin, sin Q.
/// Es la via sin floats; STQ con correccion de perspectiva llegara cuando
/// haya con que construir el patron de bits de Q sin f32.
pub const PRIM_UV: u64 = 1 << 8;

pub const fn rgbaq(r: u8, g: u8, b: u8, a: u8) -> u64 {
    // Q = 1.0f como patron de bits; solo importa para STQ (texturas, fase 5).
    (r as u64) | (g as u64) << 8 | (b as u64) << 16 | (a as u64) << 24 | 0x3F80_0000 << 32
}

/// Vertice en 12.4: `x`/`y` ya llevan el offset de XYOFFSET sumado.
pub const fn xyz2(x: u16, y: u16, z: u32) -> u64 {
    (x as u64) | (y as u64) << 16 | (z as u64) << 32
}

/// FBP en unidades de 8 KiB, FBW en unidades de 64 pixeles, PSM 0 = CT32.
pub const fn frame1(fbp: u64, fbw: u64, psm: u64) -> u64 {
    fbp | fbw << 16 | psm << 24
}

/// Z-buffer enmascarado (ZMSK=1): la fase 3 no usa Z, pero el registro debe
/// apuntar a VRAM valida aunque nunca se escriba.
pub const fn zbuf1_masked(zbp: u64) -> u64 {
    zbp | 1 << 32
}

/// ZTE=1 con ZTST=ALWAYS: el test de profundidad existe pero siempre pasa.
/// (ZTE=0 es comportamiento indefinido segun el manual; esto es lo correcto.)
pub const fn test1_no_depth() -> u64 {
    1 << 16 | 1 << 17
}

/// Offsets del espacio de primitivas, en 12.4.
pub const fn xyoffset1(ofx_px: u64, ofy_px: u64) -> u64 {
    (ofx_px << 4) | (ofy_px << 4) << 32
}

pub const fn scissor1(x0: u64, x1: u64, y0: u64, y1: u64) -> u64 {
    x0 | x1 << 16 | y0 << 32 | y1 << 48
}

/// Coordenada de textura UV en 12.4 (para PRIM con FST=1).
pub const fn uv(u_px: u16, v_px: u16) -> u64 {
    ((u_px as u64) << 4) | ((v_px as u64) << 4) << 16
}

/// TEX0 para textura CT32 sin CLUT, TFX=MODULATE, TCC=RGB.
/// `tbp` en unidades de 64 words (256 bytes); `tbw` en unidades de 64 px;
/// `tw`/`th` como log2 del tamano.
pub const fn tex0(tbp: u64, tbw: u64, tw_log2: u64, th_log2: u64) -> u64 {
    tbp | tbw << 14 | tw_log2 << 26 | th_log2 << 30
}

/// TEX1: filtro bilineal en ampliacion y reduccion, sin mipmaps.
pub const fn tex1_bilinear() -> u64 {
    1 << 5 | 1 << 6
}

/// BITBLTBUF solo con el lado de destino (subida host -> VRAM).
/// `dbp` en unidades de 64 words; `dbw` en unidades de 64 px; PSM CT32.
pub const fn bitbltbuf_upload(dbp: u64, dbw: u64) -> u64 {
    dbp << 32 | dbw << 48
}

/// TRXREG: tamano del rectangulo a transferir, en pixeles.
pub const fn trxreg(w: u64, h: u64) -> u64 {
    w | h << 32
}
