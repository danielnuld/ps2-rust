//! Triangulo gouraud a 60 Hz que responde al mando.
//! Stick izquierdo: mover. CROSS: ciclar los colores de los vertices.
//! Sin mando conectado, oscila solo (matematica entera, sin floats).

#![no_std]

use ps2_gs::regs::{self, Reg, PRIM_GOURAUD, PRIM_SPRITE, PRIM_TRIANGLE};
use ps2_gs::{GifPacket, Gs, HEIGHT, WIDTH};
use ps2_pad::{Pad, State};
use ps2_rt as _; // panic handler + allocator

const COLORS: [(u8, u8, u8); 3] = [(0xFF, 0x00, 0x00), (0x00, 0xFF, 0x00), (0x00, 0x00, 0xFF)];

#[cfg(feature = "main")]
#[no_mangle]
pub extern "C" fn rust_main() {
    run(&mut Gs::init(), &mut Pad::init(), |_| true);
}

/// Bucle del triangulo; sale cuando `seguir` devuelve false (se consulta
/// una vez por frame con el estado del mando).
pub fn run(gs: &mut Gs, pad: &mut Pad, mut seguir: impl FnMut(&State) -> bool) {
    let mut pkt = GifPacket::<32>::new();

    let mut t: i32 = 0;
    let (mut x, mut y) = (0i32, 0i32); // desplazamiento acumulado
    let mut palette: usize = 0; // rotacion de colores
    let mut cross_held = false;

    loop {
        let st = pad.poll();
        if !seguir(&st) {
            return;
        }

        if st.buttons != 0 || st.lx != 0 || st.ly != 0 {
            // Con mando: el stick mueve (sensibilidad /16), CROSS cicla.
            x += st.lx as i32 / 16;
            y += st.ly as i32 / 16;
        } else if st.buttons == 0 {
            // Flanco de subida de CROSS, no autorepeat.
            cross_held = false;
        }
        if st.pressed(ps2_pad::CROSS) && !cross_held {
            cross_held = true;
            palette = (palette + 1) % 3;
        }

        // Sin input nunca visto (o mando ausente): vaiven de cortesia.
        let osc = if x == 0 && y == 0 {
            (t % 160 - 80).abs() - 40
        } else {
            0
        };

        // Que el triangulo no se salga del scissor.
        x = x.clamp(-280, 280);
        y = y.clamp(-60, 60);

        let c = |i: usize| COLORS[(i + palette) % 3];

        pkt.reset();
        pkt.ad(Reg::Frame1, gs.frame1_back());

        // Fondo: un sprite plano que cubre la pantalla.
        pkt.ad(Reg::Prim, PRIM_SPRITE);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(0x18, 0x18, 0x20, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(0, 0, 0));
        pkt.ad(Reg::Xyz2, gs.vertex(WIDTH as i32, HEIGHT as i32, 0));

        // El triangulo.
        pkt.ad(Reg::Prim, PRIM_TRIANGLE | PRIM_GOURAUD);
        let (r, g, b) = c(0);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(320 + x + osc, 64 + y, 0));
        let (r, g, b) = c(1);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(96 + x, 384 + y, 0));
        let (r, g, b) = c(2);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(r, g, b, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(544 + x, 384 + y, 0));

        gs.send(&mut pkt);
        gs.flip();
        t = t.wrapping_add(1);
    }
}
