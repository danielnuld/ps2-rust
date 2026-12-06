//! Snake sobre una rejilla de 32x22 celdas. El cuerpo vive en el heap
//! (`VecDeque` de `alloc`, servido por el allocator de ps2-rt) y la comida
//! sale de un xorshift sembrado con el contador de ciclos del R5900.
//!
//! Cruceta o stick: girar. START: reiniciar. Sin mando, la serpiente busca
//! la comida sola (y a veces se choca: entonces vuelve a empezar).

#![no_std]

extern crate alloc;

use alloc::collections::VecDeque;
use ps2_gs::regs::{self, Reg, PRIM_SPRITE};
use ps2_gs::{GifPacket, Gs, HEIGHT, WIDTH};
use ps2_pad::{Pad, State, DOWN, LEFT, RIGHT, START, UP};
use ps2_rt as _;

const CELDA: i32 = 20;
const COLS: i32 = WIDTH as i32 / CELDA; // 32
const FILAS: i32 = HEIGHT as i32 / CELDA; // 22
const FRAMES_POR_PASO: u32 = 6; // 10 pasos/s

type Pos = (i32, i32);

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

struct Juego {
    cuerpo: VecDeque<Pos>, // frente = cabeza
    dir: Pos,
    comida: Pos,
    rng: Rng,
}

impl Juego {
    fn new(semilla: u32) -> Self {
        let mut j = Juego {
            cuerpo: (0..4).map(|i| (COLS / 2 - i, FILAS / 2)).collect(),
            dir: (1, 0),
            comida: (0, 0),
            rng: Rng(semilla | 1),
        };
        j.nueva_comida();
        j
    }

    fn nueva_comida(&mut self) {
        loop {
            let r = self.rng.next();
            let p = ((r % COLS as u32) as i32, ((r >> 16) % FILAS as u32) as i32);
            if !self.cuerpo.contains(&p) {
                self.comida = p;
                return;
            }
        }
    }

    fn girar(&mut self, d: Pos) {
        if d != (0, 0) && (d.0 + self.dir.0, d.1 + self.dir.1) != (0, 0) {
            self.dir = d; // nunca media vuelta sobre si misma
        }
    }

    /// Piloto automatico: acercarse a la comida evitando chocar si puede.
    fn auto(&mut self) {
        let cab = self.cuerpo[0];
        let (dx, dy) = (self.comida.0 - cab.0, self.comida.1 - cab.1);
        let preferidas = [
            (dx.signum(), 0),
            (0, dy.signum()),
            self.dir,
            (self.dir.1, self.dir.0),
            (-self.dir.1, -self.dir.0),
        ];
        for d in preferidas {
            let sig = (cab.0 + d.0, cab.1 + d.1);
            if d != (0, 0) && (d.0 + self.dir.0, d.1 + self.dir.1) != (0, 0) && !self.choca(sig) {
                self.dir = d;
                return;
            }
        }
    }

    fn choca(&self, p: Pos) -> bool {
        p.0 < 0 || p.1 < 0 || p.0 >= COLS || p.1 >= FILAS || self.cuerpo.contains(&p)
    }

    /// Avanza una celda. false = game over.
    fn paso(&mut self) -> bool {
        let cab = self.cuerpo[0];
        let sig = (cab.0 + self.dir.0, cab.1 + self.dir.1);
        let cola = self.cuerpo.pop_back().unwrap();
        if self.choca(sig) {
            return false;
        }
        self.cuerpo.push_front(sig);
        if sig == self.comida {
            self.cuerpo.push_back(cola); // crecer
            self.nueva_comida();
        }
        true
    }
}

fn direccion(st: &State) -> Pos {
    if st.pressed(UP) || st.ly < -64 {
        (0, -1)
    } else if st.pressed(DOWN) || st.ly > 64 {
        (0, 1)
    } else if st.pressed(LEFT) || st.lx < -64 {
        (-1, 0)
    } else if st.pressed(RIGHT) || st.lx > 64 {
        (1, 0)
    } else {
        (0, 0)
    }
}

#[no_mangle]
pub extern "C" fn rust_main() {
    let mut gs = Gs::init();
    let mut pad = Pad::init();
    // Fondo + comida + hasta 32*22 segmentos, 3 qwords por sprite.
    let mut pkt = GifPacket::<{ 8 + 3 * (2 + (COLS * FILAS) as usize) }>::new();
    let mut j = Juego::new(ps2_rt::cycles());
    let mut hay_mando = false;
    let mut frame = 0u32;
    let mut muerto = 0u32; // frames de pausa tras chocar

    loop {
        let st = pad.poll();
        let d = direccion(&st);
        hay_mando |= d != (0, 0);
        if st.pressed(START) {
            j = Juego::new(ps2_rt::cycles());
            muerto = 0;
        }
        if hay_mando {
            j.girar(d);
        }

        frame = frame.wrapping_add(1);
        if muerto > 0 {
            muerto -= 1;
            if muerto == 0 {
                j = Juego::new(ps2_rt::cycles());
            }
        } else if frame % FRAMES_POR_PASO == 0 {
            if !hay_mando {
                j.auto();
            }
            if !j.paso() {
                muerto = 90;
            }
        }

        pkt.reset();
        pkt.ad(Reg::Frame1, gs.frame1_back());
        pkt.ad(Reg::Prim, PRIM_SPRITE);
        let (r, g, b) = if muerto > 0 {
            (0x30, 0x08, 0x08)
        } else {
            (0x0c, 0x12, 0x0c)
        };
        pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(0, 0, 0));
        pkt.ad(Reg::Xyz2, gs.vertex(WIDTH as i32, HEIGHT as i32, 0));
        let mut celda = |(x, y): Pos, (r, g, b): (u8, u8, u8)| {
            pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
            pkt.ad(Reg::Xyz2, gs.vertex(x * CELDA + 1, y * CELDA + 1, 0));
            pkt.ad(
                Reg::Xyz2,
                gs.vertex((x + 1) * CELDA - 1, (y + 1) * CELDA - 1, 0),
            );
        };

        celda(j.comida, (0xff, 0x50, 0x40));
        for (i, &p) in j.cuerpo.iter().enumerate() {
            let c = if i == 0 {
                (0xc0, 0xff, 0x80)
            } else {
                (0x40, 0xb0, 0x40)
            };
            celda(p, c);
        }

        gs.send(&mut pkt);
        gs.flip();
    }
}
