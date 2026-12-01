/* O log do core (retro_log_printf_t é variádico, estilo printf): formata
 * aqui e entrega a linha pronta para o Rust. */
#include <stdarg.h>
#include <stdio.h>

void retroplay_core_log_line(int level, const char *line);

void retroplay_core_log(int level, const char *fmt, ...) {
    char buf[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, sizeof buf, fmt, ap);
    va_end(ap);
    retroplay_core_log_line(level, buf);
}
