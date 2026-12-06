//! Build de un comando: `cargo xtask build <dir-del-paquete> [--strip]`.
//!
//! Dos mitades: la staticlib de Rust se compila en el host (nightly +
//! build-std, target ee.json), y el ELF se enlaza con ee-gcc dentro del
//! contenedor ps2dev/ps2dev — es el unico sitio donde viven ps2sdk y el
//! linkfile de la EE.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const IMAGE: &str = "ps2dev/ps2dev:latest";

type Result<T> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("build") => cmd_build(&args[1..]),
        Some("strip") => cmd_strip(&args[1..]),
        Some("bindgen") => cmd_bindgen(),
        Some("fixup") => cmd_fixup(&args[1..]),
        _ => {
            eprintln!("uso: cargo xtask build <dir-del-paquete> [--strip]");
            eprintln!("     cargo xtask strip <dir-del-paquete>");
            eprintln!("     cargo xtask bindgen");
            eprintln!("     cargo xtask fixup <elf>");
            eprintln!();
            eprintln!("ejemplo: cargo xtask build examples/hello");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn repo_root() -> PathBuf {
    // xtask/ cuelga de la raiz del workspace.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sin directorio padre")
        .to_path_buf()
}

struct Package {
    /// Nombre del paquete segun Cargo.toml.
    name: String,
    /// Nombre de la staticlib (guiones -> guiones bajos).
    lib: String,
    /// Ruta del paquete relativa a la raiz, con barras de POSIX.
    rel: String,
    /// Librerias de ps2sdk contra las que enlazar ([package.metadata.ps2] libs).
    libs: Vec<String>,
    /// Modulo del IOP (IRX) en vez de ELF de la EE ([package.metadata.ps2] iop).
    iop: bool,
    /// IRX propios que este ELF embebe; se construyen antes ([...] irx).
    irx: Vec<String>,
    /// Fuentes C relativas al paquete ([...] c); por defecto el shim main.c.
    c: Vec<String>,
}

fn load_package(root: &Path, arg: &str) -> Result<Package> {
    let rel = arg.trim_end_matches(['/', '\\']).replace('\\', "/");
    let manifest = root.join(&rel).join("Cargo.toml");
    let text = fs::read_to_string(&manifest)
        .map_err(|e| format!("no puedo leer {}: {e}", manifest.display()))?;
    let doc: toml::Value =
        toml::from_str(&text).map_err(|e| format!("{} invalido: {e}", manifest.display()))?;

    let name = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("{} no tiene [package].name", manifest.display()))?
        .to_string();

    let meta = doc
        .get("package")
        .and_then(|p| p.get("metadata"))
        .and_then(|m| m.get("ps2"));
    let strings = |key: &str| -> Vec<String> {
        meta.and_then(|p| p.get(key))
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let libs = strings("libs");
    let irx = strings("irx");
    let mut c = strings("c");
    if c.is_empty() {
        c.push("main.c".into());
    }
    let iop = meta
        .and_then(|p| p.get("iop"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let lib = name.replace('-', "_");
    Ok(Package {
        name,
        lib,
        rel,
        libs,
        iop,
        irx,
        c,
    })
}

fn cmd_build(args: &[String]) -> Result<()> {
    let dir = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .ok_or("falta el directorio del paquete (p. ej. examples/hello)")?;
    let do_strip = args.iter().any(|a| a == "--strip");

    let root = repo_root();
    let pkg = load_package(&root, dir)?;

    if pkg.iop {
        return build_irx(&root, &pkg);
    }
    for dep in &pkg.irx {
        build_irx(&root, &load_package(&root, dep)?)?;
    }

    // Mitad 1: la staticlib, en el host.
    cargo_staticlib(&root, &pkg, "ee.json", "core,alloc")?;

    // Mitad 2: shim C + enlazado, con el toolchain de ps2dev (WSL o Docker).
    fs::create_dir_all(root.join("target").join("ps2")).map_err(|e| e.to_string())?;

    println!("[2/2] enlazando {}.elf con ee-gcc", pkg.name);
    let extra_libs: String = pkg.libs.iter().map(|l| format!(" -l{l}")).collect();
    let mut script = String::from("set -e\n");
    let mut objs = String::new();
    for (i, c) in pkg.c.iter().enumerate() {
        let obj = format!("$SRC/target/ps2/{}_{i}.o", pkg.name);
        script += &format!(
            "mips64r5900el-ps2-elf-gcc -D_EE -G0 -O2 -Wall \
               -I\"$PS2SDK/ee/include\" -I\"$PS2SDK/common/include\" \
               -c $SRC/{rel}/{c} -o {obj}\n",
            rel = pkg.rel,
        );
        objs += &format!(" {obj}");
    }
    script += &format!(
        "mips64r5900el-ps2-elf-gcc -T\"$PS2SDK/ee/startup/linkfile\" -O2 \
           -o $SRC/target/ps2/{name}.elf{objs} \
           -L\"$PS2SDK/ee/lib\" -Wl,-zmax-page-size=128 \
           -L$SRC/target/ee/release -l{lib}{extra_libs}\n",
        name = pkg.name,
        lib = pkg.lib,
    );
    toolchain_sh(&root, &script)?;
    let elf = root
        .join("target")
        .join("ps2")
        .join(format!("{}.elf", pkg.name));
    let n = r5900_fpu_fixup(&elf)?;
    if n > 0 {
        println!("[r5900] {n} comparaciones de FPU unordered reescritas a ordenadas");
    }
    println!("=> target/ps2/{}.elf", pkg.name);

    if do_strip {
        strip_elf(&root, &pkg.name)?;
    }
    Ok(())
}

/// `cargo rustc --crate-type staticlib` del paquete para el target dado.
fn cargo_staticlib(root: &Path, pkg: &Package, target: &str, std: &str) -> Result<()> {
    println!(
        "[rust] cargo rustc -p {} (target {target}, build-std={std})",
        pkg.name
    );
    let status = Command::new("cargo")
        .current_dir(root)
        // `rustc --crate-type staticlib`: los paquetes que otros reusan (triangle,
        // cube) son rlib en su Cargo.toml; un crate-type mixto apagaria el LTO.
        .args([
            "rustc",
            "--release",
            "--package",
            &pkg.name,
            "--crate-type",
            "staticlib",
            "--target",
        ])
        .arg(root.join(target))
        .arg(format!("-Zbuild-std={std}"))
        .arg("-Zjson-target-spec")
        .status()
        .map_err(|e| format!("no puedo lanzar cargo: {e}"))?;
    if !status.success() {
        return Err("la compilacion de Rust fallo".into());
    }
    Ok(())
}

/// Modulo del IOP: staticlib de Rust (target iop.json, R3000A) + shim C con
/// las tablas de import de ps2sdk (imports.lst), enlazado reubicable con
/// iop-gcc y convertido a IRX con iopfixup. Mismos flags que
/// ps2sdk/samples/Makefile.iopglobal. Salida: target/ps2/<nombre>.irx.
fn build_irx(root: &Path, pkg: &Package) -> Result<()> {
    cargo_staticlib(root, pkg, "iop.json", "core")?;
    fs::create_dir_all(root.join("target").join("ps2")).map_err(|e| e.to_string())?;
    println!("[irx] enlazando {}.irx con iop-gcc + iopfixup", pkg.name);
    let script = format!(
        "set -e
         O=$SRC/target/ps2/irx-{name}; mkdir -p $O
         CF=\"-D_IOP -fno-builtin -G0 -Os -Wall -msoft-float -mno-explicit-relocs            -I$PS2SDK/iop/include -I$PS2SDK/common/include -I$SRC/{rel}\"
         {{ echo '#include \"irx_imports.h\"'; cat $SRC/{rel}/imports.lst; }} > $O/imports.c
         mipsel-none-elf-gcc $CF -fno-toplevel-reorder -c $O/imports.c -o $O/imports.o
         mipsel-none-elf-gcc $CF -c $SRC/{rel}/main.c -o $O/main.o
         mipsel-none-elf-gcc -T$PS2SDK/iop/startup/linkfile -Os -o $O/{name}.elf            $O/imports.o $O/main.o -L$SRC/target/iop/release -l{lib} -nostdlib -dc -r
         mipsel-none-elf-strip --strip-unneeded --remove-section=.pdr --remove-section=.comment            --remove-section=.mdebug.abi32 --remove-section=.gnu.attributes -o $O/{name}.s.elf $O/{name}.elf
         iopfixup --rb --irx1 --allow-zero-text -o $SRC/target/ps2/{name}.irx $O/{name}.s.elf
         ls -l $SRC/target/ps2/{name}.irx
",
        rel = pkg.rel,
        name = pkg.name,
        lib = pkg.lib,
    );
    toolchain_sh(root, &script)?;
    println!("=> target/ps2/{}.irx", pkg.name);
    Ok(())
}

/// LLVM 23 con `cpu: r5900` emite comparaciones de FPU que el R5900 no
/// tiene (`c.un.s`, `c.ult.s`, `c.ule.s`...: excepcion de instruccion
/// reservada en consola; PCSX2 las acepta y da resultados erroneos). Su FPU
/// solo implementa C.F, C.EQ, C.LT y C.LE, y no tiene NaN: "unordered" es
/// siempre falso, asi que cada variante U equivale exactamente a la ordenada
/// (c.ult -> c.lt, c.ule -> c.le, c.ueq -> c.eq, c.un -> c.f), y las
/// variantes con excepcion (0x38..0x3F) a las mismas. Se reescriben en el ELF
/// enlazado y despues se exige que no quede ninguna instruccion de COP1 fuera
/// del repertorio del R5900. Devuelve cuantas se reescribieron.
fn r5900_fpu_fixup(elf: &Path) -> Result<usize> {
    let mut img = fs::read(elf).map_err(|e| format!("{}: {e}", elf.display()))?;
    let (n, malas) = fixup_cop1(&mut img)?;
    if !malas.is_empty() {
        return Err(format!(
            "{}: instrucciones de FPU que el R5900 no tiene: {}",
            elf.display(),
            malas
                .iter()
                .map(|(a, w)| format!("{a:#x}: {w:#010x}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if n > 0 {
        fs::write(elf, &img).map_err(|e| e.to_string())?;
    }
    Ok(n)
}

/// `cargo xtask fixup <elf>`: el mismo arreglo de FPU sobre un ELF ya
/// enlazado fuera de xtask (ruta relativa al directorio actual).
fn cmd_fixup(args: &[String]) -> Result<()> {
    let elf = Path::new(args.first().ok_or("falta la ruta del ELF")?);
    match r5900_fpu_fixup(elf)? {
        0 => println!("[r5900] {}: sin cambios", elf.display()),
        n => println!("[r5900] {n} comparaciones de FPU unordered reescritas a ordenadas"),
    }
    Ok(())
}

/// Repertorio COP1 del R5900 en formato S (funct), segun el manual de la EE.
const R5900_COP1_S: &[u32] = &[
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x16, 0x18, 0x19, 0x1A, 0x1C, 0x1D, 0x1E, 0x1F,
    0x24, 0x28, 0x29, 0x30, 0x32, 0x34, 0x36,
];

/// Recorre las secciones ejecutables de un ELF32 little-endian. Devuelve
/// (reescritas, [(direccion, palabra)] que siguen sin ser del R5900).
fn fixup_cop1(img: &mut [u8]) -> Result<(usize, Vec<(u32, u32)>)> {
    let rd32 = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let rd16 = |b: &[u8], o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) as usize;
    if img.len() < 52 || &img[..4] != b"ELF" || img[4] != 1 || img[5] != 1 {
        return Err("no es un ELF32 little-endian".into());
    }
    let (shoff, shentsize, shnum) = (rd32(img, 0x20) as usize, rd16(img, 0x2E), rd16(img, 0x30));
    let mut n = 0;
    let mut malas = Vec::new();
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let (ty, flags, addr) = (rd32(img, sh + 4), rd32(img, sh + 8), rd32(img, sh + 12));
        let (off, size) = (rd32(img, sh + 16) as usize, rd32(img, sh + 20) as usize);
        // SHT_PROGBITS con SHF_EXECINSTR.
        if ty != 1 || flags & 0x4 == 0 {
            continue;
        }
        for o in (off..off + size - size % 4).step_by(4) {
            let mut w = rd32(img, o);
            if w >> 26 != 0x11 {
                continue;
            }
            let (fmt, funct) = (w >> 21 & 0x1F, w & 0x3F);
            match fmt {
                // Formato S: compara (fd=0) 0x30..0x3F no soportadas -> ordenada.
                0x10 if funct >= 0x30 && !R5900_COP1_S.contains(&funct) && w >> 6 & 0x1F == 0 => {
                    w = w & !0x3F | (funct & 0x37 & !1);
                    img[o..o + 4].copy_from_slice(&w.to_le_bytes());
                    n += 1;
                }
                0x10 if !R5900_COP1_S.contains(&funct) => malas.push((addr + (o - off) as u32, w)),
                // Formato W: solo CVT.S.W.
                0x14 if funct != 0x20 => malas.push((addr + (o - off) as u32, w)),
                // D, L: el R5900 no tiene doble precision.
                0x11 | 0x15 => malas.push((addr + (o - off) as u32, w)),
                _ => {}
            }
        }
    }
    Ok((n, malas))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ELF32 minimo con una seccion .text ejecutable que contiene `words`.
    fn elf(words: &[u32]) -> Vec<u8> {
        let mut b = vec![0u8; 52];
        b[..6].copy_from_slice(b"ELF");
        let text_off = b.len();
        for w in words {
            b.extend_from_slice(&w.to_le_bytes());
        }
        let shoff = b.len();
        b[0x20..0x24].copy_from_slice(&(shoff as u32).to_le_bytes());
        b[0x2E..0x30].copy_from_slice(&40u16.to_le_bytes());
        b[0x30..0x32].copy_from_slice(&1u16.to_le_bytes());
        let mut sh = [0u8; 40];
        sh[4..8].copy_from_slice(&1u32.to_le_bytes()); // PROGBITS
        sh[8..12].copy_from_slice(&6u32.to_le_bytes()); // ALLOC|EXEC
        sh[12..16].copy_from_slice(&0x100000u32.to_le_bytes());
        sh[16..20].copy_from_slice(&(text_off as u32).to_le_bytes());
        sh[20..24].copy_from_slice(&(words.len() as u32 * 4).to_le_bytes());
        b.extend_from_slice(&sh);
        b
    }

    #[test]
    fn reescribe_unordered_y_rechaza_lo_demas() {
        // c.ult.s $f1,$f2 (visto en <&f32 as Debug>::fmt), c.ule.s, c.un.s,
        // c.lt.s (ya valida), add.s (valida) y un addiu (no COP1).
        let mut img = elf(&[
            0x46020835, 0x46020837, 0x46020831, 0x46020834, 0x46020800, 0x24050001,
        ]);
        let (n, malas) = fixup_cop1(&mut img).unwrap();
        assert_eq!(n, 3);
        assert!(malas.is_empty());
        let w = |i: usize| u32::from_le_bytes(img[52 + i * 4..56 + i * 4].try_into().unwrap());
        assert_eq!(w(0), 0x46020834); // c.lt.s
        assert_eq!(w(1), 0x46020836); // c.le.s
        assert_eq!(w(2), 0x46020830); // c.f.s
        assert_eq!(w(3), 0x46020834);

        // trunc.w.s (0x0D) y add.d no existen en el R5900.
        let mut img = elf(&[0x4600000D, 0x46200000]);
        let (_, malas) = fixup_cop1(&mut img).unwrap();
        assert_eq!(malas.len(), 2);
    }

    #[test]
    fn fixup_reescribe_el_fichero() {
        let p = env::temp_dir().join(format!("xtask-fixup-{}.elf", std::process::id()));
        fs::write(&p, elf(&[0x46020835])).unwrap(); // c.ult.s
        cmd_fixup(&[p.to_string_lossy().into_owned()]).unwrap();
        let img = fs::read(&p).unwrap();
        fs::remove_file(&p).unwrap();
        assert_eq!(&img[52..56], &0x46020834u32.to_le_bytes()); // c.lt.s
    }
}

fn cmd_strip(args: &[String]) -> Result<()> {
    let dir = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .ok_or("falta el directorio del paquete (p. ej. examples/hello)")?;
    let root = repo_root();
    let pkg = load_package(&root, dir)?;
    let elf = root
        .join("target")
        .join("ps2")
        .join(format!("{}.elf", pkg.name));
    if !elf.exists() {
        return Err(format!(
            "no existe {} — ejecuta antes `cargo xtask build {}`",
            elf.display(),
            pkg.rel
        ));
    }
    strip_elf(&root, &pkg.name)
}

fn strip_elf(root: &Path, name: &str) -> Result<()> {
    let script = format!(
        "set -e\n\
         mips64r5900el-ps2-elf-strip --strip-all \
           -o $SRC/target/ps2/{name}_stripped.elf $SRC/target/ps2/{name}.elf\n\
         mips64r5900el-ps2-elf-size $SRC/target/ps2/{name}_stripped.elf\n\
         ls -l $SRC/target/ps2/{name}.elf $SRC/target/ps2/{name}_stripped.elf\n"
    );
    toolchain_sh(root, &script)?;
    println!("=> target/ps2/{name}_stripped.elf");
    Ok(())
}

/// Modulos de ps2sdk-sys: (nombre, args extra de bindgen). Cada nombre tiene
/// su wrapper en crates/ps2sdk-sys/wrappers/<nombre>.h. El orden es fijo para
/// que la regeneracion sea reproducible.
const BG_MODULES: &[(&str, &[&str])] = &[
    ("kernel", &["--allowlist-file", ".*/kernel\\.h"]),
    ("debug", &["--allowlist-function", "(init_scr|scr_.*)"]),
    (
        "dma",
        &[
            "--allowlist-function",
            "dma_.*",
            "--allowlist-var",
            "DMA_.*",
        ],
    ),
    (
        "pad",
        &["--allowlist-function", "pad.*", "--allowlist-var", "PAD_.*"],
    ),
    // Ojo: los nombres reales de sifrpc son sceSif*; los Sif* de loadfile.h
    // son funciones, pero SifInitRpc & cia son macros sobre sceSif*.
    (
        "sif",
        &[
            "--allowlist-function",
            "(Sif|sceSif).*",
            "--allowlist-var",
            "SIF_.*",
        ],
    ),
    (
        "libc",
        &[
            "--allowlist-function",
            "(malloc|calloc|realloc|free|memalign)",
        ],
    ),
];

fn cmd_bindgen() -> Result<()> {
    let root = repo_root();
    check_docker()?;

    // clang debe medir los tipos como la EE: mips64el con ABI N32 (punteros
    // de 32, long de 32, long long de 64). Un target de 32 bits reventaria
    // con el u128 de tamtypes.h (mode(TI)).
    // Los headers builtin de clang (stddef.h & cia) no se resuelven desde el
    // symlink de libclang en /usr/lib: se descubren y se pasan con -isystem.
    let clang = "-target mips64el-linux-gnuabin32 -D_EE \
                 -isystem \"$CLANG_INC\" \
                 -I\"$PS2SDK/ee/include\" -I\"$PS2SDK/common/include\" \
                 -I/usr/local/ps2dev/ee/mips64r5900el-ps2-elf/include";

    let mut script = String::from(
        "set -e\n\
         apk add --no-cache rust-bindgen clang-libclang clang-headers >/dev/null 2>&1\n\
         CLANG_INC=$(ls -d /usr/lib/llvm*/lib/clang/*/include | head -n1)\n\
         cd $SRC/crates/ps2sdk-sys\n\
         mkdir -p src/bindings\n\
         bindgen --version > src/bindings/VERSION\n",
    );
    for (name, extra) in BG_MODULES {
        let extras: String = extra.iter().map(|a| format!(" '{a}'")).collect();
        script += &format!(
            "echo \"  bindgen {name}\"\n\
             bindgen wrappers/{name}.h --use-core --no-layout-tests{extras} \
             -o src/bindings/{name}.rs -- {clang}\n",
        );
    }
    docker_sh(&root, &script)?;

    // El contenedor no trae rustfmt; se formatea en el host para que los
    // diffs de regeneracion sean legibles.
    let bindings = root.join("crates/ps2sdk-sys/src/bindings");
    let mut fmt = Command::new("rustfmt");
    fmt.arg("--edition").arg("2021");
    for (name, _) in BG_MODULES {
        fmt.arg(bindings.join(format!("{name}.rs")));
    }
    let status = fmt
        .status()
        .map_err(|e| format!("no puedo lanzar rustfmt: {e}"))?;
    if !status.success() {
        return Err("rustfmt fallo sobre los bindings generados".into());
    }

    println!("=> crates/ps2sdk-sys/src/bindings/ (bindgen del contenedor, ver VERSION)");
    Ok(())
}

fn check_docker() -> Result<()> {
    let ok = Command::new("docker")
        .args(["info", "--format", "{{.ServerVersion}}"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err("el daemon de Docker no responde — arranca Docker Desktop y reintenta".into())
    }
}

fn docker_sh(root: &Path, script: &str) -> Result<()> {
    // Barras de POSIX en el mount: Docker Desktop acepta C:/... sin conversion.
    let mount = format!("{}:/src", root.display().to_string().replace('\\', "/"));
    let script = format!("SRC=/src\n{script}");
    let status = Command::new("docker")
        // Inofensivo aqui (no hay shell MSYS entre medias), pero deja el
        // comando a prueba de copy-paste hacia Git Bash.
        .env("MSYS_NO_PATHCONV", "1")
        .args([
            "run", "--rm", "-v", &mount, "-w", "/src", IMAGE, "sh", "-c", &script,
        ])
        .status()
        .map_err(|e| format!("no puedo lanzar docker: {e}"))?;
    if !status.success() {
        return Err("el paso en el contenedor fallo".into());
    }
    Ok(())
}

/// ps2dev de WSL (Windows). Docker Desktop no monta unidades que no sean C:,
/// asi que en Windows se prefiere WSL si tiene el toolchain instalado.
const WSL_PS2DEV: &str = "/usr/local/ps2dev";

fn use_wsl() -> bool {
    match env::var("PS2_RUNNER").as_deref() {
        Ok("docker") => false,
        Ok("wsl") => true,
        _ => {
            cfg!(windows)
                && Command::new("wsl")
                    .args(["-e", "test", "-d", WSL_PS2DEV])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
        }
    }
}

/// Corre un script de sh con `$SRC` = raiz del repo y ee-gcc en el PATH.
/// `PS2_RUNNER=docker|wsl` fuerza uno; si no, WSL cuando existe.
fn toolchain_sh(root: &Path, script: &str) -> Result<()> {
    if !use_wsl() {
        check_docker()?;
        return docker_sh(root, script);
    }
    let src = wsl_path(root)?;
    let full = format!(
        "set -e\nexport PS2DEV={WSL_PS2DEV} PS2SDK={WSL_PS2DEV}/ps2sdk \
         PATH={WSL_PS2DEV}/ee/bin:{WSL_PS2DEV}/iop/bin:{WSL_PS2DEV}/ps2sdk/bin:$PATH SRC='{src}'\n{script}"
    );
    let status = Command::new("wsl")
        .args(["-e", "bash", "-c", &full])
        .status()
        .map_err(|e| format!("no puedo lanzar wsl: {e}"))?;
    if !status.success() {
        return Err("el paso en WSL fallo".into());
    }
    Ok(())
}

/// D:\a\b -> /mnt/d/a/b
fn wsl_path(p: &Path) -> Result<String> {
    let s = p.display().to_string().replace('\\', "/");
    let (drive, rest) = s
        .split_once(":/")
        .ok_or_else(|| format!("ruta no convertible a WSL: {s}"))?;
    Ok(format!("/mnt/{}/{rest}", drive.to_ascii_lowercase()))
}
