//! Todas las pruebas basicas en un solo ELF, para lanzarlo una vez
//! (desde NULD, uLaunchELF...) en consola real o en PCSX2.
//!
//! 1. Texto: hola + heap (Vec de 1 MiB verificado)
//! 2. Triangulo gouraud con pad (stick mueve, X colores)
//! 3. Cubo texturizado, barra de 60 Hz abajo
//! 4. Panic deliberado: debe verse mensaje y archivo:linea
//!
//! START pasa a la siguiente; sin mando, cada etapa avanza sola a los 20 s.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use ps2_gs::Gs;
use ps2_pad::{Pad, State, START};
use ps2_rt::println;

const ETAPA_FRAMES: u32 = 20 * 60;
const ELEMS: usize = 262_144; // 1 MiB de u32

fn hash(i: u32) -> u32 {
    i.wrapping_mul(2_654_435_761)
}

/// Sigue hasta un flanco de START o `ETAPA_FRAMES` frames. Empieza como si
/// START estuviera pulsado: el que cerro la etapa anterior no salta esta.
fn etapa() -> impl FnMut(&State) -> bool {
    let (mut frames, mut prev) = (0u32, true);
    move |st| {
        frames += 1;
        let now = st.pressed(START);
        let flanco = now && !prev;
        prev = now;
        !flanco && frames < ETAPA_FRAMES
    }
}

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    println!("\n\n  ps2-rust: suite de pruebas");
    println!("  --------------------------------------\n");
    println!(
        "  [0] hola desde Rust; sum(x*x, 1..=10) = {}",
        (1..=10u32).map(|x| x * x).sum::<u32>()
    );

    let v: Vec<u32> = (0..ELEMS as u32).map(hash).collect();
    let corruptos = (0..ELEMS as u32)
        .filter(|&i| v[i as usize] != hash(i))
        .count();
    println!(
        "  [1] heap: Vec de 1 MiB en {:p}, {} corruptos",
        v.as_ptr(),
        corruptos
    );
    drop(v);

    println!("  [4] pad: cargando SIO2MAN/PADMAN de rom0...");
    let mut pad = Pad::init();
    println!("\n  Esperado: 0 corruptos.");
    println!("  START (o 20 s): triangulo. Stick lo mueve, X cambia colores.");
    let mut seguir = etapa();
    while seguir(&pad.poll()) {
        ps2_gs::wait_vsync();
    }

    let mut gs = Gs::init();
    triangle::run(&mut gs, &mut pad, etapa());
    cube::run(&mut gs, &mut pad, etapa());

    panic!(
        "FIN DE LA SUITE (panic deliberado). Heap: {} corruptos",
        corruptos
    );
}
