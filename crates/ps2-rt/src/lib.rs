//! Runtime minimo para la EE.
//!
//! Enlazar este crate (basta `use ps2_rt as _;`) aporta:
//! - un `#[panic_handler]` que pinta mensaje y ubicacion en pantalla,
//!   funcione o no el video en ese momento;
//! - un `#[global_allocator]` sobre el heap que el crt0 de ps2sdk ya dejo
//!   montado, con lo que `alloc` (Box, Vec, String) funciona;
//! - `init_screen`/`print`/`println!` sobre libdebug y stdout (PCSX2 lo
//!   vuelca a su log);
//! - la aritmetica `f32` en la FPU del R5900 (`hw_float`), y `cycles()`.

#![no_std]
#![cfg_attr(target_arch = "mips64", feature(asm_experimental_arch))]

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::{c_char, c_void};
use core::fmt::{self, Write};
use core::panic::PanicInfo;

// El target de la EE lleva max-atomic-width: 0 porque el R5900 no tiene
// ll/sc. Si esto compila con atomicos disponibles, alguien toco ee.json.
#[cfg(all(target_arch = "mips64", target_has_atomic = "ptr"))]
compile_error!("el target de la EE no debe tener atomicos: revisa max-atomic-width en ee.json");

pub mod debug {
    use super::*;
    use ps2sdk_sys::debug::{init_scr, scr_printf};

    /// Inicializa (o reinicia) la pantalla de texto de libdebug.
    pub fn init_screen() {
        unsafe { init_scr() };
    }

    extern "C" {
        fn printf(fmt: *const c_char, ...) -> core::ffi::c_int;
    }

    pub(crate) struct Screen;

    impl fmt::Write for Screen {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            // scr_printf necesita NUL final; se trocea en un buffer fijo.
            // Un NUL interior truncaria el trozo: aceptable en un sink de debug.
            for chunk in s.as_bytes().chunks(127) {
                let mut buf = [0u8; 128];
                buf[..chunk.len()].copy_from_slice(chunk);
                unsafe {
                    scr_printf(c"%s".as_ptr(), buf.as_ptr() as *const c_char);
                    // Y a stdout: en PCSX2 sale en el log del emulador (emulog.txt).
                    printf(c"%s".as_ptr(), buf.as_ptr() as *const c_char);
                }
            }
            Ok(())
        }
    }

    pub fn print(args: fmt::Arguments) {
        let _ = Screen.write_fmt(args);
    }
}

/// Como el `println!` de std, sobre la pantalla de libdebug.
#[macro_export]
macro_rules! println {
    () => { $crate::debug::print(core::format_args!("\n")) };
    ($($arg:tt)*) => {{
        $crate::debug::print(core::format_args!($($arg)*));
        $crate::debug::print(core::format_args!("\n"));
    }};
}

/// Contador de ciclos de COP0 (Count, a la frecuencia de la CPU: 294.912 MHz).
/// Da la vuelta cada ~14.5 s: restar con `wrapping_sub`.
#[cfg(target_arch = "mips64")]
pub fn cycles() -> u32 {
    let c: u32;
    // .word 0x0000040F = sync.p (el ensamblador de LLVM no lo conoce).
    unsafe {
        core::arch::asm!("mfc0 $8, $9", ".word 0x0000040F", out("$8") c, options(nomem, nostack))
    };
    c
}

/// Aritmetica `f32` de todo el programa en la FPU del R5900.
///
/// LLVM no emite `add.s`/`mul.s` para esta CPU (su FPU no es IEEE: sin NaN,
/// infinitos ni denormales, redondeo hacia cero) y llama a `__addsf3` & cia.,
/// que `compiler_builtins` define *debiles* y por software (~300 ciclos).
/// Estas definiciones fuertes las sustituyen al enlazar: cada `a * b` de
/// Rust pasa a ser una llamada corta a `mul.s`, con la misma semantica que
/// el C de ps2sdk compilado con ee-gcc. Para bucles calientes, `ps2_fpu`
/// emite la instruccion en linea, sin la llamada. Con la feature `ieee-f32`
/// se vuelve a las rutinas IEEE.
#[cfg(all(target_arch = "mips64", not(feature = "ieee-f32")))]
mod hw_float {
    #[no_mangle]
    extern "C" fn __addsf3(a: f32, b: f32) -> f32 {
        ps2_fpu::add(a, b)
    }
    #[no_mangle]
    extern "C" fn __subsf3(a: f32, b: f32) -> f32 {
        ps2_fpu::sub(a, b)
    }
    #[no_mangle]
    extern "C" fn __mulsf3(a: f32, b: f32) -> f32 {
        ps2_fpu::mul(a, b)
    }
    #[no_mangle]
    extern "C" fn __divsf3(a: f32, b: f32) -> f32 {
        ps2_fpu::div(a, b)
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Reiniciar la pantalla incondicionalmente: garantiza que el panic se ve
    // aunque llegue antes de inicializar video (o con el GS en otro modo).
    debug::init_screen();
    let mut scr = debug::Screen;
    let _ = write!(scr, "\n\n  PANIC: {}\n", info.message());
    if let Some(loc) = info.location() {
        let _ = write!(scr, "  en {}:{}:{}\n", loc.file(), loc.line(), loc.column());
    }
    // Branch incondicional: no le afecta la errata de bucles cortos.
    loop {}
}

// Heap: el que crt0/newlib ya inicializaron. memalign respeta cualquier
// alineacion en potencia de dos y su puntero es free()-able en newlib.
use ps2sdk_sys::libc::{free, memalign};

struct Ps2SdkAlloc;

unsafe impl GlobalAlloc for Ps2SdkAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // size_t es c_uint en N32; mismo ancho que usize (32), tipo distinto.
        memalign(layout.align() as _, layout.size() as _) as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        free(ptr as *mut c_void)
    }
}

#[global_allocator]
static ALLOC: Ps2SdkAlloc = Ps2SdkAlloc;
