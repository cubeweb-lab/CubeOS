// Вариативное форматирование строк и вывод (vsnprintf, snprintf, printf, fprintf) для CubeOS libc.
// Редактировал: CubeDev

#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>

extern long write(int fd, const void *buf, size_t count);

static void emit_char(char *buf, size_t size, size_t *pos, char c) {
    if (*pos + 1 < size) {
        buf[*pos] = c;
    }
    (*pos)++;
}

static void emit_str(char *buf, size_t size, size_t *pos, const char *s) {
    if (!s) s = "(null)";
    while (*s) {
        emit_char(buf, size, pos, *s++);
    }
}

static void emit_uint(char *buf, size_t size, size_t *pos, uint64_t v, int base, int upper) {
    char tmp[32];
    int idx = 0;
    const char *digits = upper ? "0123456789ABCDEF" : "0123456789abcdef";

    if (v == 0) {
        emit_char(buf, size, pos, '0');
        return;
    }

    while (v > 0) {
        tmp[idx++] = digits[v % (uint64_t)base];
        v /= (uint64_t)base;
    }

    while (idx > 0) {
        emit_char(buf, size, pos, tmp[--idx]);
    }
}

int vsnprintf(char *buf, size_t size, const char *fmt, va_list ap) {
    size_t pos = 0;

    while (*fmt) {
        if (*fmt != '%') {
            emit_char(buf, size, &pos, *fmt++);
            continue;
        }
        fmt++;

        int is_long = 0;
        if (*fmt == 'l') {
            is_long = 1;
            fmt++;
            if (*fmt == 'l') fmt++;
        }

        switch (*fmt) {
            case 'd':
            case 'i': {
                int64_t val = is_long ? va_arg(ap, int64_t) : (int64_t)va_arg(ap, int);
                if (val < 0) {
                    emit_char(buf, size, &pos, '-');
                    val = -val;
                }
                emit_uint(buf, size, &pos, (uint64_t)val, 10, 0);
                break;
            }
            case 'u': {
                uint64_t val = is_long ? va_arg(ap, uint64_t) : (uint64_t)va_arg(ap, unsigned int);
                emit_uint(buf, size, &pos, val, 10, 0);
                break;
            }
            case 'x': {
                uint64_t val = is_long ? va_arg(ap, uint64_t) : (uint64_t)va_arg(ap, unsigned int);
                emit_uint(buf, size, &pos, val, 16, 0);
                break;
            }
            case 'X': {
                uint64_t val = is_long ? va_arg(ap, uint64_t) : (uint64_t)va_arg(ap, unsigned int);
                emit_uint(buf, size, &pos, val, 16, 1);
                break;
            }
            case 'p': {
                uint64_t val = (uint64_t)va_arg(ap, void *);
                emit_str(buf, size, &pos, "0x");
                emit_uint(buf, size, &pos, val, 16, 0);
                break;
            }
            case 's': {
                const char *s = va_arg(ap, const char *);
                emit_str(buf, size, &pos, s);
                break;
            }
            case 'c': {
                char c = (char)va_arg(ap, int);
                emit_char(buf, size, &pos, c);
                break;
            }
            case '%':
                emit_char(buf, size, &pos, '%');
                break;
            default:
                emit_char(buf, size, &pos, '%');
                emit_char(buf, size, &pos, *fmt);
                break;
        }
        if (*fmt) fmt++;
    }

    if (size > 0) {
        buf[(pos < size) ? pos : (size - 1)] = '\0';
    }
    return (int)pos;
}

int snprintf(char *buf, size_t size, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, size, fmt, ap);
    va_end(ap);
    return n;
}

int printf(const char *fmt, ...) {
    char buf[1024];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);

    size_t to_write = (n > 0) ? ((size_t)n < sizeof(buf) ? (size_t)n : sizeof(buf) - 1) : 0;
    if (to_write > 0) {
        write(1, buf, to_write);
    }
    return n;
}
