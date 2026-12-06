//! GIF packets en modo PACKED A+D: cada qword es (valor de 64 bits,
//! direccion de registro). Es la forma mas simple y general de programar
//! el GS; las formas empaquetadas por tipo llegan cuando el volumen de
//! vertices lo pida.
//!
//! Invariantes que este tipo garantiza y un packet a mano no:
//! - el buffer esta alineado a 128 bits (obligatorio para el DMA);
//! - NLOOP sale del numero real de escrituras (`seal`), nunca a mano;
//! - EOP siempre va puesto: un packet, una transferencia.

use crate::regs::Reg;

#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub(crate) struct Qword(pub [u64; 2]);

#[repr(C, align(16))]
pub struct GifPacket<const CAP: usize> {
    qw: [Qword; CAP],
    /// Qwords ocupados, incluida la ranura 0 reservada para el GIFtag.
    len: usize,
}

impl<const CAP: usize> GifPacket<CAP> {
    pub fn new() -> Self {
        Self {
            qw: [Qword([0, 0]); CAP],
            len: 1,
        }
    }

    /// Vacia el packet (la ranura del tag queda reservada).
    pub fn reset(&mut self) {
        self.len = 1;
    }

    /// Escribe `value` en el registro `reg` (modo A+D).
    /// Se agota la capacidad => panic (visible en pantalla via ps2-rt).
    pub fn ad(&mut self, reg: Reg, value: u64) {
        assert!(self.len < CAP, "GifPacket lleno: sube CAP");
        self.qw[self.len] = Qword([value, reg as u64]);
        self.len += 1;
    }

    /// Sella el GIFtag y devuelve (puntero, qwords) para el DMA.
    pub(crate) fn seal(&mut self) -> (*const Qword, usize) {
        let nloop = (self.len - 1) as u64;
        assert!(nloop > 0, "GifPacket vacio");
        assert!(nloop < 0x8000, "NLOOP es de 15 bits");
        // NLOOP | EOP | NREG=1; REGS = 0xE (A+D) en los 64 altos.
        self.qw[0] = Qword([nloop | 1 << 15 | 1 << 60, 0xE]);
        (self.qw.as_ptr(), self.len)
    }
}
