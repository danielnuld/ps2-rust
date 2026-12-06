//! Los bancos de FPU, MMI, VU0, VU1 e IOP en un solo ELF, para la consola:
//! floats por hardware, MMI, VU0, VU1 e IOP. Cada una ocupa la pantalla
//! unos segundos; al final, el resumen. Sin mando: todo avanza solo.
//! El eco del IOP va ultimo porque reinicia el IOP.

#![no_std]

use ps2_rt::println;

const PAUSA_S: u32 = 8;

fn pausa() {
    for _ in 0..PAUSA_S * 60 {
        ps2_gs::wait_vsync();
    }
}

#[no_mangle]
pub extern "C" fn rust_main() {
    let pruebas: [(&str, fn() -> bool); 5] = [
        ("6.3/7.1 floats por hardware", float_abi::run),
        ("7.2 MMI", mmi_bench::run),
        ("7.3 VU0 macro", vu0_bench::run),
        ("7.4 VU1 microcodigo", vu1_demo::run),
        ("7.5 IOP: IRX en Rust", iop_echo::run),
    ];
    let mut res = [false; 5];
    for (i, (_, f)) in pruebas.iter().enumerate() {
        ps2_rt::debug::init_screen();
        res[i] = f();
        pausa();
    }

    ps2_rt::debug::init_screen();
    println!("\n\n  ps2-rust: bancos (6.3, 7.1-7.5) - resumen\n");
    for ((nombre, _), ok) in pruebas.iter().zip(res) {
        println!("  {:<28} {}", nombre, if ok { "OK" } else { "FALLA" });
    }
    let todo = res.iter().all(|&b| b);
    println!(
        "\n  RESULTADO: {}",
        if todo { "TODO OK" } else { "HAY FALLAS" }
    );
    #[allow(clippy::empty_loop)]
    loop {}
}
