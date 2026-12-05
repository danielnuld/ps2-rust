/* Lado C del banco VU0 (tarea 7.3): transformar vectores por una matriz 4x4
   con la FPU (ee-gcc -O2, hard-float), la referencia de un port directo. */
#include <stdio.h>

extern void rust_main(void);

void c_transform(const float *m, const float *src, float *dst, unsigned n)
{
    for (unsigned k = 0; k < n; k++, src += 4, dst += 4)
        for (int i = 0; i < 4; i++)
            dst[i] = m[i] * src[0] + m[4 + i] * src[1] + m[8 + i] * src[2] + m[12 + i] * src[3];
}

void c_log(const char *s) { printf("%s", s); }

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
