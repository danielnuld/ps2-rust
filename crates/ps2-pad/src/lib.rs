//! El mando, en seguro: carga `sio2man` y `padman` desde rom0 (estan en la
//! BIOS: no hay que embeber ningun IRX), abre el puerto 0 y expone el estado
//! como struct por frame.
//!
//! Invariantes del unsafe interno:
//! - El buffer de `padPortOpen` (256 bytes, alineado a 64) lo escribe el IOP
//!   via SIF DMA: vive en un `Box` que `Pad` posee, con lo que ni se mueve
//!   ni se libera mientras el puerto este abierto.
//! - `btns` del hardware es activo-bajo; `State` lo entrega activo-alto.

#![no_std]

extern crate alloc;

use alloc::boxed::Box;
use core::ffi::c_void;
use core::ptr;
use ps2sdk_sys::pad as sys;
use ps2sdk_sys::sif;

// Mascaras de boton (activo-alto en `State::buttons`).
pub const CROSS: u16 = sys::PAD_CROSS as u16;
pub const CIRCLE: u16 = sys::PAD_CIRCLE as u16;
pub const SQUARE: u16 = sys::PAD_SQUARE as u16;
pub const TRIANGLE: u16 = sys::PAD_TRIANGLE as u16;
pub const UP: u16 = sys::PAD_UP as u16;
pub const DOWN: u16 = sys::PAD_DOWN as u16;
pub const LEFT: u16 = sys::PAD_LEFT as u16;
pub const RIGHT: u16 = sys::PAD_RIGHT as u16;
pub const L1: u16 = sys::PAD_L1 as u16;
pub const R1: u16 = sys::PAD_R1 as u16;
pub const START: u16 = sys::PAD_START as u16;
pub const SELECT: u16 = sys::PAD_SELECT as u16;

/// Estado del mando en un frame. Sticks centrados en 0 (-128..127).
#[derive(Clone, Copy, Default)]
pub struct State {
    /// Botones activos (1 = pulsado).
    pub buttons: u16,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

impl State {
    pub fn pressed(&self, mask: u16) -> bool {
        self.buttons & mask != 0
    }
}

#[repr(C, align(64))]
struct PadBuf([u8; 256]);

pub struct Pad {
    port: i32,
    slot: i32,
    // Poseido, nunca leido desde Rust: el IOP escribe aqui. Mantenerlo vivo
    // es el contrato con padPortOpen.
    _buf: Box<PadBuf>,
    analog_requested: bool,
}

impl Pad {
    /// Carga los modulos del IOP y abre puerto 0, slot 0. No bloquea
    /// esperando un mando: si no hay, `poll()` devuelve estado neutro.
    pub fn init() -> Pad {
        let mut buf = Box::new(PadBuf([0; 256]));
        unsafe {
            sif::sceSifInitRpc(0);
            // rom0: los modulos de la BIOS. Devuelven id >= 0; si fallan, el
            // padInit posterior tambien fallara y poll() quedara neutro —
            // sin pantalla de la muerte por un mando ausente.
            sif::SifLoadModule(c"rom0:SIO2MAN".as_ptr(), 0, ptr::null());
            sif::SifLoadModule(c"rom0:PADMAN".as_ptr(), 0, ptr::null());
            sys::padInit(0);
            sys::padPortOpen(0, 0, buf.0.as_mut_ptr() as *mut c_void);
        }
        Pad {
            port: 0,
            slot: 0,
            _buf: buf,
            analog_requested: false,
        }
    }

    /// Estado de este frame. Neutro si el mando no esta listo o no existe.
    pub fn poll(&mut self) -> State {
        let ready =
            unsafe { sys::padGetState(self.port, self.slot) } == sys::PAD_STATE_STABLE as i32;
        if !ready {
            return State::default();
        }

        // Primer frame estable: pedir modo analogico (DUALSHOCK) una vez.
        // Si el mando no lo soporta, los sticks quedan en 0 y ya.
        if !self.analog_requested {
            self.analog_requested = true;
            unsafe {
                sys::padSetMainMode(
                    self.port,
                    self.slot,
                    sys::PAD_MMODE_DUALSHOCK as i32,
                    sys::PAD_MMODE_LOCK as i32,
                );
            }
            // padSetMainMode reinicia la negociacion; este frame, neutro.
            return State::default();
        }

        let mut raw = sys::padButtonStatus {
            ok: 0,
            mode: 0,
            btns: 0,
            rjoy_h: 0,
            rjoy_v: 0,
            ljoy_h: 0,
            ljoy_v: 0,
            right_p: 0,
            left_p: 0,
            up_p: 0,
            down_p: 0,
            triangle_p: 0,
            circle_p: 0,
            cross_p: 0,
            square_p: 0,
            l1_p: 0,
            r1_p: 0,
            l2_p: 0,
            r2_p: 0,
            unkn16: [0; 12],
        };
        let ok = unsafe { sys::padRead(self.port, self.slot, &mut raw) };
        if ok == 0 {
            return State::default();
        }

        State {
            buttons: !raw.btns, // el hardware es activo-bajo
            lx: center(raw.ljoy_h),
            ly: center(raw.ljoy_v),
            rx: center(raw.rjoy_h),
            ry: center(raw.rjoy_v),
        }
    }
}

/// 0..255 con centro en 0x80 -> -128..127 con centro en 0, y zona muerta.
fn center(v: u8) -> i16 {
    let c = v as i16 - 128;
    if c.abs() < 24 {
        0
    } else {
        c
    }
}
