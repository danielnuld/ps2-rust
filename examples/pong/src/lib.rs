//! Pong contra la CPU. Fisica en `f32` (va a la FPU del R5900 via ps2-rt),
//! render con sprites del GS a 60 Hz.
//!
//! Stick izquierdo o cruceta arriba/abajo: mover la pala. START: reiniciar.
//! Sin mando, las dos palas juegan solas. A 7 puntos se reinicia el marcador.

#![no_std]

use ps2_gs::regs::{self, Reg, PRIM_SPRITE};
use ps2_gs::{GifPacket, Gs, HEIGHT, WIDTH};
use ps2_pad::{Pad, DOWN, START, UP};
use ps2_rt as _; // panic handler + allocator

const W: f32 = WIDTH as f32;
const H: f32 = HEIGHT as f32;
const PAD_W: f32 = 10.0;
const PAD_H: f32 = 64.0;
const BALL: f32 = 8.0;
const P1_X: f32 = 24.0;
const P2_X: f32 = W - 24.0 - PAD_W;
const SPEED0: f32 = 4.0;
const WIN: u8 = 7;

struct Juego {
    p1: f32, // y superior de cada pala
    p2: f32,
    bx: f32,
    by: f32,
    vx: f32,
    vy: f32,
    marcador: [u8; 2],
}

impl Juego {
    fn new() -> Self {
        let mut j = Juego {
            p1: (H - PAD_H) / 2.0,
            p2: (H - PAD_H) / 2.0,
            bx: 0.0,
            by: 0.0,
            vx: 0.0,
            vy: 0.0,
            marcador: [0; 2],
        };
        j.saque(1.0);
        j
    }

    fn saque(&mut self, dir: f32) {
        self.bx = (W - BALL) / 2.0;
        self.by = (H - BALL) / 2.0;
        self.vx = SPEED0 * dir;
        self.vy = 1.5;
    }

    /// Mueve la pala `y` hacia la bola, con velocidad limitada (la IA pierde).
    fn ia(&self, y: f32, max: f32) -> f32 {
        let objetivo = self.by + BALL / 2.0 - PAD_H / 2.0;
        y + (objetivo - y).clamp(-max, max)
    }

    /// Rebote contra una pala: el angulo depende de donde golpea.
    fn rebote(&mut self, pala_y: f32) {
        let off = (self.by + BALL / 2.0 - (pala_y + PAD_H / 2.0)) / (PAD_H / 2.0); // -1..1
        self.vx = -self.vx * 1.05;
        self.vx = self.vx.clamp(-12.0, 12.0);
        self.vy = off * 5.0;
    }

    fn paso(&mut self, mando_y: Option<f32>) {
        self.p1 = match mando_y {
            Some(dy) => self.p1 + dy,
            None => self.ia(self.p1, 4.0),
        }
        .clamp(0.0, H - PAD_H);
        self.p2 = self.ia(self.p2, 3.5).clamp(0.0, H - PAD_H);

        self.bx += self.vx;
        self.by += self.vy;
        if self.by < 0.0 || self.by > H - BALL {
            self.vy = -self.vy;
            self.by = self.by.clamp(0.0, H - BALL);
        }

        let choca = |px: f32, py: f32, bx: f32, by: f32| {
            bx < px + PAD_W && bx + BALL > px && by < py + PAD_H && by + BALL > py
        };
        if self.vx < 0.0 && choca(P1_X, self.p1, self.bx, self.by) {
            self.bx = P1_X + PAD_W;
            self.rebote(self.p1);
        } else if self.vx > 0.0 && choca(P2_X, self.p2, self.bx, self.by) {
            self.bx = P2_X - BALL;
            self.rebote(self.p2);
        }

        if self.bx < -BALL {
            self.punto(1, 1.0);
        } else if self.bx > W {
            self.punto(0, -1.0);
        }
    }

    fn punto(&mut self, quien: usize, dir: f32) {
        self.marcador[quien] += 1;
        if self.marcador[quien] >= WIN {
            self.marcador = [0; 2];
        }
        self.saque(dir);
    }
}

#[no_mangle]
pub extern "C" fn rust_main() {
    let mut gs = Gs::init();
    let mut pad = Pad::init();
    let mut pkt = GifPacket::<128>::new();
    let mut j = Juego::new();
    let mut hay_mando = false;

    loop {
        let st = pad.poll();
        hay_mando |= st.buttons != 0 || st.ly.unsigned_abs() > 24;
        if st.pressed(START) {
            j = Juego::new();
        }
        let dy = if st.pressed(UP) {
            -6.0
        } else if st.pressed(DOWN) {
            6.0
        } else if st.ly.unsigned_abs() > 16 {
            st.ly as f32 / 16.0
        } else {
            0.0
        };
        j.paso(hay_mando.then_some(dy));

        pkt.reset();
        pkt.ad(Reg::Frame1, gs.frame1_back());
        pkt.ad(Reg::Prim, PRIM_SPRITE);
        let mut rect = |x: i32, y: i32, w: i32, h: i32, (r, g, b): (u8, u8, u8)| {
            pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
            pkt.ad(Reg::Xyz2, gs.vertex(x, y, 0));
            pkt.ad(Reg::Xyz2, gs.vertex(x + w, y + h, 0));
        };

        rect(0, 0, WIDTH as i32, HEIGHT as i32, (0x10, 0x14, 0x1c));
        for y in (0..HEIGHT as i32).step_by(32) {
            rect(WIDTH as i32 / 2 - 2, y + 8, 4, 16, (0x40, 0x48, 0x58)); // red
        }
        // Marcador: un cuadro por punto, hacia fuera desde el centro.
        for i in 0..j.marcador[0] as i32 {
            rect(
                WIDTH as i32 / 2 - 28 - i * 18,
                16,
                12,
                12,
                (0x60, 0xc0, 0xff),
            );
        }
        for i in 0..j.marcador[1] as i32 {
            rect(
                WIDTH as i32 / 2 + 16 + i * 18,
                16,
                12,
                12,
                (0xff, 0x90, 0x60),
            );
        }
        rect(
            P1_X as i32,
            j.p1 as i32,
            PAD_W as i32,
            PAD_H as i32,
            (0x60, 0xc0, 0xff),
        );
        rect(
            P2_X as i32,
            j.p2 as i32,
            PAD_W as i32,
            PAD_H as i32,
            (0xff, 0x90, 0x60),
        );
        rect(
            j.bx as i32,
            j.by as i32,
            BALL as i32,
            BALL as i32,
            (0xff, 0xff, 0xff),
        );

        gs.send(&mut pkt);
        gs.flip();
    }
}
