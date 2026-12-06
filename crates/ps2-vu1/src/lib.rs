//! VU1 desde Rust: microcodigo ensamblado en tiempo de
//! compilacion (`asm`) y la carga/ejecucion minima desde la EE.
//!
//! Sin DMA: la micromemoria (0x11008000) y la memoria de datos (0x1100C000)
//! del VU1 se escriben directamente con el VU1 parado, y el arranque es un
//! `MSCAL` escrito en la FIFO del VIF1 (0x10005000, un qword con `sq`). Para
//! un renderer de verdad, lo mismo ira en un packet DMA por VIF1 (MPG,
//! UNPACK, MSCAL) con XGKICK al GIF.

#![no_std]
#![cfg_attr(target_arch = "mips64", feature(asm_experimental_arch))]

pub mod asm;

#[cfg(target_arch = "mips64")]
mod hw {
    use core::ptr::{read_volatile, write_volatile};

    const MICRO: usize = 0x1100_8000;
    const DATA: usize = 0x1100_C000;
    const VIF1_FIFO: usize = 0x1000_5000;
    const VIF1_STAT: usize = 0x1000_3C00;
    /// 16 KiB de micromemoria = 2048 instrucciones; 16 KiB de datos = 1024 qwords.
    pub const MICRO_LEN: usize = 2048;
    pub const DATA_QW: usize = 1024;

    /// VPU-STAT (vi29 de COP2), bit 8 = VBS1: VU1 ocupado.
    pub fn busy() -> bool {
        let s: u32;
        // .word = cfc2 $8, $29 (con interlock apagado).
        unsafe { core::arch::asm!(".word 0x4848E800", out("$8") s, options(nomem, nostack)) };
        s & 0x100 != 0
    }

    pub fn wait() {
        while busy() {}
    }

    pub fn load_micro(at: usize, code: &[u64]) {
        assert!(at + code.len() <= MICRO_LEN, "no cabe en la micromemoria");
        wait();
        for (i, &w) in code.iter().enumerate() {
            unsafe { write_volatile((MICRO as *mut u64).add(at + i), w) };
        }
    }

    pub fn write_data(qw: usize, words: &[u32]) {
        assert!(
            qw * 4 + words.len() <= DATA_QW * 4,
            "fuera de la memoria de datos"
        );
        wait();
        for (i, &w) in words.iter().enumerate() {
            unsafe { write_volatile((DATA as *mut u32).add(qw * 4 + i), w) };
        }
    }

    pub fn read_data(qw: usize, out: &mut [u32]) {
        assert!(
            qw * 4 + out.len() <= DATA_QW * 4,
            "fuera de la memoria de datos"
        );
        wait();
        for (i, w) in out.iter_mut().enumerate() {
            *w = unsafe { read_volatile((DATA as *const u32).add(qw * 4 + i)) };
        }
    }

    /// Arranca el microprograma en la instruccion `at` (MSCAL por el VIF1).
    pub fn start(at: usize) {
        #[repr(C, align(16))]
        struct Qw([u32; 4]);
        // VIFcode MSCAL (0x14) con la direccion en unidades de 8 bytes; el
        // resto, VIF NOP.
        let q = Qw([0x1400_0000 | at as u32, 0, 0, 0]);
        wait();
        unsafe {
            // .word = lq $8, 0($9) ; sq $8, 0($10)
            core::arch::asm!(
                ".word 0x79280000", ".word 0x7D480000",
                in("$9") &q, in("$10") VIF1_FIFO, out("$8") _,
                options(nostack),
            );
            // Hasta que el VIF1 consuma el qword (VIF1_STAT.FQC == 0), el VU1
            // aun no esta marcado como ocupado y un `wait()` volveria antes
            // de tiempo.
            while read_volatile(VIF1_STAT as *const u32) >> 24 & 0x1F != 0 {}
        }
    }
}

#[cfg(target_arch = "mips64")]
pub use hw::*;
