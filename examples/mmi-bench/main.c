/* Lado C del banco MMI (tarea 7.2): la media con redondeo escalar compilada
   por ee-gcc -O2, como referencia de lo que haria un port directo del C. */
#include <stdio.h>

extern void rust_main(void);

void c_avg_round(unsigned char *d, const unsigned char *a, const unsigned char *b, unsigned n)
{
    for (unsigned i = 0; i < n; i++)
        d[i] = (a[i] + b[i] + 1) >> 1;
}

void c_log(const char *s) { printf("%s", s); }

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
