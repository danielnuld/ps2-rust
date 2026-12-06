//! demo/cube — cubo texturizado girando a 60 Hz,
//! matematica Q16.16, GIF packets tipados, pad. Cero floats, cero unsafe,
//! cero C de dibujado.
//!
//! Controles: stick izquierdo = velocidad de rotacion; CROSS = volver al
//! giro por defecto. La barra blanca inferior avanza 1 px por frame: si
//! barre la pantalla suave y sin saltos (~10.7 s por pasada en NTSC), el
//! demo va clavado a 60 Hz. En PCSX2, el contador de FPS del emulador es
//! el juez; en consola, la barra.

#![no_std]

mod fx;
mod sin_table;

use fx::{mul, Fx, Vec3, ONE};
use ps2_gs::regs::{self, Reg, PRIM_GOURAUD, PRIM_SPRITE, PRIM_TEXTURED, PRIM_TRISTRIP, PRIM_UV};
use ps2_gs::{GifPacket, Gs, HEIGHT, WIDTH};
use ps2_pad::{Pad, State};
use ps2_rt as _; // panic handler + allocator + texto de arranque

extern crate alloc;
use alloc::vec::Vec;

/// VRAM: la textura va tras los dos framebuffers (2 x 140 paginas de 8 KiB
/// = 2 293 760 bytes), en unidades de 64 words: /256 = 8960.
const TEX_DBP: u64 = 8960;
const TEX_SIZE: u16 = 64;
/// Distancia de la camara al centro del cubo, Q16.16.
const CAM_DIST: Fx = 7 * ONE / 2; // 3.5
/// Escala de proyeccion en pixeles por unidad a z=1.
const FOCAL: i64 = 460;

// Ejes: x derecha, y abajo (como la pantalla), z alejandose de la camara.
const VERTS: [Vec3; 8] = [
    Vec3::new(-ONE, -ONE, -ONE),
    Vec3::new(ONE, -ONE, -ONE),
    Vec3::new(ONE, ONE, -ONE),
    Vec3::new(-ONE, ONE, -ONE),
    Vec3::new(-ONE, -ONE, ONE),
    Vec3::new(ONE, -ONE, ONE),
    Vec3::new(ONE, ONE, ONE),
    Vec3::new(-ONE, ONE, ONE),
];

/// Caras como [tl, tr, bl, br] vistas desde fuera (orden de tira: los dos
/// triangulos (tl,tr,bl) y (tr,bl,br) cubren el quad), mas la normal.
struct Face {
    corners: [usize; 4],
    normal: Vec3,
    tint: (u8, u8, u8),
}

const FACES: [Face; 6] = [
    Face {
        corners: [0, 1, 3, 2],
        normal: Vec3::new(0, 0, -ONE),
        tint: (0xFF, 0xFF, 0xFF),
    },
    Face {
        corners: [5, 4, 6, 7],
        normal: Vec3::new(0, 0, ONE),
        tint: (0xFF, 0xD0, 0x90),
    },
    Face {
        corners: [4, 0, 7, 3],
        normal: Vec3::new(-ONE, 0, 0),
        tint: (0x90, 0xD0, 0xFF),
    },
    Face {
        corners: [1, 5, 2, 6],
        normal: Vec3::new(ONE, 0, 0),
        tint: (0xFF, 0x90, 0x90),
    },
    Face {
        corners: [4, 5, 0, 1],
        normal: Vec3::new(0, -ONE, 0),
        tint: (0x90, 0xFF, 0x90),
    },
    Face {
        corners: [3, 2, 7, 6],
        normal: Vec3::new(0, ONE, 0),
        tint: (0xD0, 0x90, 0xFF),
    },
];

/// Damero 8x8 con rejilla, generado en runtime: sin pipeline de assets.
fn checker() -> Vec<u32> {
    let n = TEX_SIZE as usize;
    let mut px = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let cell = (x / 8 + y / 8) % 2 == 0;
            let edge = x % 8 == 0 || y % 8 == 0;
            let v: u32 = if edge {
                0x30
            } else if cell {
                0xE8
            } else {
                0x70
            };
            // A=0x80 (opaco neutro), formato ABGR en memoria.
            px.push(0x8000_0000 | v << 16 | v << 8 | v);
        }
    }
    px
}

/// Proyeccion en perspectiva a 12.4 de pantalla (i64 solo aqui: 8 divisiones
/// por frame, el resto del frame es i32).
fn project(v: Vec3) -> (i32, i32) {
    let z = (v.z + CAM_DIST) as i64;
    let x = (v.x as i64 * (FOCAL << 4) / z) as i32 + ((WIDTH as i32 / 2) << 4);
    let y = (v.y as i64 * (FOCAL << 4) / z) as i32 + ((HEIGHT as i32 / 2) << 4);
    (x, y)
}

#[cfg(feature = "main")]
#[no_mangle]
pub extern "C" fn rust_main() {
    // Checkpoints de arranque: si algo se atasca antes del primer frame,
    // el ultimo texto visible dice donde (y un panic lo dice mejor).
    ps2_rt::debug::init_screen();
    ps2_rt::println!("\n\n  demo/cube arrancando");
    ps2_rt::println!("  [1/3] pad...");
    let mut pad = Pad::init();
    ps2_rt::println!("  [2/3] GS + textura...");
    let mut gs = Gs::init();
    ps2_rt::println!("  [3/3] entrando al bucle (este texto debe desaparecer)");
    run(&mut gs, &mut pad, |_| true);
}

/// Bucle del cubo (sube su textura al entrar); sale cuando `seguir`
/// devuelve false (se consulta una vez por frame con el estado del mando).
pub fn run(gs: &mut Gs, pad: &mut Pad, mut seguir: impl FnMut(&State) -> bool) {
    gs.upload_texture(TEX_DBP, TEX_SIZE, TEX_SIZE, &checker());

    let mut pkt = GifPacket::<96>::new();
    let (mut ay, mut ax) = (0i32, 0i32); // angulos, 1024 = vuelta
    let (mut vy, mut vx) = (3i32, 1i32); // velocidad por defecto
    let mut t: u32 = 0;

    loop {
        let st = pad.poll();
        if !seguir(&st) {
            return;
        }
        if st.lx != 0 || st.ly != 0 {
            vy = st.lx as i32 / 12;
            vx = st.ly as i32 / 12;
        }
        if st.pressed(ps2_pad::CROSS) {
            (vy, vx) = (3, 1);
        }
        ay = (ay + vy) & 1023;
        ax = (ax + vx) & 1023;

        // Transformar una vez por frame.
        let world: [Vec3; 8] = core::array::from_fn(|i| VERTS[i].rotate(ay, ax));
        let screen: [(i32, i32); 8] = core::array::from_fn(|i| project(world[i]));

        pkt.reset();
        pkt.ad(Reg::Frame1, gs.frame1_back());

        // Fondo.
        pkt.ad(Reg::Prim, PRIM_SPRITE);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(0x14, 0x14, 0x1C, 0x80));
        pkt.ad(Reg::Xyz2, gs.vertex(0, 0, 0));
        pkt.ad(Reg::Xyz2, gs.vertex(WIDTH as i32, HEIGHT as i32, 0));

        // Textura y filtro, una vez por frame.
        pkt.ad(Reg::Tex0_1, regs::tex0(TEX_DBP, 1, 6, 6));
        pkt.ad(Reg::Tex1_1, regs::tex1_bilinear());

        for face in &FACES {
            // Culling en espacio de pantalla: el cubo es convexo, las caras
            // visibles no se solapan — no hace falta ordenar (painter's
            // innecesario por convexidad) ni Z-buffer.
            let [a, b, c, d] = face.corners;
            let (ax_, ay_) = screen[a];
            let (bx, by) = screen[b];
            let (cx, cy) = screen[c];
            let cross =
                (bx - ax_) as i64 * (cy - ay_) as i64 - (by - ay_) as i64 * (cx - ax_) as i64;
            if cross <= 0 {
                continue;
            }

            // Luz de camara: brillo por la componente -z de la normal girada.
            let nz = face.normal.rotate(ay, ax).z;
            let bright = 0x30 + (mul(-nz, 0x58 << 16) >> 16).clamp(0, 0x58) as u32;
            let (tr, tg, tb) = face.tint;
            let shade = |c: u8| ((c as u32 * bright) >> 8) as u8;
            let rgba = regs::rgbaq(shade(tr), shade(tg), shade(tb), 0x80);

            // Pasada 1: la cara solida, sin textura. Si el texturizado
            // estuviera roto, el cubo se ve igualmente (de colores planos)
            // y el fallo queda acotado a la pasada 2 de un vistazo.
            pkt.ad(Reg::Prim, PRIM_TRISTRIP | PRIM_GOURAUD);
            for idx in [a, b, c, d] {
                let (sx, sy) = screen[idx];
                pkt.ad(Reg::RgbaQ, rgba);
                pkt.ad(Reg::Xyz2, gs.vertex_fp4(sx, sy, 0));
            }

            // Pasada 2: la misma cara texturizada encima.
            pkt.ad(
                Reg::Prim,
                PRIM_TRISTRIP | PRIM_GOURAUD | PRIM_TEXTURED | PRIM_UV,
            );
            let uvs = [
                (0u16, 0u16),
                (TEX_SIZE - 1, 0),
                (0, TEX_SIZE - 1),
                (TEX_SIZE - 1, TEX_SIZE - 1),
            ];
            for (idx, &(u, v)) in [a, b, c, d].iter().zip(&uvs) {
                let (sx, sy) = screen[*idx];
                pkt.ad(Reg::RgbaQ, rgba);
                pkt.ad(Reg::Uv, regs::uv(u, v));
                pkt.ad(Reg::Xyz2, gs.vertex_fp4(sx, sy, 0));
            }
        }

        // Barra de 60 Hz: 1 px por frame; una pasada completa = 640 frames.
        pkt.ad(Reg::Prim, PRIM_SPRITE);
        pkt.ad(Reg::RgbaQ, regs::rgbaq(0xE0, 0xE0, 0xE0, 0x80));
        let bx = (t % WIDTH) as i32;
        pkt.ad(Reg::Xyz2, gs.vertex(bx, HEIGHT as i32 - 12, 0));
        pkt.ad(Reg::Xyz2, gs.vertex(bx + 3, HEIGHT as i32 - 4, 0));

        gs.send(&mut pkt);
        gs.flip();
        t = t.wrapping_add(1);
    }
}
