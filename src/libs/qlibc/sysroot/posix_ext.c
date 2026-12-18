// Расширение C sysroot для поддержки BusyBox и POSIX-утилит в CubeOS.
// Реализует стандартные потоки, строки, getopt, glob, dirent, время и системные адаптеры.
// Редактировал: CubeDev

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>
#include <errno.h>
#include <unistd.h>
#include <fcntl.h>
#include <dirent.h>
#include <fnmatch.h>
#include <glob.h>
#include <libgen.h>
#include <pwd.h>
#include <grp.h>
#include <termios.h>
#include <sys/ioctl.h>
#include <time.h>
#include <sys/time.h>
#include <sys/times.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <netdb.h>
#include <arpa/inet.h>
#include <poll.h>
#include <signal.h>
#include <sys/select.h>
#include <sys/statvfs.h>
#include <utime.h>
#include <ftw.h>
#include <dlfcn.h>
#include <iconv.h>
#include <syslog.h>
#include <langinfo.h>
#include <nl_types.h>
#include <regex.h>
#include <mqueue.h>
#include <spawn.h>
#include <aio.h>
#include <wordexp.h>
#include <monetary.h>
#include <ulimit.h>
#include <sys/ipc.h>
#include <sys/shm.h>
#include <sys/sem.h>
#include <sys/msg.h>
#include <locale.h>

/* === Стандартные потоки FILE* === */
static FILE _stdin_file  = { 0, 0, 0 };
static FILE _stdout_file = { 1, 0, 0 };
static FILE _stderr_file = { 2, 0, 0 };

FILE *stdin  = &_stdin_file;
FILE *stdout = &_stdout_file;
FILE *stderr = &_stderr_file;

int fputc(int c, FILE *stream) {
    if (!stream) { errno = EBADF; return EOF; }
    unsigned char ch = (unsigned char)c;
    if (write(stream->fd, &ch, 1) != 1) { stream->error = 1; return EOF; }
    return ch;
}

int fputs(const char *s, FILE *stream) {
    if (!stream || !s) { errno = EFAULT; return EOF; }
    size_t len = strlen(s);
    if (write(stream->fd, s, len) < 0) { stream->error = 1; return EOF; }
    return 0;
}

int fgetc(FILE *stream) {
    if (!stream) { errno = EBADF; return EOF; }
    if (stream->ungetc > 0) {
        int c = stream->ungetc - 1;
        stream->ungetc = 0;
        stream->eof = 0;
        return c;
    }
    unsigned char ch = 0;
    long n = read(stream->fd, &ch, 1);
    if (n <= 0) {
        if (n == 0) stream->eof = 1; else stream->error = 1;
        return EOF;
    }
    return ch;
}

char *fgets(char *s, int size, FILE *stream) {
    if (!s || size <= 0 || !stream) return NULL;
    int i = 0;
    while (i + 1 < size) {
        int c = fgetc(stream);
        if (c == EOF) {
            if (i == 0) return NULL;
            break;
        }
        s[i++] = (char)c;
        if (c == '\n') break;
    }
    s[i] = '\0';
    return s;
}

long getline(char **lineptr, size_t *n, FILE *stream) {
    if (!lineptr || !n || !stream) { errno = EINVAL; return -1; }
    if (!*lineptr || *n == 0) {
        *n = 128;
        *lineptr = (char *)malloc(*n);
        if (!*lineptr) return -1;
    }
    size_t pos = 0;
    for (;;) {
        int c = fgetc(stream);
        if (c == EOF) {
            if (pos == 0) return -1;
            break;
        }
        if (pos + 2 >= *n) {
            size_t next_n = (*n) * 2;
            char *nb = (char *)realloc(*lineptr, next_n);
            if (!nb) return -1;
            *lineptr = nb;
            *n = next_n;
        }
        (*lineptr)[pos++] = (char)c;
        if (c == '\n') break;
    }
    (*lineptr)[pos] = '\0';
    return (long)pos;
}

int fflush(FILE *stream) { (void)stream; return 0; }
int feof(FILE *stream) { return stream ? stream->eof : 0; }
int ferror(FILE *stream) { return stream ? stream->error : 0; }
void clearerr(FILE *stream) { if (stream) { stream->eof = 0; stream->error = 0; } }
int fileno(FILE *stream) { return stream ? stream->fd : -1; }

int vfprintf(FILE *stream, const char *fmt, va_list ap) {
    char buf[1024];
    int n = vsnprintf(buf, sizeof(buf), fmt, ap);
    if (n > 0 && stream) {
        size_t len = (size_t)n < sizeof(buf) ? (size_t)n : sizeof(buf) - 1;
        write(stream->fd, buf, len);
    }
    return n;
}

int fprintf(FILE *stream, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vfprintf(stream, fmt, ap);
    va_end(ap);
    return n;
}

int vprintf(const char *fmt, va_list ap) { return vfprintf(stdout, fmt, ap); }

int dprintf(int fd, const char *fmt, ...) {
    char buf[1024];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);
    if (n > 0) {
        size_t len = (size_t)n < sizeof(buf) ? (size_t)n : sizeof(buf) - 1;
        write(fd, buf, len);
    }
    return n;
}

int vsprintf(char *buf, const char *fmt, va_list ap) {
    return vsnprintf(buf, 65536, fmt, ap);
}

int sprintf(char *buf, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, 65536, fmt, ap);
    va_end(ap);
    return n;
}

int vasprintf(char **strp, const char *fmt, va_list ap) {
    char tmp[1024];
    int n = vsnprintf(tmp, sizeof(tmp), fmt, ap);
    if (n < 0) return -1;
    size_t len = (size_t)n < sizeof(tmp) ? (size_t)n : sizeof(tmp) - 1;
    *strp = (char *)malloc(len + 1);
    if (!*strp) return -1;
    memcpy(*strp, tmp, len);
    (*strp)[len] = '\0';
    return (int)len;
}

int asprintf(char **strp, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vasprintf(strp, fmt, ap);
    va_end(ap);
    return n;
}

int sscanf(const char *str, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vsscanf(str, fmt, ap);
    va_end(ap);
    return n;
}

void perror(const char *s) {
    if (s && *s) { fputs(s, stderr); fputs(": ", stderr); }
    fputs(strerror(errno), stderr);
    fputc('\n', stderr);
}

FILE *fdopen(int fd, const char *mode) {
    (void)mode;
    if (fd < 0) return NULL;
    FILE *f = (FILE *)malloc(sizeof(FILE));
    if (!f) return NULL;
    f->fd = fd; f->error = 0; f->eof = 0; f->ungetc = 0; f->owns_fd = 1;
    return f;
}

FILE *freopen(const char *path, const char *mode, FILE *stream) {
    if (!stream) return fopen(path, mode);
    FILE *nf = fopen(path, mode);
    if (!nf) return NULL;
    dup2(nf->fd, stream->fd);
    close(nf->fd);
    free(nf);
    stream->error = 0; stream->eof = 0;
    return stream;
}

/* === Строковые и байтовые функции === */
char *stpcpy(char *dst, const char *src) {
    while ((*dst = *src) != '\0') { dst++; src++; }
    return dst;
}

char *stpncpy(char *dst, const char *src, size_t n) {
    size_t i = 0;
    while (i < n && src[i]) { dst[i] = src[i]; i++; }
    char *ret = dst + i;
    while (i < n) { dst[i++] = '\0'; }
    return ret;
}

char *strdup(const char *s) {
    if (!s) return NULL;
    size_t len = strlen(s) + 1;
    char *p = (char *)malloc(len);
    if (p) memcpy(p, s, len);
    return p;
}

char *strndup(const char *s, size_t n) {
    if (!s) return NULL;
    size_t len = strnlen(s, n);
    char *p = (char *)malloc(len + 1);
    if (p) { memcpy(p, s, len); p[len] = '\0'; }
    return p;
}

char *strchrnul(const char *s, int c) {
    while (*s && *s != (char)c) s++;
    return (char *)s;
}

void *mempcpy(void *dst, const void *src, size_t n) {
    memcpy(dst, src, n);
    return (char *)dst + n;
}

char *strstr(const char *haystack, const char *needle) {
    if (!*needle) return (char *)haystack;
    size_t nlen = strlen(needle);
    for (; *haystack; haystack++) {
        if (*haystack == *needle && strncmp(haystack, needle, nlen) == 0) {
            return (char *)haystack;
        }
    }
    return NULL;
}

size_t strspn(const char *s, const char *accept) {
    size_t count = 0;
    while (s[count] && strchr(accept, s[count])) count++;
    return count;
}

size_t strcspn(const char *s, const char *reject) {
    size_t count = 0;
    while (s[count] && !strchr(reject, s[count])) count++;
    return count;
}

char *strpbrk(const char *s, const char *accept) {
    while (*s) {
        if (strchr(accept, *s)) return (char *)s;
        s++;
    }
    return NULL;
}

void qsort(void *base, size_t nmemb, size_t size, int (*compar)(const void *, const void *)) {
    char *arr = (char *)base;
    char tmp[256];
    if (size > sizeof(tmp) || nmemb < 2) return;
    for (size_t i = 1; i < nmemb; i++) {
        memcpy(tmp, arr + i * size, size);
        size_t j = i;
        while (j > 0 && compar(arr + (j - 1) * size, tmp) > 0) {
            memcpy(arr + j * size, arr + (j - 1) * size, size);
            j--;
        }
        memcpy(arr + j * size, tmp, size);
    }
}

void *bsearch(const void *key, const void *base, size_t nmemb, size_t size, int (*compar)(const void *, const void *)) {
    const char *arr = (const char *)base;
    size_t lo = 0, hi = nmemb;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        const void *elem = arr + mid * size;
        int cmp = compar(key, elem);
        if (cmp == 0) return (void *)elem;
        if (cmp < 0) hi = mid; else lo = mid + 1;
    }
    return NULL;
}

static unsigned int _rand_seed = 1;
void srand(unsigned int seed) { _rand_seed = seed ? seed : 1; }
int rand(void) {
    _rand_seed = _rand_seed * 1103515245 + 12345;
    return (int)((_rand_seed >> 16) & 0x7FFF);
}

/* === Переменные окружения === */
#define MAX_ENV 32
static char *_env_tbl[MAX_ENV] = { "PATH=/bin", "HOME=/home", "TERM=vt100", NULL };
char **environ = _env_tbl;
static int _env_count = 3;

char *getenv(const char *name) {
    if (!name) return NULL;
    size_t nlen = strlen(name);
    for (int i = 0; i < _env_count; i++) {
        if (strncmp(_env_tbl[i], name, nlen) == 0 && _env_tbl[i][nlen] == '=') {
            return _env_tbl[i] + nlen + 1;
        }
    }
    if (strcmp(name, "PATH") == 0) return "/bin";
    if (strcmp(name, "HOME") == 0) return "/home";
    if (strcmp(name, "TERM") == 0) return "vt100";
    return NULL;
}

int putenv(char *string) {
    if (!string) return -1;
    char *eq = strchr(string, '=');
    if (!eq) return -1;
    size_t nlen = (size_t)(eq - string);
    for (int i = 0; i < _env_count; i++) {
        if (strncmp(_env_tbl[i], string, nlen) == 0 && _env_tbl[i][nlen] == '=') {
            _env_tbl[i] = string;
            return 0;
        }
    }
    if (_env_count < MAX_ENV) {
        _env_tbl[_env_count++] = string;
        return 0;
    }
    return -1;
}

int setenv(const char *name, const char *value, int overwrite) {
    if (!name || !value) return -1;
    if (!overwrite && getenv(name)) return 0;
    size_t len = strlen(name) + strlen(value) + 2;
    char *buf = (char *)malloc(len);
    if (!buf) return -1;
    snprintf(buf, len, "%s=%s", name, value);
    return putenv(buf);
}

int unsetenv(const char *name) {
    if (!name) return -1;
    size_t nlen = strlen(name);
    for (int i = 0; i < _env_count; i++) {
        if (strncmp(_env_tbl[i], name, nlen) == 0 && _env_tbl[i][nlen] == '=') {
            _env_tbl[i] = _env_tbl[--_env_count];
            return 0;
        }
    }
    return 0;
}

int clearenv(void) { _env_count = 0; return 0; }

char *realpath(const char *path, char *resolved_path) {
    if (!path) return NULL;
    if (resolved_path) { strcpy(resolved_path, path); return resolved_path; }
    return strdup(path);
}

long double strtold(const char *nptr, char **endptr) {
    return (long double)strtod(nptr, endptr);
}

static const char _tmpchars[] = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

int mkstemp(char *tmpl) {
    if (!tmpl) { errno = EINVAL; return -1; }
    size_t n = strlen(tmpl);
    if (n < 6 || strcmp(tmpl + n - 6, "XXXXXX") != 0) { errno = EINVAL; return -1; }
    for (int attempt = 0; attempt < 128; attempt++) {
        unsigned int seed = (unsigned int)(uintptr_t)tmpl ^ (unsigned int)attempt;
        for (int i = 0; i < 6; i++) {
            seed = seed * 1103515245u + 12345u;
            tmpl[n - 6 + i] = _tmpchars[(seed >> 16) % (sizeof(_tmpchars) - 1)];
        }
        int fd = open(tmpl, O_RDWR | O_CREAT | O_EXCL, 0600);
        if (fd >= 0) return fd;
        if (errno != EEXIST) return -1;
    }
    errno = EEXIST;
    return -1;
}

char *mkdtemp(char *tmpl) {
    if (!tmpl) { errno = EINVAL; return NULL; }
    size_t n = strlen(tmpl);
    if (n < 6 || strcmp(tmpl + n - 6, "XXXXXX") != 0) { errno = EINVAL; return NULL; }
    for (int attempt = 0; attempt < 128; attempt++) {
        unsigned int seed = (unsigned int)(uintptr_t)tmpl ^ (unsigned int)(attempt * 7 + 1);
        for (int i = 0; i < 6; i++) {
            seed = seed * 1103515245u + 12345u;
            tmpl[n - 6 + i] = _tmpchars[(seed >> 16) % (sizeof(_tmpchars) - 1)];
        }
        if (mkdir(tmpl, 0700) == 0) return tmpl;
        if (errno != EEXIST) return NULL;
    }
    errno = EEXIST;
    return NULL;
}

/* Ядро запускает программу по пути; аргументы командной строки пока не передаются. */
static int _cube_command_word(const char *command, char *out, size_t cap) {
    if (!command || !out || cap == 0) { errno = EINVAL; return -1; }
    while (*command == ' ' || *command == '\t') command++;
    size_t n = 0;
    int quote = 0;
    while (*command) {
        char c = *command;
        if (!quote && (c == ' ' || c == '\t')) break;
        if (c == '\'' || c == '"') { quote = !quote; command++; continue; }
        if (n + 1 >= cap) { errno = ENAMETOOLONG; return -1; }
        out[n++] = c;
        command++;
    }
    out[n] = '\0';
    if (n == 0) { errno = ENOENT; return -1; }
    return 0;
}

static pid_t _cube_spawn_command(const char *command) {
    char path[256];
    if (_cube_command_word(command, path, sizeof(path)) != 0) return -1;
    pid_t pid = fork();
    if (pid < 0) return -1;
    if (pid == 0) {
        execv(path, NULL);
        _exit(127);
    }
    return pid;
}

int system(const char *command) {
    if (!command) return 1;
    pid_t pid = _cube_spawn_command(command);
    if (pid < 0) return -1;
    int status = 0;
    if (waitpid(pid, &status, 0) < 0) return -1;
    return status;
}

int getsubopt(char **optionp, char *const *tokens, char **valuep) {
    if (!optionp || !*optionp || !tokens) {
        if (valuep) *valuep = NULL;
        return -1;
    }
    char *p = *optionp;
    char *end = strchr(p, ',');
    char *eq = strchr(p, '=');
    size_t nlen;
    if (eq && (!end || eq < end)) {
        nlen = (size_t)(eq - p);
        if (valuep) *valuep = eq + 1;
    } else {
        nlen = end ? (size_t)(end - p) : strlen(p);
        if (valuep) *valuep = NULL;
    }
    int idx = -1;
    for (int i = 0; tokens[i]; i++) {
        if (strncmp(tokens[i], p, nlen) == 0 && tokens[i][nlen] == '\0') {
            idx = i;
            break;
        }
    }
    *optionp = end ? end + 1 : NULL;
    return idx;
}

/* === getopt, dirname, basename === */
char *optarg = NULL;
int optind = 1;
int opterr = 1;
int optopt = '?';

int getopt(int argc, char *const argv[], const char *optstring) {
    static int sp = 1;
    if (optind >= argc || !argv[optind] || argv[optind][0] != '-' || argv[optind][1] == '\0') {
        return -1;
    }
    if (strcmp(argv[optind], "--") == 0) {
        optind++;
        return -1;
    }
    int c = argv[optind][sp];
    const char *cp = strchr(optstring, c);
    if (!cp || c == ':') {
        optopt = c;
        if (argv[optind][++sp] == '\0') { optind++; sp = 1; }
        return '?';
    }
    if (cp[1] == ':') {
        if (argv[optind][sp + 1] != '\0') {
            optarg = &argv[optind][sp + 1];
            optind++;
        } else if (optind + 1 < argc) {
            optarg = argv[++optind];
            optind++;
        } else {
            optopt = c;
            optind++;
            sp = 1;
            return '?';
        }
        sp = 1;
    } else {
        if (argv[optind][++sp] == '\0') { optind++; sp = 1; }
        optarg = NULL;
    }
    return c;
}

char *dirname(char *path) {
    if (!path || !*path) return ".";
    char *slash = strrchr(path, '/');
    if (!slash) return ".";
    if (slash == path) { path[1] = '\0'; return path; }
    *slash = '\0';
    return path;
}

char *basename(char *path) {
    if (!path || !*path) return ".";
    char *slash = strrchr(path, '/');
    return slash ? (slash + 1) : path;
}

/* === Каталоги (opendir/readdir/closedir поверх SYS_GETDENTS = 11) === */
extern long __cube_getdents(int fd, void *buf, size_t len);

DIR *opendir(const char *name) {
    int fd = open(name, O_RDONLY | O_DIRECTORY);
    if (fd < 0) return NULL;
    DIR *d = (DIR *)malloc(sizeof(DIR));
    if (!d) { close(fd); return NULL; }
    d->fd = fd;
    d->pos = 0;
    d->len = 0;
    d->cookie = 0;
    return d;
}

struct dirent *readdir(DIR *dirp) {
    static struct dirent ent;
    if (!dirp) return NULL;
    if (dirp->pos >= dirp->len) {
        long n = __cube_getdents(dirp->fd, dirp->buf, sizeof(dirp->buf));
        if (n <= 0) return NULL;
        dirp->pos = 0;
        dirp->len = (size_t)n;
    }
    char *raw = dirp->buf + dirp->pos;
    ent.d_ino = *(uint64_t *)(raw + 0);
    ent.d_off = *(uint64_t *)(raw + 8);
    ent.d_reclen = *(uint16_t *)(raw + 16);
    ent.d_type = *(uint8_t *)(raw + 18);
    strncpy(ent.d_name, raw + 19, sizeof(ent.d_name) - 1);
    ent.d_name[sizeof(ent.d_name) - 1] = '\0';
    dirp->cookie = (long)ent.d_off;
    dirp->pos += ent.d_reclen;
    return &ent;
}

int closedir(DIR *dirp) {
    if (!dirp) return -1;
    int fd = dirp->fd;
    free(dirp);
    return close(fd);
}

/* === fnmatch и glob === */
static int _fn_class(const char *pat, int c, int flags, const char **next) {
    // pat указывает на символ после '['.
    int negate = 0;
    if (*pat == '!' || *pat == '^') { negate = 1; pat++; }
    int matched = 0;
    int first = 1;
    while (*pat && (*pat != ']' || first)) {
        first = 0;
        char lo = *pat;
        if (lo == '\\' && !(flags & FNM_NOESCAPE) && pat[1]) { pat++; lo = *pat; }
        pat++;
        if (*pat == '-' && pat[1] && pat[1] != ']') {
            pat++;
            char hi = *pat;
            if (hi == '\\' && !(flags & FNM_NOESCAPE) && pat[1]) { pat++; hi = *pat; }
            pat++;
            if ((unsigned char)c >= (unsigned char)lo && (unsigned char)c <= (unsigned char)hi) matched = 1;
        } else if ((unsigned char)c == (unsigned char)lo) {
            matched = 1;
        }
    }
    if (*pat == ']') pat++;
    *next = pat;
    return negate ? !matched : matched;
}

static int _fnmatch(const char *pattern, const char *string, int flags, int at_start) {
    while (*pattern) {
        if (flags & FNM_PERIOD && at_start && *string == '.' && *pattern != '.') {
            return FNM_NOMATCH;
        }
        switch (*pattern) {
        case '*': {
            while (*pattern == '*') pattern++;
            if (!*pattern) {
                if (flags & FNM_PATHNAME) return strchr(string, '/') ? FNM_NOMATCH : 0;
                return 0;
            }
            for (;;) {
                if (_fnmatch(pattern, string, flags, at_start) == 0) return 0;
                if (!*string) return FNM_NOMATCH;
                if (flags & FNM_PATHNAME && *string == '/') return FNM_NOMATCH;
                string++;
            }
        }
        case '?':
            if (!*string) return FNM_NOMATCH;
            if (flags & FNM_PATHNAME && *string == '/') return FNM_NOMATCH;
            pattern++;
            string++;
            at_start = 0;
            break;
        case '[': {
            if (!*string) return FNM_NOMATCH;
            if (flags & FNM_PATHNAME && *string == '/') return FNM_NOMATCH;
            const char *next = pattern + 1;
            if (!_fn_class(pattern + 1, (unsigned char)*string, flags, &next)) return FNM_NOMATCH;
            pattern = next;
            string++;
            at_start = 0;
            break;
        }
        case '\\':
            if (!(flags & FNM_NOESCAPE) && pattern[1]) pattern++;
            if (*pattern != *string) return FNM_NOMATCH;
            pattern++;
            string++;
            at_start = 0;
            break;
        default:
            if (*pattern != *string) return FNM_NOMATCH;
            if (flags & FNM_PATHNAME && *string == '/') at_start = 1;
            else at_start = 0;
            pattern++;
            string++;
            break;
        }
    }
    return *string ? FNM_NOMATCH : 0;
}

int fnmatch(const char *pattern, const char *string, int flags) {
    if (!pattern || !string) return FNM_NOMATCH;
    return _fnmatch(pattern, string, flags, 1);
}

struct _glob_list {
    char **items;
    size_t count;
    size_t cap;
};

static int _glob_add(struct _glob_list *l, const char *path, int mark) {
    size_t len = strlen(path);
    char *copy;
    if (mark && len > 0 && path[len - 1] != '/') {
        struct stat st;
        int is_dir = stat(path, &st) == 0 && S_ISDIR(st.st_mode);
        copy = (char *)malloc(len + (is_dir ? 2 : 1));
        if (!copy) return GLOB_NOSPACE;
        memcpy(copy, path, len);
        if (is_dir) copy[len++] = '/';
        copy[len] = '\0';
    } else {
        copy = strdup(path);
        if (!copy) return GLOB_NOSPACE;
    }
    if (l->count + 1 >= l->cap) {
        size_t next = l->cap ? l->cap * 2 : 16;
        char **items = (char **)realloc(l->items, next * sizeof(char *));
        if (!items) { free(copy); return GLOB_NOSPACE; }
        l->items = items;
        l->cap = next;
    }
    l->items[l->count++] = copy;
    return 0;
}

static void _glob_join(char *dst, size_t size, const char *prefix, const char *name) {
    if (!prefix || !*prefix) {
        snprintf(dst, size, "%s", name);
    } else if (strcmp(prefix, "/") == 0) {
        snprintf(dst, size, "/%s", name);
    } else {
        snprintf(dst, size, "%s/%s", prefix, name);
    }
}

static int _glob_walk(const char *prefix, const char *pat, int flags,
                      int (*errfunc)(const char *, int), struct _glob_list *out) {
    if (!*pat) return _glob_add(out, prefix, flags & GLOB_MARK);
    const char *slash = strchr(pat, '/');
    size_t seg_len = slash ? (size_t)(slash - pat) : strlen(pat);
    char seg[256];
    if (seg_len >= sizeof(seg)) return GLOB_NOMATCH;
    memcpy(seg, pat, seg_len);
    seg[seg_len] = '\0';
    int match_flags = (flags & GLOB_NOESCAPE) ? FNM_NOESCAPE : 0;
    int has_magic = strpbrk(seg, "*?[") != NULL;

    if (!has_magic) {
        char next[1024];
        _glob_join(next, sizeof(next), prefix, seg);
        if (slash) {
            return _glob_walk(next, slash + 1, flags, errfunc, out);
        }
        struct stat st;
        if (stat(next, &st) == 0 || (flags & GLOB_NOCHECK)) {
            return _glob_add(out, next, flags & GLOB_MARK);
        }
        return GLOB_NOMATCH;
    }

    const char *dirpath = (*prefix) ? prefix : ".";
    DIR *d = opendir(dirpath);
    if (!d) {
        if (errfunc) errfunc(dirpath, errno);
        return (flags & GLOB_ERR) ? GLOB_ABORTED : GLOB_NOMATCH;
    }
    struct dirent *ent;
    int rc = GLOB_NOMATCH;
    while ((ent = readdir(d)) != NULL) {
        if (ent->d_name[0] == '.' && seg[0] != '.') continue;
        if (_fnmatch(seg, ent->d_name, match_flags, 1) != 0) continue;
        char next[1024];
        _glob_join(next, sizeof(next), prefix, ent->d_name);
        if (slash) {
            int r = _glob_walk(next, slash + 1, flags, errfunc, out);
            if (r == GLOB_NOSPACE || (r == GLOB_ABORTED && (flags & GLOB_ERR))) { rc = r; break; }
            if (r == 0) rc = 0;
        } else {
            int r = _glob_add(out, next, flags & GLOB_MARK);
            if (r == GLOB_NOSPACE) { rc = r; break; }
            if (r == 0) rc = 0;
        }
    }
    closedir(d);
    return rc;
}

static int _glob_cmp(const void *a, const void *b) {
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}

int glob(const char *pattern, int flags, int (*errfunc)(const char *, int), glob_t *pglob) {
    if (!pattern || !pglob) return GLOB_NOSPACE;
    struct _glob_list list = { NULL, 0, 0 };
    const char *pat = pattern;
    char prefix[1024];
    prefix[0] = '\0';
    if (*pat == '/') {
        strcpy(prefix, "/");
        pat++;
        while (*pat == '/') pat++;
    }
    int rc = _glob_walk(prefix, pat, flags, errfunc, &list);
    if (rc == GLOB_NOSPACE) {
        for (size_t i = 0; i < list.count; i++) free(list.items[i]);
        free(list.items);
        return rc;
    }
    if (list.count == 0 && (flags & GLOB_NOCHECK)) {
        rc = _glob_add(&list, pattern, 0);
        if (rc != 0) { free(list.items); return rc; }
    } else if (list.count == 0) {
        free(list.items);
        return GLOB_NOMATCH;
    }

    if (!(flags & GLOB_NOSORT) && list.count > 1) {
        qsort(list.items, list.count, sizeof(char *), _glob_cmp);
    }

    size_t offs = (flags & GLOB_DOOFFS) ? pglob->gl_offs : 0;
    size_t oldc = (flags & GLOB_APPEND && pglob->gl_pathv) ? pglob->gl_pathc : 0;
    char **paths = (char **)malloc((offs + oldc + list.count + 1) * sizeof(char *));
    if (!paths) {
        for (size_t i = 0; i < list.count; i++) free(list.items[i]);
        free(list.items);
        return GLOB_NOSPACE;
    }
    size_t pos = 0;
    for (; pos < offs; pos++) paths[pos] = NULL;
    for (size_t i = 0; i < oldc; i++) paths[pos++] = pglob->gl_pathv[i];
    for (size_t i = 0; i < list.count; i++) paths[pos++] = list.items[i];
    paths[pos] = NULL;
    if (oldc) free(pglob->gl_pathv);
    free(list.items);
    pglob->gl_pathv = paths;
    pglob->gl_pathc = oldc + list.count;
    pglob->gl_offs = offs;
    return 0;
}

void globfree(glob_t *pglob) {
    if (!pglob || !pglob->gl_pathv) return;
    for (size_t i = 0; i < pglob->gl_pathc; i++) free(pglob->gl_pathv[i]);
    free(pglob->gl_pathv);
    pglob->gl_pathv = NULL;
    pglob->gl_pathc = 0;
}

/* === Адаптеры POSIX и системных вызовов === */
extern long __cube_mmap(void *addr, size_t len, int prot, int flags, int fd);
extern int __cube_munmap(void *addr, size_t len);

void *mmap(void *addr, size_t length, int prot, int flags, int fd, off_t offset) {
    (void)offset;
    long res = __cube_mmap(addr, length, prot, flags, fd);
    if (res < 0) { errno = (int)(-res); return MAP_FAILED; }
    return (void *)res;
}

int munmap(void *addr, size_t length) {
    return __cube_munmap(addr, length);
}

int gettimeofday(struct timeval *tv, struct timezone *tz) {
    (void)tz;
    if (!tv) { errno = EFAULT; return -1; }
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0) return -1;
    tv->tv_sec = ts.tv_sec;
    tv->tv_usec = ts.tv_nsec / 1000;
    return 0;
}

int settimeofday(const struct timeval *tv, const struct timezone *tz) {
    (void)tz;
    if (!tv) { errno = EFAULT; return -1; }
    if (tv->tv_usec < 0 || tv->tv_usec >= 1000000) { errno = EINVAL; return -1; }
    struct timespec ts;
    ts.tv_sec = tv->tv_sec;
    ts.tv_nsec = (long)tv->tv_usec * 1000L;
    return clock_settime(CLOCK_REALTIME, &ts);
}

clock_t times(struct tms *buf) {
    if (buf) memset(buf, 0, sizeof(*buf));
    return 0;
}

int uname(struct utsname *buf) {
    if (!buf) { errno = EFAULT; return -1; }
    strcpy(buf->sysname, "CubeOS");
    strcpy(buf->nodename, "cubeos");
    strcpy(buf->release, "1.0.0");
    strcpy(buf->version, "CubeCORE v1.0");
    strcpy(buf->machine, "x86_64");
    strcpy(buf->domainname, "local");
    return 0;
}

static struct passwd _root_pw = { "root", "x", 0, 0, "root", "/home", "/bin/sh" };
static struct group _root_gr = { "root", "x", 0, NULL };
struct passwd *getpwuid(uid_t uid) { return uid == 0 ? &_root_pw : NULL; }
struct passwd *getpwnam(const char *name) {
    return (name && strcmp(name, "root") == 0) ? &_root_pw : NULL;
}
struct group *getgrgid(gid_t gid) { return gid == 0 ? &_root_gr : NULL; }
struct group *getgrnam(const char *name) {
    return (name && strcmp(name, "root") == 0) ? &_root_gr : NULL;
}

static int _pw_fill(struct passwd *pwd, char *buf, size_t buflen, struct passwd **result) {
    if (result) *result = NULL;
    if (!pwd || !buf || !result) return EINVAL;
    const char *parts[5] = { "root", "x", "root", "/home", "/bin/sh" };
    size_t need = 0;
    for (int i = 0; i < 5; i++) need += strlen(parts[i]) + 1;
    if (buflen < need) return ERANGE;
    char *p = buf;
    char *dst[5];
    for (int i = 0; i < 5; i++) {
        size_t n = strlen(parts[i]) + 1;
        memcpy(p, parts[i], n);
        dst[i] = p;
        p += n;
    }
    pwd->pw_name = dst[0];
    pwd->pw_passwd = dst[1];
    pwd->pw_uid = 0;
    pwd->pw_gid = 0;
    pwd->pw_gecos = dst[2];
    pwd->pw_dir = dst[3];
    pwd->pw_shell = dst[4];
    *result = pwd;
    return 0;
}

int getpwuid_r(uid_t uid, struct passwd *pwd, char *buf, size_t buflen, struct passwd **result) {
    if (uid != 0) {
        if (result) *result = NULL;
        return 0;
    }
    return _pw_fill(pwd, buf, buflen, result);
}

int getpwnam_r(const char *name, struct passwd *pwd, char *buf, size_t buflen, struct passwd **result) {
    if (!name || strcmp(name, "root") != 0) {
        if (result) *result = NULL;
        return 0;
    }
    return _pw_fill(pwd, buf, buflen, result);
}

static int _pw_state = 0;
struct passwd *getpwent(void) {
    if (_pw_state) return NULL;
    _pw_state = 1;
    return &_root_pw;
}
void setpwent(void) { _pw_state = 0; }
void endpwent(void) { _pw_state = 1; }

static int _gr_fill(struct group *grp, char *buf, size_t buflen, struct group **result) {
    if (result) *result = NULL;
    if (!grp || !buf || !result) return EINVAL;
    const char *name = "root";
    const char *passwd = "x";
    size_t need = strlen(name) + 1 + strlen(passwd) + 1 + sizeof(char *);
    if (buflen < need) return ERANGE;
    char *p = buf;
    memcpy(p, name, strlen(name) + 1);
    grp->gr_name = p;
    p += strlen(name) + 1;
    memcpy(p, passwd, strlen(passwd) + 1);
    grp->gr_passwd = p;
    p += strlen(passwd) + 1;
    char **members = (char **)(void *)p;
    members[0] = NULL;
    grp->gr_mem = members;
    grp->gr_gid = 0;
    *result = grp;
    return 0;
}

int getgrgid_r(gid_t gid, struct group *grp, char *buf, size_t buflen, struct group **result) {
    if (gid != 0) {
        if (result) *result = NULL;
        return 0;
    }
    return _gr_fill(grp, buf, buflen, result);
}

int getgrnam_r(const char *name, struct group *grp, char *buf, size_t buflen, struct group **result) {
    if (!name || strcmp(name, "root") != 0) {
        if (result) *result = NULL;
        return 0;
    }
    return _gr_fill(grp, buf, buflen, result);
}

static int _gr_state = 0;
struct group *getgrent(void) {
    if (_gr_state) return NULL;
    _gr_state = 1;
    return &_root_gr;
}
void setgrent(void) { _gr_state = 0; }
void endgrent(void) { _gr_state = 1; }
int initgroups(const char *user, gid_t group) { (void)user; (void)group; return 0; }

int tcgetattr(int fd, struct termios *t) {
    (void)fd;
    if (t) { memset(t, 0, sizeof(*t)); t->c_lflag = ECHO | ICANON | ISIG; }
    return 0;
}
int tcsetattr(int fd, int opt, const struct termios *t) { (void)fd; (void)opt; (void)t; return 0; }
int tcflush(int fd, int q) { (void)fd; (void)q; return 0; }
int isatty(int fd) { return (fd >= 0 && fd <= 2) ? 1 : 0; }
int ttyname_r(int fd, char *buf, size_t buflen) {
    if (!isatty(fd) || !buf || buflen < 10) return EBADF;
    strcpy(buf, "/dev/tty0");
    return 0;
}
int ioctl(int fd, unsigned long req, ...) {
    if (fd < 0) { errno = EBADF; return -1; }
    va_list ap;
    va_start(ap, req);
    void *arg = va_arg(ap, void *);
    va_end(ap);

    switch (req) {
    case TCGETS:
        return tcgetattr(fd, (struct termios *)arg);
    case TCSETS:
    case TCSETSW:
    case TCSETSF:
        return tcsetattr(fd, TCSANOW, (const struct termios *)arg);
    case TCSBRK:
        return tcdrain(fd);
    case TCXONC:
        return tcflow(fd, arg ? (int)(long)arg : TCIOFLUSH);
    case TCFLSH:
        return tcflush(fd, arg ? (int)(long)arg : TCIOFLUSH);
    case TIOCSCTTY:
        return 0;
    case TIOCGPGRP:
        if (!arg) { errno = EFAULT; return -1; }
        *(pid_t *)arg = getpgrp();
        return 0;
    case TIOCSPGRP:
        return 0;
    case TIOCGWINSZ:
        if (!arg) { errno = EFAULT; return -1; }
        ((struct winsize *)arg)->ws_row = 25;
        ((struct winsize *)arg)->ws_col = 80;
        ((struct winsize *)arg)->ws_xpixel = 0;
        ((struct winsize *)arg)->ws_ypixel = 0;
        return 0;
    case TIOCSWINSZ:
        return 0;
    case FIONREAD:
        if (!arg) { errno = EFAULT; return -1; }
        *(int *)arg = 0;
        return 0;
    case FIONBIO:
        if (!arg) { errno = EFAULT; return -1; }
        {
            int fl = fcntl(fd, F_GETFL, 0);
            if (fl < 0) return -1;
            if (*(int *)arg) fl |= O_NONBLOCK;
            else fl &= ~O_NONBLOCK;
            return fcntl(fd, F_SETFL, fl);
        }
    case TIOCNOTTY:
        return 0;
    default:
        errno = ENOTTY;
        return -1;
    }
}

long sysconf(int name) {
    if (name == _SC_CLK_TCK) return 100;
    if (name == _SC_PAGESIZE) return 4096;
    return -1;
}

static uint32_t _umask_val = 0022;
uint32_t umask(uint32_t mask) { uint32_t old = _umask_val; _umask_val = mask & 0777; return old; }
int chmod(const char *p, uint32_t m) { (void)p; (void)m; return 0; }
int chown(const char *p, unsigned int o, unsigned int g) { (void)p; (void)o; (void)g; return 0; }
int mknod(const char *p, uint32_t m, uint64_t d) {
    (void)d;
    if (!p) { errno = EFAULT; return -1; }
    if (S_ISDIR(m)) return mkdir(p, m & 07777);
    int fd = open(p, O_WRONLY | O_CREAT | O_EXCL, m & 07777);
    if (fd < 0) return -1;
    return close(fd);
}
int mkfifo(const char *p, uint32_t m) {
    return mknod(p, S_IFIFO | (m & 07777), 0);
}
int link(const char *o, const char *n) {
    if (!o || !n) { errno = EFAULT; return -1; }
    struct stat st;
    if (lstat(o, &st) != 0) return -1;
    /* Жёсткие ссылки в ФС ядра не поддерживаются; используем символическую. */
    return symlink(o, n);
}
int utimes(const char *f, const struct timeval t[2]) { (void)f; (void)t; return 0; }
int rmdir(const char *p) { return unlink(p); }
int access(const char *p, int m) { (void)m; struct stat st; return stat(p, &st); }
int chroot(const char *p) { (void)p; errno = EPERM; return -1; }
unsigned int getuid(void) { return 0; }
unsigned int geteuid(void) { return 0; }
unsigned int getgid(void) { return 0; }
unsigned int getegid(void) { return 0; }
int setuid(unsigned int u) { (void)u; return 0; }
int seteuid(unsigned int u) { (void)u; return 0; }
int setgid(unsigned int g) { (void)g; return 0; }
int setegid(unsigned int g) { (void)g; return 0; }
int getgroups(int s, unsigned int l[]) { (void)s; (void)l; return 0; }
unsigned int alarm(unsigned int s) { (void)s; return 0; }

int execve(const char *path, char *const argv[], char *const envp[]) {
    (void)argv; (void)envp;
    return execv(path, argv);
}
int execvp(const char *file, char *const argv[]) {
    if (!file) { errno = EFAULT; return -1; }
    if (strchr(file, '/')) return execv(file, argv);
    char full[256];
    snprintf(full, sizeof(full), "/bin/%s", file);
    return execv(full, argv);
}
pid_t wait(int *wstatus) { return waitpid(-1, wstatus, 0); }
int tcsetpgrp(int fd, int pgrp) { (void)fd; (void)pgrp; return 0; }
int tcgetpgrp(int fd) { (void)fd; return getpid(); }
int getpgrp(void) { return getpid(); }
int setpgid(int pid, int pgid) { (void)pid; (void)pgid; return 0; }
int setsid(void) { return getpid(); }
int raise(int sig) { return kill(getpid(), sig); }
int sigsuspend(const sigset_t *mask) { (void)mask; errno = EINTR; return -1; }
int sigaction(int signum, const struct sigaction *act, struct sigaction *oldact) {
    uintptr_t h = act ? (uintptr_t)act->sa_handler : 0;
    long old = (long)signal(signum, (sighandler_t)h);
    if (old < 0) return -1;
    if (oldact) { oldact->sa_handler = (sighandler_t)old; oldact->sa_mask = 0; oldact->sa_flags = 0; }
    return 0;
}

int getrlimit(int res, struct rlimit *r) {
    (void)res; if (r) { r->rlim_cur = RLIM_INFINITY; r->rlim_max = RLIM_INFINITY; } return 0;
}
int setrlimit(int res, const struct rlimit *r) { (void)res; (void)r; return 0; }
int statfs(const char *p, struct statfs *b) {
    (void)p; if (b) { memset(b, 0, sizeof(*b)); b->f_bsize = 4096; } return 0;
}
int prctl(int opt, unsigned long a2, unsigned long a3, unsigned long a4, unsigned long a5) {
    (void)opt; (void)a2; (void)a3; (void)a4; (void)a5; return 0;
}


/* === Дополнительный stdio === */
int getc(FILE *stream) { return fgetc(stream); }
int putc(int c, FILE *stream) { return fputc(c, stream); }

int ungetc(int c, FILE *stream) {
    if (!stream || c == EOF) return EOF;
    stream->ungetc = (c & 0xFF) + 1;
    stream->eof = 0;
    return c & 0xFF;
}

void setbuf(FILE *stream, char *buf) { (void)stream; (void)buf; }

int setvbuf(FILE *stream, char *buf, int mode, size_t size) {
    (void)stream; (void)buf; (void)mode; (void)size;
    return 0;
}

int vdprintf(int fd, const char *fmt, va_list ap) {
    char buf[1024];
    int n = vsnprintf(buf, sizeof(buf), fmt, ap);
    if (n > 0) {
        size_t len = (size_t)n < sizeof(buf) ? (size_t)n : sizeof(buf) - 1;
        write(fd, buf, len);
    }
    return n;
}

int fseeko(FILE *stream, off_t offset, int whence) { return fseek(stream, (long)offset, whence); }
off_t ftello(FILE *stream) { return (off_t)ftell(stream); }
void rewind(FILE *stream) { if (stream) { fseek(stream, 0, SEEK_SET); clearerr(stream); } }

int fgetpos(FILE *stream, long *pos) {
    if (!stream || !pos) { errno = EINVAL; return -1; }
    long p = ftell(stream);
    if (p < 0) return -1;
    *pos = p;
    return 0;
}

int fsetpos(FILE *stream, const long *pos) {
    if (!stream || !pos) { errno = EINVAL; return -1; }
    return fseek(stream, *pos, SEEK_SET);
}

ssize_t getdelim(char **lineptr, size_t *n, int delim, FILE *stream) {
    if (!lineptr || !n || !stream) { errno = EINVAL; return -1; }
    if (!*lineptr || *n == 0) {
        *n = 128;
        *lineptr = (char *)malloc(*n);
        if (!*lineptr) return -1;
    }
    size_t pos = 0;
    for (;;) {
        int c = fgetc(stream);
        if (c == EOF) {
            if (pos == 0) return -1;
            break;
        }
        if (pos + 2 >= *n) {
            size_t next = *n * 2;
            char *nb = (char *)realloc(*lineptr, next);
            if (!nb) return -1;
            *lineptr = nb;
            *n = next;
        }
        (*lineptr)[pos++] = (char)c;
        if (c == delim) break;
    }
    (*lineptr)[pos] = '\0';
    return (ssize_t)pos;
}

int getw(FILE *stream) {
    int w;
    if (!stream || fread(&w, sizeof(w), 1, stream) != 1) return EOF;
    return w;
}

int putw(int w, FILE *stream) {
    if (!stream || fwrite(&w, sizeof(w), 1, stream) != 1) return EOF;
    return 0;
}

FILE *tmpfile(void) {
    char tmpl[] = "/tmp/tmpXXXXXX";
    int fd = mkstemp(tmpl);
    if (fd < 0) return NULL;
    unlink(tmpl);
    FILE *f = fdopen(fd, "w+");
    if (!f) close(fd);
    return f;
}

char *tmpnam(char *s) {
    static char buf[L_tmpnam];
    static unsigned int counter = 0;
    unsigned int seed = (unsigned int)(uintptr_t)buf ^ (counter++ * 2654435761u);
    for (int i = 0; i < 6; i++) {
        seed = seed * 1103515245u + 12345u;
        buf[i] = _tmpchars[(seed >> 16) % (sizeof(_tmpchars) - 1)];
    }
    snprintf(buf + 6, sizeof(buf) - 6, ".tmp");
    buf[L_tmpnam - 1] = '\0';
    if (s) { strcpy(s, buf); return s; }
    return buf;
}

/* popen/pclose: канал + дочерний процесс, запускающий команду по пути. */
#define POPEN_SLOTS 16
static FILE *_popen_file[POPEN_SLOTS];
static pid_t _popen_pid[POPEN_SLOTS];

FILE *popen(const char *command, const char *type) {
    if (!command || !type || (type[0] != 'r' && type[0] != 'w')) {
        errno = EINVAL;
        return NULL;
    }
    int slot = -1;
    for (int i = 0; i < POPEN_SLOTS; i++) {
        if (!_popen_file[i]) { slot = i; break; }
    }
    if (slot < 0) { errno = EMFILE; return NULL; }

    int fds[2];
    if (pipe(fds) != 0) return NULL;
    pid_t pid = fork();
    if (pid < 0) {
        close(fds[0]); close(fds[1]);
        return NULL;
    }
    if (pid == 0) {
        if (type[0] == 'r') {
            dup2(fds[1], 1);
        } else {
            dup2(fds[0], 0);
        }
        close(fds[0]);
        close(fds[1]);
        char path[256];
        if (_cube_command_word(command, path, sizeof(path)) == 0) {
            execv(path, NULL);
        }
        _exit(127);
    }
    int fd = (type[0] == 'r') ? fds[0] : fds[1];
    close((type[0] == 'r') ? fds[1] : fds[0]);
    FILE *f = fdopen(fd, type);
    if (!f) {
        close(fd);
        return NULL;
    }
    _popen_file[slot] = f;
    _popen_pid[slot] = pid;
    return f;
}

int pclose(FILE *stream) {
    if (!stream) { errno = EINVAL; return -1; }
    for (int i = 0; i < POPEN_SLOTS; i++) {
        if (_popen_file[i] == stream) {
            pid_t pid = _popen_pid[i];
            _popen_file[i] = NULL;
            _popen_pid[i] = 0;
            fclose(stream);
            int status = 0;
            if (waitpid(pid, &status, 0) < 0) return -1;
            return status;
        }
    }
    errno = ECHILD;
    return -1;
}

void flockfile(FILE *stream) { (void)stream; }
int ftrylockfile(FILE *stream) { (void)stream; return 0; }
void funlockfile(FILE *stream) { (void)stream; }

/* === scanf-семейство === */
#define SCAN_STORE_SIGNED(v) do { \
    switch (len) { \
    case 1: *va_arg(ap, signed char *) = (signed char)(v); break; \
    case 2: *va_arg(ap, short *) = (short)(v); break; \
    case 3: *va_arg(ap, long *) = (long)(v); break; \
    case 4: *va_arg(ap, long long *) = (long long)(v); break; \
    case 6: *va_arg(ap, size_t *) = (size_t)(v); break; \
    case 7: *va_arg(ap, int64_t *) = (int64_t)(v); break; \
    case 8: *va_arg(ap, ptrdiff_t *) = (ptrdiff_t)(v); break; \
    default: *va_arg(ap, int *) = (int)(v); break; \
    } \
} while (0)

#define SCAN_STORE_UNSIGNED(v) do { \
    switch (len) { \
    case 1: *va_arg(ap, unsigned char *) = (unsigned char)(v); break; \
    case 2: *va_arg(ap, unsigned short *) = (unsigned short)(v); break; \
    case 3: *va_arg(ap, unsigned long *) = (unsigned long)(v); break; \
    case 4: *va_arg(ap, unsigned long long *) = (unsigned long long)(v); break; \
    case 6: *va_arg(ap, size_t *) = (size_t)(v); break; \
    case 7: *va_arg(ap, uint64_t *) = (uint64_t)(v); break; \
    case 8: *va_arg(ap, ptrdiff_t *) = (ptrdiff_t)(v); break; \
    default: *va_arg(ap, unsigned int *) = (unsigned int)(v); break; \
    } \
} while (0)

static const char *_scan_skip(const char *s) {
    while (*s && isspace((unsigned char)*s)) s++;
    return s;
}

int vsscanf(const char *str, const char *fmt, va_list ap) {
    const char *s = str;
    int assigned = 0;
    while (*fmt) {
        if (isspace((unsigned char)*fmt)) {
            while (isspace((unsigned char)*fmt)) fmt++;
            s = _scan_skip(s);
            continue;
        }
        if (*fmt != '%') {
            if (*s != *fmt) break;
            s++; fmt++;
            continue;
        }
        fmt++;
        if (*fmt == '%') {
            if (*s != '%') break;
            s++; fmt++;
            continue;
        }
        int suppress = 0;
        if (*fmt == '*') { suppress = 1; fmt++; }
        int width = 0;
        while (*fmt >= '0' && *fmt <= '9') { width = width * 10 + (*fmt - '0'); fmt++; }
        int len = 0;
        if (*fmt == 'h') { if (fmt[1] == 'h') { len = 1; fmt += 2; } else { len = 2; fmt++; } }
        else if (*fmt == 'l') { if (fmt[1] == 'l') { len = 4; fmt += 2; } else { len = 3; fmt++; } }
        else if (*fmt == 'L') { len = 5; fmt++; }
        else if (*fmt == 'z') { len = 6; fmt++; }
        else if (*fmt == 'j') { len = 7; fmt++; }
        else if (*fmt == 't') { len = 8; fmt++; }
        char conv = *fmt;
        if (!conv) break;
        fmt++;

        if (conv == 'n') {
            if (!suppress) {
                int n = (int)(s - str);
                SCAN_STORE_SIGNED(n);
                assigned++;
            }
            continue;
        }
        if (conv != 'c' && conv != '[') s = _scan_skip(s);

        if (conv == 'c') {
            int n = width ? width : 1;
            if (!*s) break;
            char *dst = suppress ? NULL : va_arg(ap, char *);
            int i = 0;
            for (; i < n && *s; i++) { if (dst) dst[i] = *s; s++; }
            if (!suppress) assigned++;
            continue;
        }
        if (conv == 's') {
            int n = 0;
            int max = width ? width : 0x7FFFFFFF;
            char *dst = suppress ? NULL : va_arg(ap, char *);
            while (*s && !isspace((unsigned char)*s) && n < max) {
                if (dst) dst[n] = *s;
                n++; s++;
            }
            if (n == 0) break;
            if (dst) dst[n] = '\0';
            if (!suppress) assigned++;
            continue;
        }
        if (conv == '[') {
            int negate = 0;
            if (*fmt == '^') { negate = 1; fmt++; }
            unsigned char set[256] = { 0 };
            int first = 1;
            while (*fmt && (*fmt != ']' || first)) {
                first = 0;
                unsigned char lo = (unsigned char)*fmt;
                if (lo == '\\' && fmt[1]) { fmt++; lo = (unsigned char)*fmt; }
                fmt++;
                if (*fmt == '-' && fmt[1] && fmt[1] != ']') {
                    fmt++;
                    unsigned char hi = (unsigned char)*fmt;
                    if (hi == '\\' && fmt[1]) { fmt++; hi = (unsigned char)*fmt; }
                    fmt++;
                    for (int c = lo; c <= (int)hi; c++) set[c] = 1;
                } else {
                    set[lo] = 1;
                }
            }
            if (*fmt == ']') fmt++;
            char *dst = suppress ? NULL : va_arg(ap, char *);
            int n = 0;
            int max = width ? width : 0x7FFFFFFF;
            while (*s && n < max) {
                int ok = set[(unsigned char)*s] != 0;
                if (negate) ok = !ok;
                if (!ok) break;
                if (dst) dst[n] = *s;
                n++; s++;
            }
            if (n == 0) break;
            if (dst) dst[n] = '\0';
            if (!suppress) assigned++;
            continue;
        }

        if (conv == 'd' || conv == 'i' || conv == 'u' || conv == 'o' ||
            conv == 'x' || conv == 'X' || conv == 'p') {
            const char *end = s;
            long long sv = 0;
            unsigned long long uv = 0;
            int is_unsigned = (conv == 'u' || conv == 'o' || conv == 'x' ||
                               conv == 'X' || conv == 'p');
            if (conv == 'd') sv = strtoll(s, (char **)&end, 10);
            else if (conv == 'i') sv = strtoll(s, (char **)&end, 0);
            else if (conv == 'u') uv = strtoull(s, (char **)&end, 10);
            else if (conv == 'o') uv = strtoull(s, (char **)&end, 8);
            else if (conv == 'p') uv = strtoull(s, (char **)&end, 16);
            else uv = strtoull(s, (char **)&end, 16);
            if (end == s) break;
            if (width && end - s > width) end = s + width;
            s = end;
            if (!suppress) {
                if (conv == 'p') *va_arg(ap, void **) = (void *)(uintptr_t)uv;
                else if (is_unsigned) SCAN_STORE_UNSIGNED(uv);
                else SCAN_STORE_SIGNED(sv);
                assigned++;
            }
            continue;
        }

        if (conv == 'f' || conv == 'e' || conv == 'g' || conv == 'a' ||
            conv == 'F' || conv == 'E' || conv == 'G' || conv == 'A') {
            char *end = NULL;
            double dv = strtod(s, &end);
            if (end == s) break;
            if (width && end - s > width) end = (char *)s + width;
            s = end;
            if (!suppress) {
                if (len == 5) *va_arg(ap, long double *) = (long double)dv;
                else if (len == 3) *va_arg(ap, double *) = dv;
                else *va_arg(ap, float *) = (float)dv;
                assigned++;
            }
            continue;
        }
        break;
    }
    return assigned;
}

int vfscanf(FILE *stream, const char *fmt, va_list ap) {
    if (!stream) return EOF;
    char *buf = NULL;
    size_t cap = 0, len = 0;
    int c;
    while ((c = fgetc(stream)) != EOF) {
        if (len + 1 >= cap) {
            size_t next = cap ? cap * 2 : 256;
            char *nb = (char *)realloc(buf, next);
            if (!nb) { free(buf); return EOF; }
            buf = nb;
            cap = next;
        }
        buf[len++] = (char)c;
    }
    if (!buf) return EOF;
    buf[len] = '\0';
    int r = vsscanf(buf, fmt, ap);
    free(buf);
    return r;
}

int vscanf(const char *fmt, va_list ap) { return vfscanf(stdin, fmt, ap); }

int fscanf(FILE *stream, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vfscanf(stream, fmt, ap);
    va_end(ap);
    return n;
}

int scanf(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int n = vfscanf(stdin, fmt, ap);
    va_end(ap);
    return n;
}

/* === Дополнительный dirent === */
DIR *fdopendir(int fd) {
    if (fd < 0) { errno = EBADF; return NULL; }
    DIR *d = (DIR *)malloc(sizeof(DIR));
    if (!d) return NULL;
    d->fd = fd; d->pos = 0; d->len = 0; d->cookie = 0;
    return d;
}

int dirfd(DIR *dirp) { return dirp ? dirp->fd : -1; }

void rewinddir(DIR *dirp) {
    if (!dirp) return;
    lseek(dirp->fd, 0, SEEK_SET);
    dirp->pos = 0;
    dirp->len = 0;
    dirp->cookie = 0;
}

void seekdir(DIR *dirp, long loc) {
    if (!dirp) return;
    lseek(dirp->fd, (off_t)loc, SEEK_SET);
    dirp->pos = 0;
    dirp->len = 0;
    dirp->cookie = loc;
}

long telldir(DIR *dirp) { return dirp ? dirp->cookie : -1; }

int readdir_r(DIR *dirp, struct dirent *entry, struct dirent **result) {
    if (!dirp || !entry || !result) return EINVAL;
    struct dirent *e = readdir(dirp);
    if (!e) { *result = NULL; return 0; }
    *entry = *e;
    *result = entry;
    return 0;
}

int alphasort(const struct dirent **a, const struct dirent **b) {
    return strcoll((*a)->d_name, (*b)->d_name);
}

int scandir(const char *dirp, struct dirent ***namelist,
            int (*filter)(const struct dirent *),
            int (*compar)(const struct dirent **, const struct dirent **)) {
    if (!dirp || !namelist) { errno = EINVAL; return -1; }
    DIR *d = opendir(dirp);
    if (!d) return -1;
    size_t count = 0, cap = 16;
    struct dirent **list = (struct dirent **)malloc(cap * sizeof(struct dirent *));
    if (!list) { closedir(d); return -1; }
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (filter && !filter(e)) continue;
        struct dirent *copy = (struct dirent *)malloc(sizeof(struct dirent));
        if (!copy) {
            for (size_t i = 0; i < count; i++) free(list[i]);
            free(list);
            closedir(d);
            return -1;
        }
        *copy = *e;
        if (count + 1 >= cap) {
            size_t next = cap * 2;
            struct dirent **nl = (struct dirent **)realloc(list, next * sizeof(struct dirent *));
            if (!nl) { free(copy); for (size_t i = 0; i < count; i++) free(list[i]); free(list); closedir(d); return -1; }
            list = nl;
            cap = next;
        }
        list[count++] = copy;
    }
    closedir(d);
    if (compar) {
        for (size_t i = 1; i < count; i++) {
            struct dirent *key = list[i];
            size_t j = i;
            while (j > 0 && compar((const struct dirent **)&list[j - 1], (const struct dirent **)&key) > 0) {
                list[j] = list[j - 1];
                j--;
            }
            list[j] = key;
        }
    }
    *namelist = list;
    return (int)count;
}

/* === termios === */
speed_t cfgetospeed(const struct termios *t) { return t ? t->c_ospeed : 0; }
speed_t cfgetispeed(const struct termios *t) { return t ? t->c_ispeed : 0; }
int cfsetospeed(struct termios *t, speed_t speed) { if (t) t->c_ospeed = speed; return 0; }
int cfsetispeed(struct termios *t, speed_t speed) { if (t) t->c_ispeed = speed; return 0; }
int tcdrain(int fd) { (void)fd; return 0; }
int tcflow(int fd, int action) { (void)fd; (void)action; return 0; }
int tcsendbreak(int fd, int duration) { (void)fd; (void)duration; return 0; }

/* === statvfs, utime, rusage === */
int statvfs(const char *path, struct statvfs *buf) {
    if (!buf) { errno = EFAULT; return -1; }
    struct statfs sf;
    if (statfs(path, &sf) != 0) return -1;
    memset(buf, 0, sizeof(*buf));
    buf->f_bsize = sf.f_bsize;
    buf->f_frsize = sf.f_bsize;
    buf->f_blocks = sf.f_blocks;
    buf->f_bfree = sf.f_bfree;
    buf->f_bavail = sf.f_bavail;
    buf->f_files = sf.f_files;
    buf->f_ffree = sf.f_ffree;
    buf->f_favail = sf.f_ffree;
    buf->f_namemax = sf.f_namelen ? sf.f_namelen : 255;
    return 0;
}

int fstatvfs(int fd, struct statvfs *buf) {
    (void)fd;
    return statvfs("/", buf);
}

int utime(const char *filename, const struct utimbuf *times) {
    struct timeval tv[2];
    if (times) {
        tv[0].tv_sec = times->actime;
        tv[0].tv_usec = 0;
        tv[1].tv_sec = times->modtime;
        tv[1].tv_usec = 0;
    } else {
        struct timeval now;
        gettimeofday(&now, NULL);
        tv[0] = now;
        tv[1] = now;
    }
    return utimes(filename, tv);
}

int getrusage(int who, struct rusage *usage) {
    (void)who;
    if (usage) memset(usage, 0, sizeof(*usage));
    return 0;
}
int getpriority(int which, id_t who) { (void)which; (void)who; return 0; }
int setpriority(int which, id_t who, int prio) { (void)which; (void)who; (void)prio; return 0; }

/* select/pselect/poll реализованы в Rust (src/net.rs), символы экспортируются оттуда. */

/* === ftw/nftw === */
static int _nftw_walk(const char *path, int (*fn)(const char *, const struct stat *, int, struct FTW *),
                      int flags, int level, int base) {
    struct stat st;
    if (stat(path, &st) != 0) {
        struct FTW tw = { base, level };
        return fn(path, &st, FTW_NS, &tw);
    }
    int type = S_ISDIR(st.st_mode) ? FTW_D : (S_ISLNK(st.st_mode) ? FTW_SL : FTW_F);
    struct FTW tw = { base, level };
    if (type != FTW_D || !(flags & FTW_DEPTH)) {
        int r = fn(path, &st, type, &tw);
        if (r != 0) return r;
    }
    if (type == FTW_D) {
        DIR *d = opendir(path);
        if (!d) return fn(path, &st, FTW_DNR, &tw);
        struct dirent *e;
        int rc = 0;
        while ((e = readdir(d)) != NULL) {
            if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
            char child[1024];
            size_t n = strlen(path);
            if (n + strlen(e->d_name) + 2 >= sizeof(child)) continue;
            if (n > 0 && path[n - 1] == '/') snprintf(child, sizeof(child), "%s%s", path, e->d_name);
            else snprintf(child, sizeof(child), "%s/%s", path, e->d_name);
            rc = _nftw_walk(child, fn, flags, level + 1, (int)n + (path[n - 1] == '/' ? 0 : 1));
            if (rc != 0) break;
        }
        closedir(d);
        if (rc != 0) return rc;
        if (flags & FTW_DEPTH) {
            int r = fn(path, &st, type, &tw);
            if (r != 0) return r;
        }
    }
    return 0;
}

int nftw(const char *dirpath, int (*fn)(const char *, const struct stat *, int, struct FTW *),
         int nopenfd, int flags) {
    (void)nopenfd;
    if (!dirpath || !fn) { errno = EINVAL; return -1; }
    const char *base = strrchr(dirpath, '/');
    int b = base ? (int)(base - dirpath + 1) : 0;
    return _nftw_walk(dirpath, fn, flags, 0, b);
}

int ftw(const char *dirpath, int (*fn)(const char *, const struct stat *, int), int nopenfd) {
    if (!dirpath || !fn) { errno = EINVAL; return -1; }
    // Адаптер: nftw ожидает четырёхаргументную функцию.
    (void)nopenfd;
    struct stat st;
    if (stat(dirpath, &st) != 0) return fn(dirpath, &st, FTW_NS);
    DIR *d = opendir(dirpath);
    int root_type = S_ISDIR(st.st_mode) ? FTW_D : FTW_F;
    int r = fn(dirpath, &st, root_type);
    if (r != 0 || root_type != FTW_D || !d) { if (d) closedir(d); return r; }
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        char child[1024];
        size_t n = strlen(dirpath);
        snprintf(child, sizeof(child), "%s%s%s", dirpath, (n && dirpath[n-1] == '/') ? "" : "/", e->d_name);
        struct stat cs;
        int type = stat(child, &cs) == 0 ? (S_ISDIR(cs.st_mode) ? FTW_D : FTW_F) : FTW_NS;
        r = fn(child, &cs, type);
        if (r != 0) break;
    }
    closedir(d);
    return r;
}

/* === Дополнительные файловые операции === */
char *ttyname(int fd) {
    static char buf[32];
    if (ttyname_r(fd, buf, sizeof(buf)) != 0) return NULL;
    return buf;
}

/* === dlfcn: статический главный образ и таблица экспортируемых символов === */
static char _dl_error[128];
static int _dl_error_set;

static void *_dl_lookup(const char *symbol) {
    if (!symbol) return NULL;
    if (strcmp(symbol, "malloc") == 0) return (void *)malloc;
    if (strcmp(symbol, "free") == 0) return (void *)free;
    if (strcmp(symbol, "realloc") == 0) return (void *)realloc;
    if (strcmp(symbol, "memcpy") == 0) return (void *)memcpy;
    if (strcmp(symbol, "memmove") == 0) return (void *)memmove;
    if (strcmp(symbol, "memset") == 0) return (void *)memset;
    if (strcmp(symbol, "strlen") == 0) return (void *)strlen;
    if (strcmp(symbol, "strcmp") == 0) return (void *)strcmp;
    if (strcmp(symbol, "snprintf") == 0) return (void *)snprintf;
    if (strcmp(symbol, "printf") == 0) return (void *)printf;
    if (strcmp(symbol, "fopen") == 0) return (void *)fopen;
    if (strcmp(symbol, "fclose") == 0) return (void *)fclose;
    if (strcmp(symbol, "open") == 0) return (void *)open;
    if (strcmp(symbol, "close") == 0) return (void *)close;
    if (strcmp(symbol, "read") == 0) return (void *)read;
    if (strcmp(symbol, "write") == 0) return (void *)write;
    return NULL;
}

void *dlopen(const char *filename, int flags) {
    (void)flags;
    if (filename && access(filename, F_OK) != 0) {
        snprintf(_dl_error, sizeof(_dl_error), "%s: %s", filename, strerror(errno));
        _dl_error_set = 1;
        return NULL;
    }
    _dl_error_set = 0;
    return (void *)1; /* главный статический образ */
}

int dlclose(void *handle) {
    if (handle != (void *)1) {
        snprintf(_dl_error, sizeof(_dl_error), "invalid handle");
        _dl_error_set = 1;
        return -1;
    }
    return 0;
}

void *dlsym(void *handle, const char *symbol) {
    void *addr = (handle == (void *)1) ? _dl_lookup(symbol) : NULL;
    if (!addr) {
        snprintf(_dl_error, sizeof(_dl_error), "%s: symbol not found", symbol ? symbol : "(null)");
        _dl_error_set = 1;
    } else {
        _dl_error_set = 0;
    }
    return addr;
}

char *dlerror(void) {
    if (!_dl_error_set) return NULL;
    _dl_error_set = 0;
    return _dl_error;
}

/* === iconv: UTF-8 <-> ISO-8859-1 и сквозной режим === */
enum { ICONV_PASS = 1, ICONV_UTF8_TO_LATIN1 = 2, ICONV_LATIN1_TO_UTF8 = 3 };

static int _iconv_name_is(const char *name, const char *want) {
    while (*name && *want) {
        char a = *name, b = *want;
        if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
        if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
        if (a == '-' || a == '_') { name++; continue; }
        if (b == '-' || b == '_') { want++; continue; }
        if (a != b) return 0;
        name++; want++;
    }
    return *name == '\0' && *want == '\0';
}

iconv_t iconv_open(const char *tocode, const char *fromcode) {
    if (!tocode || !fromcode) { errno = EINVAL; return (iconv_t)-1; }
    if (_iconv_name_is(tocode, fromcode)) return (iconv_t)(uintptr_t)ICONV_PASS;
    if (_iconv_name_is(fromcode, "UTF-8") &&
        (_iconv_name_is(tocode, "ISO-8859-1") || _iconv_name_is(tocode, "LATIN1")))
        return (iconv_t)(uintptr_t)ICONV_UTF8_TO_LATIN1;
    if (_iconv_name_is(tocode, "UTF-8") &&
        (_iconv_name_is(fromcode, "ISO-8859-1") || _iconv_name_is(fromcode, "LATIN1")))
        return (iconv_t)(uintptr_t)ICONV_LATIN1_TO_UTF8;
    errno = EINVAL;
    return (iconv_t)-1;
}

size_t iconv(iconv_t cd, char **inbuf, size_t *inbytesleft,
             char **outbuf, size_t *outbytesleft) {
    if (!inbuf || !*inbuf || !outbuf || !*outbuf || !inbytesleft || !outbytesleft)
        return 0;
    int mode = (int)(uintptr_t)cd;
    size_t written = 0;
    while (*inbytesleft > 0 && *outbytesleft > 0) {
        unsigned char c = (unsigned char)**inbuf;
        if (mode == ICONV_UTF8_TO_LATIN1) {
            if (c < 0x80) {
                **outbuf = (char)c;
                (*inbuf)++; (*inbytesleft)--;
            } else if ((c & 0xE0) == 0xC0 && *inbytesleft >= 2) {
                unsigned int cp = ((c & 0x1F) << 6) | ((*inbuf)[1] & 0x3F);
                if (cp > 0xFF) { errno = EILSEQ; return (size_t)-1; }
                **outbuf = (char)cp;
                (*inbuf) += 2; (*inbytesleft) -= 2;
            } else { errno = EILSEQ; return (size_t)-1; }
            (*outbuf)++; (*outbytesleft)--; written++;
        } else if (mode == ICONV_LATIN1_TO_UTF8) {
            if (c < 0x80) {
                **outbuf = (char)c;
                (*outbuf)++; (*outbytesleft)--; written += 1;
            } else {
                if (*outbytesleft < 2) break;
                **outbuf = (char)(0xC0 | (c >> 6));
                (*outbuf)[1] = (char)(0x80 | (c & 0x3F));
                (*outbuf) += 2; (*outbytesleft) -= 2; written += 2;
            }
            (*inbuf)++; (*inbytesleft)--;
        } else {
            **outbuf = **inbuf;
            (*inbuf)++; (*inbytesleft)--;
            (*outbuf)++; (*outbytesleft)--; written++;
        }
    }
    if (*outbytesleft == 0 && *inbytesleft > 0) { errno = E2BIG; return (size_t)-1; }
    return written;
}

int iconv_close(iconv_t cd) { (void)cd; return 0; }

/* === syslog: пишем в stderr, отдельного демона логов нет === */
static const char *_syslog_ident = "program";
static int _syslog_mask = 0xFF;

void openlog(const char *ident, int option, int facility) {
    (void)option; (void)facility;
    if (ident) _syslog_ident = ident;
}
void closelog(void) {}
int setlogmask(int maskpri) {
    int old = _syslog_mask;
    if (maskpri) _syslog_mask = maskpri;
    return old;
}

void syslog(int priority, const char *format, ...) {
    static const char *names[] = { "emerg", "alert", "crit", "err", "warning", "notice", "info", "debug" };
    int level = priority & 7;
    if (!( _syslog_mask & (1 << level))) return;
    char buf[512];
    va_list ap;
    va_start(ap, format);
    vsnprintf(buf, sizeof(buf), format, ap);
    va_end(ap);
    dprintf(2, "%s: %s: %s\n", _syslog_ident, names[level], buf);
}

/* === nl_langinfo / catgets === */
char *nl_langinfo(nl_item item) {
    static char radix[] = ".";
    static char empty[] = "";
    static char codeset[] = "UTF-8";
    static char d_t_fmt[] = "%a %b %e %H:%M:%S %Y";
    static char d_fmt[] = "%m/%d/%y";
    static char t_fmt[] = "%H:%M:%S";
    static char am[] = "AM";
    static char pm[] = "PM";
    static char yes[] = "^[yY]";
    static char no[] = "^[nN]";
    static char currency[] = "$";
    switch (item) {
    case CODESET: return codeset;
    case D_T_FMT: return d_t_fmt;
    case D_FMT: return d_fmt;
    case T_FMT: return t_fmt;
    case AM_STR: return am;
    case PM_STR: return pm;
    case RADIXCHAR: return radix;
    case YESEXPR: return yes;
    case NOEXPR: return no;
    case CRNCYSTR: return currency;
    default: return empty;
    }
}

nl_catd catopen(const char *name, int oflag) { (void)name; (void)oflag; return 1; }
char *catgets(nl_catd catalog, int set_number, int message_number, const char *message) {
    (void)catalog; (void)set_number; (void)message_number;
    return (char *)message;
}
int catclose(nl_catd catalog) { (void)catalog; return 0; }

/* === SysV IPC и POSIX mqueue: таблицы в адресном пространстве процесса === */
#define IPC_SLOTS       16
#define IPC_MAX_SEMS    32
#define IPC_MSG_MAX     8192
#define IPC_QBYTES      16384
#define MQ_MSG_MAX      64
#define MQ_MSG_LIMIT    4096

key_t ftok(const char *pathname, int proj_id) {
    struct stat st;
    if (!pathname || stat(pathname, &st) != 0) return -1;
    return (key_t)(((st.st_ino & 0xFFFF) | ((proj_id & 0xFF) << 16)) & 0x7FFFFFFF);
}

static int _ipc_next_id = 1;

struct _cube_shm {
    int used;
    key_t key;
    int id;
    size_t size;
    int nattch;
    unsigned char *mem;
};
static struct _cube_shm _shm_tab[IPC_SLOTS];

static struct _cube_shm *_shm_find_id(int id) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_shm_tab[i].used && _shm_tab[i].id == id) return &_shm_tab[i];
    return NULL;
}
static struct _cube_shm *_shm_find_key(key_t key) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_shm_tab[i].used && _shm_tab[i].key == key) return &_shm_tab[i];
    return NULL;
}

int shmget(key_t key, size_t size, int shmflg) {
    struct _cube_shm *seg = (key == IPC_PRIVATE) ? NULL : _shm_find_key(key);
    if (seg) {
        if ((shmflg & IPC_CREAT) && (shmflg & IPC_EXCL)) { errno = EEXIST; return -1; }
        return seg->id;
    }
    if (key != IPC_PRIVATE && !(shmflg & IPC_CREAT)) { errno = ENOENT; return -1; }
    for (int i = 0; i < IPC_SLOTS; i++) {
        if (!_shm_tab[i].used) {
            size_t alloc = size ? size : 1;
            unsigned char *mem = (unsigned char *)calloc(1, alloc);
            if (!mem) { errno = ENOMEM; return -1; }
            _shm_tab[i].used = 1;
            _shm_tab[i].key = key;
            _shm_tab[i].id = _ipc_next_id++;
            _shm_tab[i].size = size;
            _shm_tab[i].nattch = 0;
            _shm_tab[i].mem = mem;
            return _shm_tab[i].id;
        }
    }
    errno = ENOSPC;
    return -1;
}

void *shmat(int shmid, const void *shmaddr, int shmflg) {
    (void)shmaddr; (void)shmflg;
    struct _cube_shm *seg = _shm_find_id(shmid);
    if (!seg) { errno = EINVAL; return (void *)-1; }
    seg->nattch++;
    return seg->mem;
}

int shmdt(const void *shmaddr) {
    if (!shmaddr) { errno = EINVAL; return -1; }
    for (int i = 0; i < IPC_SLOTS; i++) {
        if (_shm_tab[i].used && _shm_tab[i].mem == (const unsigned char *)shmaddr) {
            if (_shm_tab[i].nattch > 0) _shm_tab[i].nattch--;
            return 0;
        }
    }
    errno = EINVAL;
    return -1;
}

int shmctl(int shmid, int cmd, struct shmid_ds *buf) {
    struct _cube_shm *seg = _shm_find_id(shmid);
    if (!seg) { errno = EINVAL; return -1; }
    switch (cmd) {
    case IPC_STAT:
        if (!buf) { errno = EFAULT; return -1; }
        memset(buf, 0, sizeof(*buf));
        buf->shm_segsz = seg->size;
        buf->shm_nattch = (unsigned long)seg->nattch;
        buf->shm_cpid = getpid();
        buf->shm_lpid = 0;
        return 0;
    case IPC_SET:
        if (!buf) { errno = EFAULT; return -1; }
        return 0;
    case IPC_RMID:
        free(seg->mem);
        memset(seg, 0, sizeof(*seg));
        return 0;
    default:
        errno = EINVAL;
        return -1;
    }
}

struct _cube_semset {
    int used;
    key_t key;
    int id;
    int nsems;
    unsigned short val[IPC_MAX_SEMS];
};
static struct _cube_semset _sem_tab[IPC_SLOTS];

static struct _cube_semset *_sem_find_id(int id) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_sem_tab[i].used && _sem_tab[i].id == id) return &_sem_tab[i];
    return NULL;
}
static struct _cube_semset *_sem_find_key(key_t key) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_sem_tab[i].used && _sem_tab[i].key == key) return &_sem_tab[i];
    return NULL;
}

int semget(key_t key, int nsems, int semflg) {
    struct _cube_semset *set = (key == IPC_PRIVATE) ? NULL : _sem_find_key(key);
    if (set) {
        if ((semflg & IPC_CREAT) && (semflg & IPC_EXCL)) { errno = EEXIST; return -1; }
        return set->id;
    }
    if (key != IPC_PRIVATE && !(semflg & IPC_CREAT)) { errno = ENOENT; return -1; }
    if (nsems <= 0 || nsems > IPC_MAX_SEMS) { errno = EINVAL; return -1; }
    for (int i = 0; i < IPC_SLOTS; i++) {
        if (!_sem_tab[i].used) {
            memset(&_sem_tab[i], 0, sizeof(_sem_tab[i]));
            _sem_tab[i].used = 1;
            _sem_tab[i].key = key;
            _sem_tab[i].id = _ipc_next_id++;
            _sem_tab[i].nsems = nsems;
            return _sem_tab[i].id;
        }
    }
    errno = ENOSPC;
    return -1;
}

int semop(int semid, struct sembuf *sops, size_t nsops) {
    struct _cube_semset *set = _sem_find_id(semid);
    if (!set || !sops || nsops == 0 || nsops > IPC_MAX_SEMS) { errno = EINVAL; return -1; }
    for (size_t i = 0; i < nsops; i++)
        if (sops[i].sem_num >= set->nsems) { errno = EFBIG; return -1; }
    for (;;) {
        int ready = 1;
        for (size_t i = 0; i < nsops; i++) {
            struct sembuf *op = &sops[i];
            if (op->sem_op < 0 && set->val[op->sem_num] < (unsigned short)(-op->sem_op)) ready = 0;
            if (op->sem_op == 0 && set->val[op->sem_num] != 0) ready = 0;
        }
        if (ready) {
            for (size_t i = 0; i < nsops; i++) {
                struct sembuf *op = &sops[i];
                if (op->sem_op > 0) set->val[op->sem_num] += (unsigned short)op->sem_op;
                else if (op->sem_op < 0) set->val[op->sem_num] -= (unsigned short)(-op->sem_op);
            }
            return 0;
        }
        if (sops[0].sem_flg & IPC_NOWAIT) { errno = EAGAIN; return -1; }
        usleep(1000);
    }
}

int semctl(int semid, int semnum, int cmd, ...) {
    struct _cube_semset *set = _sem_find_id(semid);
    if (!set) { errno = EINVAL; return -1; }
    va_list ap;
    va_start(ap, cmd);
    int result = 0;
    if (cmd == IPC_RMID) {
        memset(set, 0, sizeof(*set));
        va_end(ap);
        return 0;
    }
    if (semnum < 0 || semnum >= set->nsems) { va_end(ap); errno = EINVAL; return -1; }
    switch (cmd) {
    case GETPID: result = 0; break;
    case GETVAL: result = set->val[semnum]; break;
    case GETNCNT: case GETZCNT: result = 0; break;
    case SETVAL: set->val[semnum] = (unsigned short)va_arg(ap, int); result = 0; break;
    case GETALL: {
        unsigned short *out = va_arg(ap, unsigned short *);
        if (!out) { result = -1; errno = EFAULT; break; }
        for (int i = 0; i < set->nsems; i++) out[i] = set->val[i];
        break;
    }
    case SETALL: {
        unsigned short *in = va_arg(ap, unsigned short *);
        if (!in) { result = -1; errno = EFAULT; break; }
        for (int i = 0; i < set->nsems; i++) set->val[i] = in[i];
        break;
    }
    default: result = -1; errno = EINVAL; break;
    }
    va_end(ap);
    return result;
}

struct _cube_msg {
    long mtype;
    size_t len;
    char *data;
    struct _cube_msg *next;
};
struct _cube_msgq {
    int used;
    key_t key;
    int id;
    unsigned long qnum;
    size_t qbytes;
    struct _cube_msg *head;
};
static struct _cube_msgq _msg_tab[IPC_SLOTS];

static struct _cube_msgq *_msg_find_id(int id) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_msg_tab[i].used && _msg_tab[i].id == id) return &_msg_tab[i];
    return NULL;
}
static struct _cube_msgq *_msg_find_key(key_t key) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_msg_tab[i].used && _msg_tab[i].key == key) return &_msg_tab[i];
    return NULL;
}
static void _msg_free(struct _cube_msgq *q) {
    struct _cube_msg *m = q->head;
    while (m) {
        struct _cube_msg *next = m->next;
        free(m->data);
        free(m);
        m = next;
    }
    memset(q, 0, sizeof(*q));
}

int msgget(key_t key, int msgflg) {
    struct _cube_msgq *q = (key == IPC_PRIVATE) ? NULL : _msg_find_key(key);
    if (q) {
        if ((msgflg & IPC_CREAT) && (msgflg & IPC_EXCL)) { errno = EEXIST; return -1; }
        return q->id;
    }
    if (key != IPC_PRIVATE && !(msgflg & IPC_CREAT)) { errno = ENOENT; return -1; }
    for (int i = 0; i < IPC_SLOTS; i++) {
        if (!_msg_tab[i].used) {
            memset(&_msg_tab[i], 0, sizeof(_msg_tab[i]));
            _msg_tab[i].used = 1;
            _msg_tab[i].key = key;
            _msg_tab[i].id = _ipc_next_id++;
            _msg_tab[i].qbytes = IPC_QBYTES;
            return _msg_tab[i].id;
        }
    }
    errno = ENOSPC;
    return -1;
}

int msgsnd(int msqid, const void *msgp, size_t msgsz, int msgflg) {
    struct _cube_msgq *q = _msg_find_id(msqid);
    if (!q || !msgp) { errno = EINVAL; return -1; }
    if (msgsz > IPC_MSG_MAX) { errno = EINVAL; return -1; }
    long mtype = *(const long *)msgp;
    if (mtype <= 0) { errno = EINVAL; return -1; }
    for (;;) {
        if ((size_t)q->qnum + msgsz <= q->qbytes) break;
        if (msgflg & IPC_NOWAIT) { errno = EAGAIN; return -1; }
        usleep(1000);
    }
    struct _cube_msg *m = (struct _cube_msg *)malloc(sizeof(*m));
    if (!m) { errno = ENOMEM; return -1; }
    m->len = msgsz;
    m->mtype = mtype;
    m->data = (char *)malloc(msgsz ? msgsz : 1);
    if (!m->data) { free(m); errno = ENOMEM; return -1; }
    memcpy(m->data, (const char *)msgp + sizeof(long), msgsz);
    m->next = NULL;
    if (!q->head) q->head = m;
    else {
        struct _cube_msg *tail = q->head;
        while (tail->next) tail = tail->next;
        tail->next = m;
    }
    q->qnum++;
    return 0;
}

ssize_t msgrcv(int msqid, void *msgp, size_t msgsz, long msgtyp, int msgflg) {
    struct _cube_msgq *q = _msg_find_id(msqid);
    if (!q || !msgp) { errno = EINVAL; return -1; }
    for (;;) {
        struct _cube_msg *found = NULL;
        struct _cube_msg *prev_found = NULL;
        if (msgtyp == 0) {
            found = q->head;
            prev_found = NULL;
        } else if (msgtyp > 0) {
            struct _cube_msg *p = NULL;
            for (struct _cube_msg *m = q->head; m; p = m, m = m->next) {
                if (m->mtype == msgtyp) { found = m; prev_found = p; break; }
            }
        } else {
            long want = -msgtyp;
            for (struct _cube_msg *m = q->head, *p = NULL; m; p = m, m = m->next) {
                if (m->mtype <= want && (!found || m->mtype < found->mtype)) {
                    found = m; prev_found = p;
                }
            }
        }
        if (found) {
            if (found->len > msgsz && !(msgflg & MSG_NOERROR)) { errno = E2BIG; return -1; }
            size_t n = found->len < msgsz ? found->len : msgsz;
            *(long *)msgp = found->mtype;
            memcpy((char *)msgp + sizeof(long), found->data, n);
            if (prev_found) prev_found->next = found->next;
            else q->head = found->next;
            free(found->data);
            free(found);
            if (q->qnum > 0) q->qnum--;
            return (ssize_t)n;
        }
        if (msgflg & IPC_NOWAIT) { errno = ENOMSG; return -1; }
        usleep(1000);
    }
}

int msgctl(int msqid, int cmd, struct msqid_ds *buf) {
    struct _cube_msgq *q = _msg_find_id(msqid);
    if (!q) { errno = EINVAL; return -1; }
    switch (cmd) {
    case IPC_STAT:
        if (!buf) { errno = EFAULT; return -1; }
        memset(buf, 0, sizeof(*buf));
        buf->msg_qnum = q->qnum;
        buf->msg_qbytes = q->qbytes;
        buf->msg_lspid = 0;
        buf->msg_lrpid = 0;
        return 0;
    case IPC_SET:
        if (!buf) { errno = EFAULT; return -1; }
        if (buf->msg_qbytes) q->qbytes = buf->msg_qbytes;
        return 0;
    case IPC_RMID:
        _msg_free(q);
        return 0;
    default:
        errno = EINVAL;
        return -1;
    }
}

struct _cube_mqmsg {
    unsigned int prio;
    size_t len;
    char *data;
    struct _cube_mqmsg *next;
};
struct _cube_mq {
    int used;
    char name[64];
    int id;
    int unlinked;
    int refs;
    long flags;
    long maxmsg;
    long msgsize;
    long curmsgs;
    struct _cube_mqmsg *head;
    int notify_set;
    struct sigevent notify;
};
static struct _cube_mq _mq_tab[IPC_SLOTS];

static struct _cube_mq *_mq_find_id(mqd_t id) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_mq_tab[i].used && _mq_tab[i].id == id) return &_mq_tab[i];
    return NULL;
}
static struct _cube_mq *_mq_find_name(const char *name) {
    for (int i = 0; i < IPC_SLOTS; i++)
        if (_mq_tab[i].used && !_mq_tab[i].unlinked && strcmp(_mq_tab[i].name, name) == 0)
            return &_mq_tab[i];
    return NULL;
}
static void _mq_clear(struct _cube_mq *q) {
    struct _cube_mqmsg *m = q->head;
    while (m) {
        struct _cube_mqmsg *next = m->next;
        free(m->data);
        free(m);
        m = next;
    }
    memset(q, 0, sizeof(*q));
}
static int _mq_name_ok(const char *name) {
    if (!name || name[0] != '/') return 0;
    size_t n = strlen(name);
    if (n < 2 || n >= sizeof(_mq_tab[0].name)) return 0;
    for (size_t i = 1; i < n; i++) if (name[i] == '/') return 0;
    return 1;
}

mqd_t mq_open(const char *name, int oflag, ...) {
    if (!_mq_name_ok(name)) { errno = EINVAL; return -1; }
    int create = (oflag & O_CREAT) != 0;
    int excl = (oflag & O_EXCL) != 0;
    long maxmsg = 10, msgsize = 1024;
    mode_t mode = 0;
    struct mq_attr *attr = NULL;
    if (create) {
        va_list ap;
        va_start(ap, oflag);
        mode = (mode_t)va_arg(ap, int);
        attr = va_arg(ap, struct mq_attr *);
        va_end(ap);
        (void)mode;
        if (attr) {
            if (attr->mq_maxmsg > 0) maxmsg = attr->mq_maxmsg;
            if (attr->mq_msgsize > 0) msgsize = attr->mq_msgsize;
        }
    }
    struct _cube_mq *q = _mq_find_name(name);
    if (q) {
        if (create && excl) { errno = EEXIST; return -1; }
        q->refs++;
        q->flags = (oflag & O_NONBLOCK) ? O_NONBLOCK : 0;
        return q->id;
    }
    if (!create) { errno = ENOENT; return -1; }
    if (maxmsg > MQ_MSG_MAX || msgsize > MQ_MSG_LIMIT) { errno = EINVAL; return -1; }
    for (int i = 0; i < IPC_SLOTS; i++) {
        if (!_mq_tab[i].used) {
            memset(&_mq_tab[i], 0, sizeof(_mq_tab[i]));
            _mq_tab[i].used = 1;
            strcpy(_mq_tab[i].name, name);
            _mq_tab[i].id = _ipc_next_id++;
            _mq_tab[i].refs = 1;
            _mq_tab[i].flags = (oflag & O_NONBLOCK) ? O_NONBLOCK : 0;
            _mq_tab[i].maxmsg = maxmsg;
            _mq_tab[i].msgsize = msgsize;
            return _mq_tab[i].id;
        }
    }
    errno = ENOSPC;
    return -1;
}

int mq_close(mqd_t mqdes) {
    struct _cube_mq *q = _mq_find_id(mqdes);
    if (!q) { errno = EBADF; return -1; }
    if (q->refs > 0) q->refs--;
    if (q->unlinked && q->refs == 0) _mq_clear(q);
    return 0;
}

int mq_unlink(const char *name) {
    if (!_mq_name_ok(name)) { errno = EINVAL; return -1; }
    struct _cube_mq *q = _mq_find_name(name);
    if (!q) { errno = ENOENT; return -1; }
    q->unlinked = 1;
    if (q->refs == 0) _mq_clear(q);
    return 0;
}

static void _mq_notify_fire(struct _cube_mq *q) {
    if (!q->notify_set) return;
    int signo = q->notify.sigev_signo;
    struct sigevent ev = q->notify;
    q->notify_set = 0;
    if (signo > 0) kill(getpid(), signo);
    else if (ev.sigev_notify == SIGEV_THREAD && ev.sigev_notify_function)
        ev.sigev_notify_function(ev.sigev_value);
}

static int _mq_insert(struct _cube_mq *q, const char *msg, size_t len, unsigned int prio) {
    struct _cube_mqmsg *m = (struct _cube_mqmsg *)malloc(sizeof(*m));
    if (!m) { errno = ENOMEM; return -1; }
    m->prio = prio;
    m->len = len;
    m->data = (char *)malloc(len ? len : 1);
    if (!m->data) { free(m); errno = ENOMEM; return -1; }
    memcpy(m->data, msg, len);
    m->next = NULL;
    struct _cube_mqmsg **pp = &q->head;
    while (*pp && (*pp)->prio >= prio) pp = &(*pp)->next;
    m->next = *pp;
    *pp = m;
    q->curmsgs++;
    if (q->curmsgs == 1) _mq_notify_fire(q);
    return 0;
}

static int _mq_send_common(struct _cube_mq *q, const char *msg, size_t len,
                           unsigned int prio, const struct timespec *abs_timeout) {
    if (!q || (!msg && len)) { errno = EINVAL; return -1; }
    if (len > (size_t)q->msgsize) { errno = EMSGSIZE; return -1; }
    while (q->curmsgs >= q->maxmsg) {
        if (!abs_timeout) {
            if (q->flags & O_NONBLOCK) { errno = EAGAIN; return -1; }
            usleep(1000);
            continue;
        }
        struct timespec now;
        if (clock_gettime(CLOCK_REALTIME, &now) != 0) return -1;
        if (now.tv_sec > abs_timeout->tv_sec ||
            (now.tv_sec == abs_timeout->tv_sec && now.tv_nsec >= abs_timeout->tv_nsec)) {
            errno = ETIMEDOUT;
            return -1;
        }
        usleep(1000);
    }
    return _mq_insert(q, msg ? msg : "", len, prio);
}

int mq_send(mqd_t mqdes, const char *msg_ptr, size_t msg_len, unsigned int msg_prio) {
    return _mq_send_common(_mq_find_id(mqdes), msg_ptr, msg_len, msg_prio, NULL);
}

int mq_timedsend(mqd_t mqdes, const char *msg_ptr, size_t msg_len,
                 unsigned int msg_prio, const struct timespec *abs_timeout) {
    return _mq_send_common(_mq_find_id(mqdes), msg_ptr, msg_len, msg_prio, abs_timeout);
}

static ssize_t _mq_receive_common(struct _cube_mq *q, char *msg, size_t len,
                                  unsigned int *prio, const struct timespec *abs_timeout) {
    if (!q || !msg) { errno = EINVAL; return -1; }
    while (q->curmsgs == 0) {
        if (!abs_timeout) {
            if (q->flags & O_NONBLOCK) { errno = EAGAIN; return -1; }
            usleep(1000);
            continue;
        }
        struct timespec now;
        if (clock_gettime(CLOCK_REALTIME, &now) != 0) return -1;
        if (now.tv_sec > abs_timeout->tv_sec ||
            (now.tv_sec == abs_timeout->tv_sec && now.tv_nsec >= abs_timeout->tv_nsec)) {
            errno = ETIMEDOUT;
            return -1;
        }
        usleep(1000);
    }
    struct _cube_mqmsg *m = q->head;
    if (!m) { errno = EAGAIN; return -1; }
    if (m->len > len) { errno = EMSGSIZE; return -1; }
    memcpy(msg, m->data, m->len);
    if (prio) *prio = m->prio;
    q->head = m->next;
    q->curmsgs--;
    ssize_t ret = (ssize_t)m->len;
    free(m->data);
    free(m);
    return ret;
}

ssize_t mq_receive(mqd_t mqdes, char *msg_ptr, size_t msg_len, unsigned int *msg_prio) {
    return _mq_receive_common(_mq_find_id(mqdes), msg_ptr, msg_len, msg_prio, NULL);
}

ssize_t mq_timedreceive(mqd_t mqdes, char *msg_ptr, size_t msg_len,
                        unsigned int *msg_prio, const struct timespec *abs_timeout) {
    return _mq_receive_common(_mq_find_id(mqdes), msg_ptr, msg_len, msg_prio, abs_timeout);
}

int mq_notify(mqd_t mqdes, const struct sigevent *notification) {
    struct _cube_mq *q = _mq_find_id(mqdes);
    if (!q) { errno = EBADF; return -1; }
    if (!notification) { q->notify_set = 0; return 0; }
    if (q->notify_set) { errno = EBUSY; return -1; }
    q->notify = *notification;
    q->notify_set = 1;
    return 0;
}

int mq_getattr(mqd_t mqdes, struct mq_attr *mqstat) {
    struct _cube_mq *q = _mq_find_id(mqdes);
    if (!q || !mqstat) { errno = EBADF; return -1; }
    mqstat->mq_flags = q->flags;
    mqstat->mq_maxmsg = q->maxmsg;
    mqstat->mq_msgsize = q->msgsize;
    mqstat->mq_curmsgs = q->curmsgs;
    return 0;
}

int mq_setattr(mqd_t mqdes, const struct mq_attr *mqstat, struct mq_attr *omqstat) {
    struct _cube_mq *q = _mq_find_id(mqdes);
    if (!q || !mqstat) { errno = EBADF; return -1; }
    if (omqstat) {
        omqstat->mq_flags = q->flags;
        omqstat->mq_maxmsg = q->maxmsg;
        omqstat->mq_msgsize = q->msgsize;
        omqstat->mq_curmsgs = q->curmsgs;
    }
    q->flags = mqstat->mq_flags & O_NONBLOCK;
    return 0;
}

/* POSIX shared memory: файл в /tmp, который можно отобразить через mmap. */
static int _shm_path(const char *name, char *out, size_t cap) {
    if (!name || name[0] != '/' || strlen(name) > 200) { errno = EINVAL; return -1; }
    snprintf(out, cap, "/tmp%s", name);
    return 0;
}

int shm_open(const char *name, int oflag, mode_t mode) {
    char path[256];
    if (_shm_path(name, path, sizeof(path)) != 0) return -1;
    return open(path, oflag, mode);
}

int shm_unlink(const char *name) {
    char path[256];
    if (_shm_path(name, path, sizeof(path)) != 0) return -1;
    return unlink(path);
}

/* === posix_spawn: fork + execve с файловыми действиями и атрибутами === */
static int _spawn_apply_actions(const posix_spawn_file_actions_t *fa) {
    if (!fa) return 0;
    for (int i = 0; i < fa->__count; i++) {
        const posix_spawn_file_action_t *a = &fa->__actions[i];
        if (a->type == 0) {
            if (close(a->fd) != 0 && errno != EBADF) return -1;
        } else if (a->type == 1) {
            if (dup2(a->fd, a->newfd) < 0) return -1;
        } else if (a->type == 2) {
            int fd = open(a->path, a->oflag, a->mode);
            if (fd < 0) return -1;
            if (fd != a->fd) {
                if (dup2(fd, a->fd) < 0) { close(fd); return -1; }
                close(fd);
            }
        }
    }
    return 0;
}

int posix_spawn(pid_t *pid, const char *path,
                const posix_spawn_file_actions_t *file_actions,
                const posix_spawnattr_t *attrp,
                char *const argv[], char *const envp[]) {
    (void)argv; (void)envp;
    if (!path) return EINVAL;
    pid_t p = fork();
    if (p < 0) return errno;
    if (p == 0) {
        if (_spawn_apply_actions(file_actions) != 0) _exit(127);
        if (attrp) {
            if ((attrp->__flags & POSIX_SPAWN_SETSIGMASK) != 0)
                sigprocmask(SIG_SETMASK, &attrp->__sigmask, NULL);
            if ((attrp->__flags & POSIX_SPAWN_SETPGROUP) != 0)
                setpgid(0, attrp->__pgroup);
        }
        execve(path, argv, envp);
        _exit(127);
    }
    if (pid) *pid = p;
    return 0;
}

int posix_spawnp(pid_t *pid, const char *file,
                 const posix_spawn_file_actions_t *file_actions,
                 const posix_spawnattr_t *attrp,
                 char *const argv[], char *const envp[]) {
    if (!file) return EINVAL;
    if (strchr(file, '/')) return posix_spawn(pid, file, file_actions, attrp, argv, envp);
    char full[256];
    snprintf(full, sizeof(full), "/bin/%s", file);
    return posix_spawn(pid, full, file_actions, attrp, argv, envp);
}

int posix_spawnattr_init(posix_spawnattr_t *attr) {
    if (!attr) return EINVAL;
    memset(attr, 0, sizeof(*attr));
    return 0;
}
int posix_spawnattr_destroy(posix_spawnattr_t *attr) { (void)attr; return 0; }
int posix_spawn_file_actions_init(posix_spawn_file_actions_t *fa) {
    if (!fa) return EINVAL;
    memset(fa, 0, sizeof(*fa));
    return 0;
}
int posix_spawn_file_actions_destroy(posix_spawn_file_actions_t *fa) { (void)fa; return 0; }
int posix_spawn_file_actions_addclose(posix_spawn_file_actions_t *fa, int fd) {
    if (!fa || fa->__count >= POSIX_SPAWN_MAX_ACTIONS || fd < 0) return EINVAL;
    posix_spawn_file_action_t *a = &fa->__actions[fa->__count++];
    memset(a, 0, sizeof(*a));
    a->type = 0;
    a->fd = fd;
    return 0;
}
int posix_spawn_file_actions_adddup2(posix_spawn_file_actions_t *fa, int fd, int newfd) {
    if (!fa || fa->__count >= POSIX_SPAWN_MAX_ACTIONS || fd < 0 || newfd < 0) return EINVAL;
    posix_spawn_file_action_t *a = &fa->__actions[fa->__count++];
    memset(a, 0, sizeof(*a));
    a->type = 1;
    a->fd = fd;
    a->newfd = newfd;
    return 0;
}
int posix_spawn_file_actions_addopen(posix_spawn_file_actions_t *fa, int fd,
                                     const char *path, int oflag, mode_t mode) {
    if (!fa || !path || fa->__count >= POSIX_SPAWN_MAX_ACTIONS || fd < 0) return EINVAL;
    if (strlen(path) >= sizeof(fa->__actions[0].path)) return ENAMETOOLONG;
    posix_spawn_file_action_t *a = &fa->__actions[fa->__count++];
    memset(a, 0, sizeof(*a));
    a->type = 2;
    a->fd = fd;
    strcpy(a->path, path);
    a->oflag = oflag;
    a->mode = mode;
    return 0;
}

/* === POSIX AIO: синхронное выполнение с таблицей результатов === */
#define AIO_SLOTS 16
static struct {
    const struct aiocb *cb;
    ssize_t ret;
    int err;
    int state;
} _aio_slots[AIO_SLOTS];

static int _aio_find(const struct aiocb *cb, int create) {
    int free_slot = -1;
    for (int i = 0; i < AIO_SLOTS; i++) {
        if (_aio_slots[i].state && _aio_slots[i].cb == cb) return i;
        if (!_aio_slots[i].state && free_slot < 0) free_slot = i;
    }
    if (create && free_slot >= 0) {
        _aio_slots[free_slot].cb = cb;
        _aio_slots[free_slot].ret = 0;
        _aio_slots[free_slot].err = 0;
        _aio_slots[free_slot].state = 1;
        return free_slot;
    }
    return -1;
}

int aio_read(struct aiocb *aiocbp) {
    if (!aiocbp) return EINVAL;
    ssize_t n = pread(aiocbp->aio_fildes, (void *)aiocbp->aio_buf,
                      aiocbp->aio_nbytes, aiocbp->aio_offset);
    int slot = _aio_find(aiocbp, 1);
    if (slot < 0) return EAGAIN;
    if (n < 0) { _aio_slots[slot].err = errno; _aio_slots[slot].ret = -1; }
    else { _aio_slots[slot].err = 0; _aio_slots[slot].ret = n; }
    return 0;
}

int aio_write(struct aiocb *aiocbp) {
    if (!aiocbp) return EINVAL;
    ssize_t n = pwrite(aiocbp->aio_fildes, (const void *)aiocbp->aio_buf,
                       aiocbp->aio_nbytes, aiocbp->aio_offset);
    int slot = _aio_find(aiocbp, 1);
    if (slot < 0) return EAGAIN;
    if (n < 0) { _aio_slots[slot].err = errno; _aio_slots[slot].ret = -1; }
    else { _aio_slots[slot].err = 0; _aio_slots[slot].ret = n; }
    return 0;
}

int aio_error(const struct aiocb *aiocbp) {
    int slot = _aio_find(aiocbp, 0);
    if (slot < 0) return EINVAL;
    return _aio_slots[slot].err;
}

ssize_t aio_return(struct aiocb *aiocbp) {
    int slot = _aio_find(aiocbp, 0);
    if (slot < 0) return -1;
    ssize_t r = _aio_slots[slot].ret;
    _aio_slots[slot].state = 0;
    return r;
}

int aio_cancel(int fd, struct aiocb *aiocbp) { (void)fd; (void)aiocbp; return AIO_CANCELED; }
int aio_fsync(int op, struct aiocb *aiocbp) { (void)op; if (aiocbp) { int s = _aio_find(aiocbp, 1); if (s < 0) return EAGAIN; _aio_slots[s].err = 0; } return 0; }
int aio_suspend(const struct aiocb *const list[], int nent, const struct timespec *timeout) {
    (void)list; (void)nent; (void)timeout;
    return 0;
}
int lio_listio(int mode, struct aiocb *const list[], int nent, struct sigevent *sig) {
    (void)mode; (void)sig;
    for (int i = 0; i < nent; i++) {
        struct aiocb *cb = list[i];
        if (!cb) continue;
        if (cb->aio_lio_opcode == LIO_READ) aio_read(cb);
        else if (cb->aio_lio_opcode == LIO_WRITE) aio_write(cb);
    }
    return 0;
}

/* === wordexp: разбиение на слова без подстановок === */
static int _we_add(char ***vec, size_t *count, size_t *cap, const char *s, size_t len) {
    if (*count + 1 >= *cap) {
        size_t next = *cap ? *cap * 2 : 8;
        char **nv = (char **)realloc(*vec, next * sizeof(char *));
        if (!nv) return WRDE_NOSPACE;
        *vec = nv;
        *cap = next;
    }
    char *word = (char *)malloc(len + 1);
    if (!word) return WRDE_NOSPACE;
    memcpy(word, s, len);
    word[len] = '\0';
    (*vec)[(*count)++] = word;
    return 0;
}

int wordexp(const char *words, wordexp_t *pwordexp, int flags) {
    if (!words || !pwordexp) return WRDE_BADCHAR;
    size_t offs = (flags & WRDE_DOOFFS) ? pwordexp->we_offs : 0;
    char **vec = NULL;
    size_t count = 0, cap = 0;
    if (offs > 0) {
        cap = offs + 8;
        vec = (char **)malloc(cap * sizeof(char *));
        if (!vec) return WRDE_NOSPACE;
        for (size_t i = 0; i < offs; i++) vec[i] = NULL;
        count = offs;
    }
    const char *p = words;
    while (*p) {
        while (*p && isspace((unsigned char)*p)) p++;
        if (!*p) break;
        char buf[1024];
        size_t n = 0;
        int quote = 0;
        while (*p && (quote || !isspace((unsigned char)*p))) {
            if (*p == '\'' || *p == '"') { quote = !quote; p++; continue; }
            if (*p == '\\' && p[1]) { p++; }
            if ((*p == '$' || *p == '`') && !(flags & WRDE_NOCMD)) {
                for (size_t i = offs; i < count; i++) free(vec[i]);
                free(vec);
                return WRDE_CMDSUB;
            }
            if (n + 1 < sizeof(buf)) buf[n++] = *p;
            p++;
        }
        int rc = _we_add(&vec, &count, &cap, buf, n);
        if (rc != 0) {
            for (size_t i = offs; i < count; i++) free(vec[i]);
            free(vec);
            return rc;
        }
    }
    if (count + 1 >= cap) {
        size_t next = cap ? cap * 2 : 8;
        char **nv = (char **)realloc(vec, next * sizeof(char *));
        if (!nv) {
            for (size_t i = offs; i < count; i++) free(vec[i]);
            free(vec);
            return WRDE_NOSPACE;
        }
        vec = nv;
    }
    vec[count] = NULL;
    pwordexp->we_wordc = count - offs;
    pwordexp->we_wordv = vec;
    return 0;
}

void wordfree(wordexp_t *pwordexp) {
    if (!pwordexp || !pwordexp->we_wordv) return;
    size_t offs = pwordexp->we_offs;
    for (size_t i = 0; i < offs + pwordexp->we_wordc; i++) free(pwordexp->we_wordv[i]);
    free(pwordexp->we_wordv);
    pwordexp->we_wordv = NULL;
    pwordexp->we_wordc = 0;
}

/* === strfmon: базовое форматирование денежных величин === */
ssize_t strfmon(char *s, size_t maxsize, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    size_t out = 0;
    const char *p = format;
    struct lconv *lc = localeconv();
    const char *sym = (lc && lc->currency_symbol) ? lc->currency_symbol : "";
    while (*p && out + 1 < maxsize) {
        if (*p != '%') { s[out++] = *p++; continue; }
        p++;
        if (*p == '%') { s[out++] = '%'; p++; continue; }
        while (*p && strchr("=^+-(!#", *p)) p++;
        int width = 0;
        while (*p >= '0' && *p <= '9') { width = width * 10 + (*p - '0'); p++; }
        int prec = 2;
        if (*p == '.') {
            p++;
            prec = 0;
            while (*p >= '0' && *p <= '9') { prec = prec * 10 + (*p - '0'); p++; }
            if (prec > 18) prec = 18;
        }
        char conv = *p;
        if (!conv) break;
        p++;
        if (conv == 'i' || conv == 'n') {
            double v = va_arg(ap, double);
            char num[64];
            int neg = v < 0;
            if (neg) v = -v;
            long ip = (long)v;
            double frac = v - (double)ip;
            char digits[32];
            int dn = 0;
            if (ip == 0) digits[dn++] = '0';
            while (ip > 0 && dn < (int)sizeof(digits)) { digits[dn++] = (char)('0' + ip % 10); ip /= 10; }
            int k = 0;
            while (k < dn && out + 1 < maxsize) {
                if (k > 0 && ((dn - k) % 3) == 0) s[out++] = ',';
                s[out++] = digits[dn - 1 - k];
                k++;
            }
            if (prec > 0) {
                num[0] = '.';
                for (int i = 0; i < prec; i++) {
                    frac *= 10.0;
                    int d = (int)frac;
                    num[1 + i] = (char)('0' + d);
                    frac -= d;
                }
                for (int i = 0; i <= prec && out + 1 < maxsize; i++) s[out++] = num[i];
            }
            if (neg && out + 1 < maxsize) s[out++] = '-';
            if (conv == 'n') {
                for (const char *q = sym; *q && out + 1 < maxsize; q++) s[out++] = *q;
            }
        }
    }
    va_end(ap);
    if (out < maxsize) s[out] = '\0';
    return (ssize_t)out;
}

/* === ulimit === */
long ulimit(int cmd, ...) {
    if (cmd == UL_GETFSIZE) return 1024L * 1024L;
    if (cmd == UL_SETFSIZE) return 0;
    errno = EINVAL;
    return -1;
}
