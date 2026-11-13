/* Shim minimo: el crt0 de ps2sdk llama a main(), y main() cede el control a Rust.
   Existe solo para no tener que reimplementar el arranque de la EE en Rust
   (design.md, Decision 2). */
extern void rust_main(void);

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
