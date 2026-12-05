//! Politica de floats (design.md, Decision 3): el target de Rust debe
//! coincidir en ABI de floats con ps2sdk, y el demo del cubo sigue siendo
//! punto fijo por especificacion.

use std::fs;
use std::path::Path;

fn has_word(s: &str, w: &str) -> bool {
    s.match_indices(w).any(|(i, _)| {
        let before = s[..i]
            .chars()
            .next_back()
            .map_or(true, |c| !c.is_alphanumeric() && c != '_');
        let after = s[i + w.len()..]
            .chars()
            .next()
            .map_or(true, |c| !c.is_alphanumeric() && c != '_');
        before && after
    })
}

/// Desde la tarea 6.3 Rust compila hard-float, single-float, N32: la misma
/// ABI que ee-gcc (verificado en `examples/float-abi`), asi que los floats
/// pueden cruzar el FFI. Si alguien vuelve a poner `+soft-float`, un `f32`
/// cruzando la frontera se corromperia en silencio: este test lo impide.
#[test]
fn target_hard_float_como_ps2sdk() {
    let spec = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("ee.json"),
    )
    .unwrap();
    assert!(
        !spec.contains("soft-float"),
        "ee.json con soft-float: la ABI de floats dejaria de coincidir con ps2sdk (design.md, Decision 3)"
    );
    assert!(spec.contains("\"llvm-abiname\": \"n32\""), "ee.json debe usar N32, como ee-gcc");
}

/// El crate del demo tampoco contiene floats (spec demo-cube): toda la
/// matematica es Q16.16.
#[test]
fn sin_floats_en_demo_cube() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("demo")
        .join("cube")
        .join("src");

    let mut ofensas = Vec::new();
    for entry in fs::read_dir(&src).expect("falta demo/cube/src") {
        let path = entry.unwrap().path();
        if path.extension().map_or(true, |e| e != "rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if has_word(code, "f32") || has_word(code, "f64") {
                ofensas.push(format!(
                    "{}:{}: {}",
                    path.file_name().unwrap().to_string_lossy(),
                    n + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        ofensas.is_empty(),
        "floats en demo/cube (la matematica del demo es punto fijo):\n{}",
        ofensas.join("\n")
    );
}
