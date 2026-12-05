//! Tarea 7.5: el eco SIF. Carga `iop/echo` (IRX escrito en Rust, R3000A) en
//! el IOP, le manda 256 bytes por RPC y comprueba la respuesta: los bytes
//! invertidos y la suma FNV-1a calculada en el IOP, igual a la de la EE.

#![no_std]

extern crate alloc;

use alloc::format;
use ps2_rt::{cycles, println};

extern "C" {
    fn c_load_irx(irx: *const u8, size: i32) -> i32;
    fn c_bind() -> i32;
    fn c_call(buf: *mut u8, size: i32) -> i32;
    fn c_log(s: *const u8);
}

macro_rules! out {
    ($($a:tt)*) => {{
        let s = format!($($a)*);
        println!("{}", s);
        unsafe { c_log(format!("{}\n\0", s).as_ptr()) };
    }};
}

#[repr(C, align(64))]
struct Align64<T: ?Sized>(T);

static IRX: &Align64<[u8]> = &Align64(*include_bytes!("../../../target/ps2/echo.irx"));

const LEN: usize = 256;
static mut MSG: Align64<[u8; 16 + LEN]> = Align64([0; 16 + LEN]);

fn fnv1a(data: &[u8]) -> u32 {
    data.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

#[no_mangle]
pub extern "C" fn rust_main() {
    ps2_rt::debug::init_screen();
    out!("\n\n  ps2-rust: IOP (7.5), eco SIF con un IRX en Rust\n");
    out!("  IRX embebido: {} bytes", IRX.0.len());

    let r = unsafe { c_load_irx(IRX.0.as_ptr(), IRX.0.len() as i32) };
    out!("  cargar IRX: {}", r);
    let b = unsafe { c_bind() };
    out!("  bind RPC: {}", if b == 0 { "OK" } else { "FALLA" });
    if b != 0 {
        out!("\n  RESULTADO: FALLA (el servidor no aparecio)");
        #[allow(clippy::empty_loop)]
        loop {}
    }

    // SAFETY: MSG solo se toca desde este hilo y el DMA de SIF termina
    // antes de que c_call vuelva (llamada sincrona).
    let msg = unsafe { &mut *core::ptr::addr_of_mut!(MSG) };
    let payload: [u8; LEN] = core::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(3));
    msg.0[..4].copy_from_slice(&(LEN as u32).to_le_bytes());
    msg.0[16..].copy_from_slice(&payload);

    let t0 = cycles();
    let c = unsafe { c_call(msg.0.as_mut_ptr(), msg.0.len() as i32) };
    let dt = cycles().wrapping_sub(t0);

    let suma_iop = u32::from_le_bytes(msg.0[..4].try_into().unwrap());
    let suma_ee = fnv1a(&payload);
    let mut esperado = payload;
    esperado.reverse();
    let invertido = msg.0[16..] == esperado;

    out!("  llamada RPC: {} ({} ciclos ida y vuelta)", c, dt);
    out!("  suma IOP {:#010x}, EE {:#010x}: {}", suma_iop, suma_ee, if suma_iop == suma_ee { "OK" } else { "FALLA" });
    out!("  bytes invertidos por el IOP: {}", if invertido { "OK" } else { "FALLA" });
    let ok = c >= 0 && suma_iop == suma_ee && invertido;
    out!("\n  RESULTADO: {}", if ok { "TODO OK" } else { "FALLA" });
    #[allow(clippy::empty_loop)]
    loop {}
}
