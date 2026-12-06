//! Todo el `unsafe` del crate vive aqui: MMIO de los registros privilegiados
//! del GS, el DMAC canal 2 (GIF) y los busy-waits.
//!
//! Invariantes:
//! - Las direcciones son las del mapa fisico de la EE; escribirlas es
//!   correcto por construccion del hardware, no hay aliasing con memoria.
//! - `gif_send` hace `FlushCache(0)` antes del kick: la cache de datos de
//!   la EE no es coherente con el DMA, y la coherencia es responsabilidad
//!   de este modulo, jamas del llamante (spec gs-rendering).
//! - Los busy-waits llevan el cuerpo engordado por encima de 6
//!   instrucciones: compilamos como mips3 generico, sin el workaround de la
//!   errata de bucles cortos del R5900. Un `while`
//!   ajustado aqui podria colgarse en consola real y verse bien en PCSX2.

use crate::gif::Qword;
use ps2sdk_sys::kernel::FlushCache;

// Registros privilegiados del GS.
const GS_PMODE: *mut u64 = 0x1200_0000 as *mut u64;
const GS_DISPFB2: *mut u64 = 0x1200_0090 as *mut u64;
const GS_DISPLAY2: *mut u64 = 0x1200_00A0 as *mut u64;
const GS_BGCOLOR: *mut u64 = 0x1200_00E0 as *mut u64;
const GS_CSR: *mut u64 = 0x1200_1000 as *mut u64;

// DMAC de la EE: canal 2 (GIF) y control global.
const D_CTRL: *mut u32 = 0x1000_E000 as *mut u32;
const D2_CHCR: *mut u32 = 0x1000_A000 as *mut u32;
const D2_MADR: *mut u32 = 0x1000_A010 as *mut u32;
const D2_QWC: *mut u32 = 0x1000_A020 as *mut u32;

const CSR_VSINT: u64 = 1 << 3;
const CSR_RESET: u64 = 1 << 9;
const CHCR_STR: u32 = 1 << 8;

pub(crate) fn dmac_enable() {
    unsafe { D_CTRL.write_volatile(1) };
}

pub(crate) fn gs_reset() {
    unsafe { GS_CSR.write_volatile(CSR_RESET) };
}

pub(crate) fn set_pmode(v: u64) {
    unsafe { GS_PMODE.write_volatile(v) };
}

pub(crate) fn set_dispfb2(v: u64) {
    unsafe { GS_DISPFB2.write_volatile(v) };
}

pub(crate) fn set_display2(v: u64) {
    unsafe { GS_DISPLAY2.write_volatile(v) };
}

pub(crate) fn set_bgcolor(v: u64) {
    unsafe { GS_BGCOLOR.write_volatile(v) };
}

/// Espera al siguiente vsync: limpia el flag VSINT (write-to-clear) y hace
/// polling hasta que vuelva a subir. Funciona con las interrupciones del GS
/// enmascaradas: el flag del CSR latchea igual.
pub(crate) fn wait_vsync() {
    unsafe {
        GS_CSR.write_volatile(CSR_VSINT);
        // Lecturas volatile multiples por iteracion: el contador y las
        // lecturas engordan el bucle por encima del umbral de la errata
        // (con menos cuerpo compilaba a exactamente 6 instrucciones).
        // Acotado: un vsync que no llega en ~2 s es un GS mal programado,
        // y un panic en pantalla vale infinitamente mas que un cuelgue.
        let mut spins: u32 = 0;
        loop {
            let a = GS_CSR.read_volatile();
            let b = GS_CSR.read_volatile();
            if (a | b) & CSR_VSINT != 0 {
                break;
            }
            spins += 1;
            assert!(
                spins < 100_000_000,
                "vsync que nunca llega: CSR.VSINT no sube"
            );
        }
    }
}

/// Envia `qwords` qwords al GIF por el canal 2 en modo normal y espera a que
/// termine. Hace el flush de cache el mismo.
pub(crate) fn gif_send(ptr: *const Qword, qwords: usize) {
    unsafe {
        // Writeback de toda la dcache: el packet esta en memoria cacheada y
        // el DMA lee fisico. FlushCache(0) es mas ancho que SyncDCache del
        // rango exacto, pero es imposible de usar mal; afinar si algun dia
        // el perfil lo senala.
        FlushCache(0);

        // El canal debe estar parado antes de reprogramarlo.
        wait_channel_idle();
        D2_MADR.write_volatile(ptr as u32 & 0x0FFF_FFFF);
        D2_QWC.write_volatile(qwords as u32);
        // DIR=1 (de memoria al periferico), MOD=0 (normal), STR=1 (arranca).
        D2_CHCR.write_volatile(0x101);
        wait_channel_idle();
    }
}

unsafe fn wait_channel_idle() {
    // Acotado y con padding, como wait_vsync. Si el GIF deja de consumir
    // (packet malformado, GS atascado), el DMA no drena: mejor un panic
    // que diga QWC restante que una pantalla negra.
    let mut spins: u32 = 0;
    loop {
        let a = D2_CHCR.read_volatile();
        let b = D2_CHCR.read_volatile();
        if (a | b) & CHCR_STR == 0 {
            break;
        }
        spins += 1;
        if spins >= 100_000_000 {
            let qwc = D2_QWC.read_volatile();
            panic!("DMA del GIF atascado: el GS no consume (QWC restante = {qwc})");
        }
    }
}
