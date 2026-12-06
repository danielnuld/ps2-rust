//! Floats por hardware. Verifica que f32/f64 cruzan el FFI
//! con ps2sdk en ambos sentidos (Rust hard-float contra ee-gcc) y mide la
//! misma cuenta en C, en Rust normal (rutinas soft de LLVM) y con `ps2-fpu`.

#![no_std]

extern crate alloc;

use core::hint::black_box;
use ps2_rt::println;

#[repr(C)]
pub struct S {
    x: f32,
    y: i32,
    z: f32,
}

extern "C" {
    fn c_abi(a: f32, b: f64, c: f32) -> f32;
    fn c_struct(s: S) -> f32;
    fn c_dbl(a: f64) -> f64;
    fn c_calls_rust() -> i32;
    fn c_bench(n: u32, x: f32) -> f32;
}

#[no_mangle]
pub extern "C" fn r_abi(a: f32, b: f64, c: f32) -> f32 {
    a * c + b as f32
}

#[no_mangle]
pub extern "C" fn r_struct(s: S) -> f32 {
    s.x + s.z + s.y as f32
}

use ps2_rt::cycles as ticks;

const N: u32 = 1_000_000;

fn rust_soft(mut n: u32, mut x: f32) -> f32 {
    while n > 0 {
        x = x * 0.5 + 1.0;
        n -= 1;
    }
    x
}

fn rust_fpu(mut n: u32, mut x: f32) -> f32 {
    use ps2_fpu::{add, mul};
    while n > 0 {
        x = add(mul(x, 0.5), 1.0);
        n -= 1;
    }
    x
}

/// Mide `f` y devuelve (resultado, ciclos por iteracion * 10).
fn bench(f: impl Fn(u32, f32) -> f32) -> (f32, u32) {
    let t0 = ticks();
    let r = f(black_box(N), black_box(3.0));
    let dt = ticks().wrapping_sub(t0);
    (r, (dt as u64 * 10 / N as u64) as u32)
}

/// A pantalla y al log de PCSX2 (printf del lado C).
#[cfg(feature = "main")]
#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    run();
    #[allow(clippy::empty_loop)]
    loop {}
}

/// Corre la prueba, la imprime y devuelve si paso.
pub fn run() -> bool {
    println!("\n\n  ps2-rust: floats por hardware (6.3 / 7.1)\n");

    let r1 = unsafe { c_abi(1.5, 2.25, 4.0) };
    let r2 = unsafe {
        c_struct(S {
            x: 1.25,
            y: 7,
            z: 2.5,
        })
    };
    let r3 = unsafe { c_dbl(3.25) };
    let r4 = unsafe { c_calls_rust() };
    let ok = [r1 == 8.25, r2 == 10.75, r3 == 7.0, r4 & 1 != 0, r4 & 2 != 0];
    let nombres = [
        "Rust->C f32,f64,f32",
        "Rust->C struct",
        "Rust->C f64",
        "C->Rust f32,f64,f32",
        "C->Rust struct",
    ];
    for (n, ok) in nombres.iter().zip(ok) {
        println!("  ABI {:<22} {}", n, if ok { "OK" } else { "FALLA" });
    }
    println!("  (valores: {} {} {} {})", r1, r2, r3, r4);

    let fpu_ok = ps2_fpu::mul(1.5, 4.0) == 6.0
        && ps2_fpu::div(1.0, 4.0) == 0.25
        && ps2_fpu::sqrt(2.25) == 1.5
        && ps2_fpu::sub(1.0, 0.25) == 0.75;
    println!(
        "  ps2-fpu add/sub/mul/div/sqrt     {}",
        if fpu_ok { "OK" } else { "FALLA" }
    );
    if !fpu_ok {
        println!(
            "    mul {} div {} sqrt {} sub {}",
            ps2_fpu::mul(1.5, 4.0),
            ps2_fpu::div(1.0, 4.0),
            ps2_fpu::sqrt(2.25),
            ps2_fpu::sub(1.0, 0.25)
        );
    }

    println!("\n  Banco: x = x*0.5 + 1, {} iteraciones (ciclos/iter)", N);
    let (rc, cc) = bench(|n, x| unsafe { c_bench(n, x) });
    let (rs, cs) = bench(rust_soft);
    let (rf, cf) = bench(rust_fpu);
    println!("  C (ee-gcc)         {:>3}.{} -> {}", cc / 10, cc % 10, rc);
    println!("  Rust f32 (a*b+c)   {:>3}.{} -> {}", cs / 10, cs % 10, rs);
    println!("  Rust ps2-fpu       {:>3}.{} -> {}", cf / 10, cf % 10, rf);

    let todo = ok.iter().all(|&b| b) && fpu_ok;
    println!(
        "\n  RESULTADO: {}",
        if todo { "TODO OK" } else { "HAY FALLAS" }
    );
    todo
}
