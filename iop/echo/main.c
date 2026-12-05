/* Shim del IRX: el arranque del modulo y el servidor RPC de SIF viven en C
   (las tablas de import de ps2sdk son macros de C); la logica, en Rust. */
#include "irx_imports.h"

IRX_ID("rust_echo", 1, 0);

#define ECHO_RPC_ID 0x52555354 /* "RUST" */

extern unsigned int rust_echo(unsigned char *buf, int len);

static SifRpcDataQueue_t qd;
static SifRpcServerData_t sd;
static unsigned char rpc_buf[2048] __attribute__((aligned(64)));

/* Mensaje: [u32 len | 12 bytes de relleno | len bytes]. Respuesta: el mismo
   buffer con len reemplazado por la suma y los bytes invertidos. */
static void *handler(int fno, void *buf, int size)
{
    unsigned int *hdr = buf;
    (void)fno;
    (void)size;
    hdr[0] = rust_echo((unsigned char *)buf + 16, (int)hdr[0]);
    return buf;
}

static void server(void *arg)
{
    (void)arg;
    sceSifInitRpc(0);
    sceSifSetRpcQueue(&qd, GetThreadId());
    sceSifRegisterRpc(&sd, ECHO_RPC_ID, handler, rpc_buf, NULL, NULL, &qd);
    sceSifRpcLoop(&qd);
}

int _start(int argc, char *argv[])
{
    iop_thread_t t;
    int id;
    (void)argc;
    (void)argv;

    t.attr = TH_C;
    t.option = 0;
    t.thread = server;
    t.stacksize = 0x800;
    t.priority = 40;
    id = CreateThread(&t);
    if (id <= 0)
        return MODULE_NO_RESIDENT_END;
    StartThread(id, NULL);
    printf("rust_echo: servidor RPC listo\n");
    return MODULE_RESIDENT_END;
}
