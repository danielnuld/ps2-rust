/* Lado C de la prueba de floats (tarea 6.3 / 7.1): funciones con f32/f64 en
   la firma, compiladas por ee-gcc (hard-float, single-float, N32), que Rust
   llama, y una que llama a Rust en sentido contrario. Mas el banco en C. */
#include <stdio.h>

extern void rust_main(void);

struct S { float x; int y; float z; };

float  c_abi(float a, double b, float c) { return a * c + (float)b; }
float  c_struct(struct S s) { return s.x + s.z + (float)s.y; }
double c_dbl(double a) { return a * 2.0 + 0.5; }

extern float r_abi(float a, double b, float c);
extern float r_struct(struct S s);
int c_calls_rust(void)
{
    struct S s = { 1.25f, 7, 2.5f };
    return (r_abi(1.5f, 2.25, 4.0f) == 8.25f) + 2 * (r_struct(s) == 10.75f);
}

float c_bench(unsigned n, float x)
{
    while (n--)
        x = x * 0.5f + 1.0f;
    return x;
}

void c_log(const char *s) { printf("%s", s); }

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
