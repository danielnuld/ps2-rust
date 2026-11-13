//! Punto fijo Q16.16. Ni un float en todo el crate: las coordenadas del GS
//! son 12.4 nativo, el hardware ya vive en punto fijo.

use crate::sin_table::SIN_Q;

pub type Fx = i32; // Q16.16

pub const ONE: Fx = 1 << 16;

/// Multiplicacion Q16.16 (por i64 para no perder los bits altos).
pub fn mul(a: Fx, b: Fx) -> Fx {
    ((a as i64 * b as i64) >> 16) as Fx
}

/// Seno con la vuelta completa en 1024 unidades de angulo, Q16.16.
/// Cuarto de onda tabulado + simetrias.
pub fn sin(a: i32) -> Fx {
    let a = (a & 1023) as usize;
    match a >> 8 {
        0 => SIN_Q[a],
        1 => SIN_Q[512 - a],
        2 => -SIN_Q[a - 512],
        _ => -SIN_Q[1024 - a],
    }
}

pub fn cos(a: i32) -> Fx {
    sin(a + 256)
}

#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: Fx,
    pub y: Fx,
    pub z: Fx,
}

impl Vec3 {
    pub const fn new(x: Fx, y: Fx, z: Fx) -> Self {
        Vec3 { x, y, z }
    }

    /// Rotacion alrededor de Y y luego X (angulos en unidades de 1024/vuelta).
    pub fn rotate(self, ay: i32, ax: i32) -> Vec3 {
        let (sy, cy) = (sin(ay), cos(ay));
        let (sx, cx) = (sin(ax), cos(ax));
        let x1 = mul(self.x, cy) + mul(self.z, sy);
        let z1 = mul(self.z, cy) - mul(self.x, sy);
        let y2 = mul(self.y, cx) - mul(z1, sx);
        let z2 = mul(self.y, sx) + mul(z1, cx);
        Vec3::new(x1, y2, z2)
    }
}
