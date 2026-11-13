//! Politica de floats en la frontera FFI (design.md, Decision 3): mientras
//! Rust compile en soft-float y ps2sdk en hard-float, ningun binding puede
//! mencionar f32/f64 — ni en firmas ni en campos de struct, porque ambos
//! cruzan la frontera. Escanea los .rs generados, no confia en disciplina.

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

#[test]
fn sin_floats_en_la_frontera_ffi() {
    let bindings = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("crates")
        .join("ps2sdk-sys")
        .join("src")
        .join("bindings");

    let mut ofensas = Vec::new();
    let mut escaneados = 0;
    for entry in fs::read_dir(&bindings).expect("faltan los bindings: corre `cargo xtask bindgen`") {
        let path = entry.unwrap().path();
        if path.extension().map_or(true, |e| e != "rs") {
            continue;
        }
        escaneados += 1;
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

    assert!(escaneados >= 6, "esperaba >= 6 modulos de bindings, hay {escaneados}");
    assert!(
        ofensas.is_empty(),
        "floats en la frontera FFI (prohibidos con soft-float, design.md Decision 3):\n{}",
        ofensas.join("\n")
    );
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
