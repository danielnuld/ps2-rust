/* Shim: el crt0 de ps2sdk llama a main(), y main() cede el control a Rust. */
#include <stdio.h>

extern void rust_main(void);

void c_log(const char *s) { printf("%s", s); }

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
