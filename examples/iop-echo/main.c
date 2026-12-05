/* Lado EE del eco SIF (tarea 7.5): reiniciar el IOP, cargar el IRX desde
   memoria y llamarlo por RPC. Fontaneria de ps2sdk en C; la prueba, en Rust. */
#include <kernel.h>
#include <loadfile.h>
#include <sbv_patches.h>
#include <sifrpc.h>
#include <stdio.h>
#include <iopcontrol.h>

#define ECHO_RPC_ID 0x52555354 /* "RUST" */

extern void rust_main(void);

static SifRpcClientData_t cd __attribute__((aligned(64)));

void c_log(const char *s) { printf("%s", s); }

int c_load_irx(void *irx, int size)
{
    int ret = 0;
    sceSifInitRpc(0);
    while (!SifIopReset(NULL, 0)) {}
    while (!SifIopSync()) {}
    sceSifInitRpc(0);
    sbv_patch_enable_lmb();
    sbv_patch_disable_prefix_check();
    int id = SifExecModuleBuffer(irx, size, 0, NULL, &ret);
    return id < 0 ? id : ret;
}

int c_bind(void)
{
    for (int i = 0; i < 1000; i++) {
        if (sceSifBindRpc(&cd, ECHO_RPC_ID, 0) < 0)
            return -1;
        if (cd.server != NULL)
            return 0;
        nopdelay();
    }
    return -2;
}

int c_call(void *buf, int size)
{
    return sceSifCallRpc(&cd, 0, 0, buf, size, buf, size, NULL, NULL);
}

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
    rust_main();
    return 0;
}
