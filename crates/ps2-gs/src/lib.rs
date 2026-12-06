//! El Graphics Synthesizer en crudo desde Rust seguro.
//!
//! NTSC 640x448 entrelazado, CT32, doble buffer, packets A+D.
//! Sin gsKit ni libgraph: el modo de video se programa por syscall + MMIO y
//! el dibujado por GIF packets que el canal 2 del DMAC lleva al GS.
//!
//! El `unsafe` del crate vive en `hw.rs`; esta fachada y el codigo de los
//! ejemplos son 100% seguros.

#![no_std]

extern crate alloc;

mod gif;
mod hw;
pub mod regs;

pub use gif::GifPacket;

use alloc::vec::Vec;
use gif::Qword;

use ps2sdk_sys::kernel::{GsPutIMR, SetGsCrt};
use regs::Reg;

/// Espera el siguiente vsync (polling de CSR). Sirve tambien en modo texto
/// de libdebug, que ya programo el CRT: reloj de 60 Hz sin `Gs`.
pub fn wait_vsync() {
    hw::wait_vsync();
}

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 448;

// Espacio de primitivas: la ventana de 640x448 centrada en el rango de 4096.
const OFX_PX: u64 = 2048 - (WIDTH as u64) / 2;
const OFY_PX: u64 = 2048 - (HEIGHT as u64) / 2;

// VRAM, en unidades de 8 KiB (las de FRAME.FBP y DISPFB.FBP):
// dos framebuffers CT32 de 640x448 (140 paginas cada uno) y nada mas.
const FB_PAGES: u64 = (WIDTH as u64 * HEIGHT as u64 * 4) / 8192; // 140
const FBP: [u64; 2] = [0, FB_PAGES];
const ZBP_MASKED: u64 = 2 * FB_PAGES; // nunca se escribe (ZMSK=1)

pub struct Gs {
    /// Indice del framebuffer visible; se dibuja en el otro.
    front: usize,
}

impl Gs {
    /// Inicializa NTSC 640x448 entrelazado (modo field), CT32, doble buffer.
    /// Valores de DISPLAY calcados de gsKit para este modo.
    pub fn init() -> Gs {
        hw::dmac_enable();
        hw::gs_reset();
        unsafe {
            // Syscalls del kernel de la EE: seguros por contrato del sistema.
            GsPutIMR(0x7F00); // enmascara interrupciones del GS; CSR latchea igual
            SetGsCrt(1, 2, 0); // entrelazado, NTSC, field
        }

        // Circuito de lectura 2, como gsKit: EN2 | CRTMD | AMOD | ALP=0x80.
        hw::set_pmode(0x8046);
        // DX=652, DY=50, MAGH=3 (640 px -> 2560 VCK), MAGV=0, DW=2559, DH=447.
        hw::set_display2(652 | 50 << 12 | 3 << 23 | 2559 << 32 | 447 << 44);
        hw::set_bgcolor(0x20 | 0x20 << 8 | 0x20 << 16);

        let mut gs = Gs { front: 0 };
        hw::set_dispfb2(Self::dispfb(FBP[0]));

        // Entorno de dibujado que no cambia por frame.
        let mut env = GifPacket::<16>::new();
        env.ad(Reg::PrModeCont, 1); // PRIM manda, no PRMODE
        env.ad(Reg::XyOffset1, regs::xyoffset1(OFX_PX, OFY_PX));
        env.ad(
            Reg::Scissor1,
            regs::scissor1(0, WIDTH as u64 - 1, 0, HEIGHT as u64 - 1),
        );
        env.ad(Reg::Zbuf1, regs::zbuf1_masked(ZBP_MASKED));
        env.ad(Reg::Test1, regs::test1_no_depth());
        env.ad(Reg::ColClamp, 1);
        env.ad(Reg::Dither, 0);
        gs.send(&mut env);
        gs
    }

    const fn dispfb(fbp: u64) -> u64 {
        // FBP | FBW=10 (unidades de 64 px) | PSM=0 (CT32)
        fbp | 10 << 9
    }

    /// FBP del buffer de dibujo actual, para el FRAME_1 del packet del frame.
    pub fn back_fbp(&self) -> u64 {
        FBP[1 - self.front]
    }

    /// Valor de FRAME_1 apuntando al buffer de dibujo actual.
    pub fn frame1_back(&self) -> u64 {
        regs::frame1(self.back_fbp(), (WIDTH as u64) / 64, 0)
    }

    /// Convierte pixel (con origen en la esquina superior izquierda de la
    /// pantalla) a coordenada de vertice 12.4 del espacio de primitivas.
    pub fn vertex(&self, x_px: i32, y_px: i32, z: u32) -> u64 {
        self.vertex_fp4(x_px << 4, y_px << 4, z)
    }

    /// Como `vertex`, pero con la coordenada de pantalla ya en 12.4
    /// (subpixel), como sale de una proyeccion en punto fijo.
    pub fn vertex_fp4(&self, x_fp4: i32, y_fp4: i32, z: u32) -> u64 {
        let x = (x_fp4 + ((OFX_PX as i32) << 4)) as u16;
        let y = (y_fp4 + ((OFY_PX as i32) << 4)) as u16;
        regs::xyz2(x, y, z)
    }

    /// Sella y envia el packet al GIF. Flush de cache incluido.
    pub fn send<const CAP: usize>(&mut self, pkt: &mut GifPacket<CAP>) {
        let (ptr, qwords) = pkt.seal();
        hw::gif_send(ptr, qwords);
    }

    /// Espera el vsync y muestra lo recien dibujado; el buffer que estaba
    /// visible pasa a ser el de dibujo.
    pub fn flip(&mut self) {
        hw::wait_vsync();
        self.front = 1 - self.front;
        hw::set_dispfb2(Self::dispfb(FBP[self.front]));
    }

    /// Sube una textura CT32 a VRAM por GIF en modo IMAGE y hace TEXFLUSH.
    /// `dbp` en unidades de 64 words (256 bytes). Sincrono: al volver, los
    /// datos estan en VRAM y `data` puede liberarse.
    pub fn upload_texture(&mut self, dbp: u64, w: u16, h: u16, data: &[u32]) {
        assert_eq!(data.len(), w as usize * h as usize, "tamano no cuadra");
        assert_eq!(data.len() % 4, 0, "la transferencia va en qwords");
        let img_qw = data.len() / 4;
        assert!(
            img_qw < 0x8000,
            "una sola transferencia IMAGE: max 32k qwords"
        );

        let mut buf: Vec<Qword> = Vec::with_capacity(2 + 4 + img_qw);
        // Setup del blit: tag A+D con los 4 registros de transferencia.
        buf.push(Qword([4 | 1 << 60, 0xE]));
        buf.push(Qword([
            regs::bitbltbuf_upload(dbp, (w as u64).div_ceil(64)),
            regs::Reg::BitBltBuf as u64,
        ]));
        buf.push(Qword([0, regs::Reg::TrxPos as u64]));
        buf.push(Qword([
            regs::trxreg(w as u64, h as u64),
            regs::Reg::TrxReg as u64,
        ]));
        buf.push(Qword([0, regs::Reg::TrxDir as u64]));
        // Tag IMAGE (FLG=2) + los pixeles tal cual.
        buf.push(Qword([img_qw as u64 | 1 << 15 | 2 << 58, 0]));
        for px in data.chunks_exact(4) {
            buf.push(Qword([
                px[0] as u64 | (px[1] as u64) << 32,
                px[2] as u64 | (px[3] as u64) << 32,
            ]));
        }
        hw::gif_send(buf.as_ptr(), buf.len());

        // TEXFLUSH: invalida el cache de texturas antes del primer uso.
        let mut flush = GifPacket::<2>::new();
        flush.ad(regs::Reg::TexFlush, 0);
        self.send(&mut flush);
    }
}
