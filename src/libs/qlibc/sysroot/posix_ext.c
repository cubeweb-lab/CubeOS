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

int sscanf(const char *str, const char *fmt, ...) { (void)str; (void)fmt; return 0; }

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
    f->fd = fd; f->error = 0; f->eof = 0;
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

char *strtok_r(char *str, const char *delim, char **saveptr) {
    char *s = str ? str : *saveptr;
    if (!s) return NULL;
    s += strspn(s, delim);
    if (!*s) { *saveptr = NULL; return NULL; }
    char *end = s + strcspn(s, delim);
    if (*end) { *end = '\0'; *saveptr = end + 1; } else { *saveptr = NULL; }
    return s;
}

int strcasecmp(const char *s1, const char *s2) {
    while (*s1 && tolower((unsigned char)*s1) == tolower((unsigned char)*s2)) { s1++; s2++; }
    return tolower((unsigned char)*s1) - tolower((unsigned char)*s2);
}

int strncasecmp(const char *s1, const char *s2, size_t n) {
    for (size_t i = 0; i < n; i++) {
        int a = tolower((unsigned char)s1[i]);
        int b = tolower((unsigned char)s2[i]);
        if (a != b || !s1[i]) return a - b;
    }
    return 0;
}

char *strerror(int errnum) {
    switch (errnum) {
        case 0: return "Success";
        case ENOENT: return "No such file or directory";
        case EIO: return "I/O error";
        case EBADF: return "Bad file descriptor";
        case ENOMEM: return "Out of memory";
        case EACCES: return "Permission denied";
        case EEXIST: return "File exists";
        case ENOTDIR: return "Not a directory";
        case EISDIR: return "Is a directory";
        case EINVAL: return "Invalid argument";
        case EPIPE: return "Broken pipe";
        case ENOSYS: return "Function not implemented";
        default: return "Unknown error";
    }
}

char *strsignal(int sig) {
    switch (sig) {
        case SIGINT: return "Interrupt";
        case SIGKILL: return "Killed";
        case SIGSEGV: return "Segmentation fault";
        case SIGTERM: return "Terminated";
        default: return "Signal";
    }
}

/* === Алгоритмы и stdlib === */
unsigned long strtoul(const char *nptr, char **endptr, int base) {
    return (unsigned long)strtol(nptr, endptr, base);
}
long long strtoll(const char *nptr, char **endptr, int base) {
    return (long long)strtol(nptr, endptr, base);
}
unsigned long long strtoull(const char *nptr, char **endptr, int base) {
    return (unsigned long long)strtol(nptr, endptr, base);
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

int mkstemp(char *tmpl) {
    (void)tmpl;
    errno = ENOSYS;
    return -1;
}

int rename(const char *oldpath, const char *newpath) {
    (void)oldpath; (void)newpath;
    errno = ENOSYS;
    return -1;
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
int fnmatch(const char *pattern, const char *string, int flags) {
    (void)flags;
    while (*pattern) {
        if (*pattern == '*') {
            while (*pattern == '*') pattern++;
            if (!*pattern) return 0;
            while (*string) {
                if (fnmatch(pattern, string, flags) == 0) return 0;
                string++;
            }
            return FNM_NOMATCH;
        } else if (*pattern == '?') {
            if (!*string) return FNM_NOMATCH;
            pattern++; string++;
        } else {
            if (*pattern != *string) return FNM_NOMATCH;
            pattern++; string++;
        }
    }
    return *string ? FNM_NOMATCH : 0;
}

int glob(const char *pattern, int flags, int (*errfunc)(const char *, int), glob_t *pglob) {
    (void)errfunc;
    if (!pglob) return -1;
    if (flags & GLOB_NOCHECK) {
        pglob->gl_pathc = 1;
        pglob->gl_pathv = (char **)malloc(2 * sizeof(char *));
        pglob->gl_pathv[0] = strdup(pattern);
        pglob->gl_pathv[1] = NULL;
        return 0;
    }
    pglob->gl_pathc = 0;
    pglob->gl_pathv = NULL;
    return GLOB_NOMATCH;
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
    (void)tv; (void)tz; errno = EPERM; return -1;
}

static struct tm _tm_buf;
struct tm *gmtime(const int64_t *timep) {
    int64_t t = timep ? *timep : 0;
    _tm_buf.tm_sec = (int)(t % 60);
    _tm_buf.tm_min = (int)((t / 60) % 60);
    _tm_buf.tm_hour = (int)((t / 3600) % 24);
    _tm_buf.tm_mday = 1;
    _tm_buf.tm_mon = 0;
    _tm_buf.tm_year = 70;
    return &_tm_buf;
}
struct tm *localtime(const int64_t *timep) { return gmtime(timep); }
struct tm *localtime_r(const int64_t *timep, struct tm *result) {
    *result = *gmtime(timep);
    return result;
}
int64_t mktime(struct tm *tm) {
    if (!tm) return 0;
    return tm->tm_hour * 3600 + tm->tm_min * 60 + tm->tm_sec;
}
size_t strftime(char *s, size_t max, const char *format, const struct tm *tm) {
    (void)format; (void)tm;
    if (s && max > 0) s[0] = '\0';
    return 0;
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
struct passwd *getpwuid(uid_t uid) { (void)uid; return &_root_pw; }
struct passwd *getpwnam(const char *name) { (void)name; return &_root_pw; }
struct group *getgrgid(gid_t gid) { (void)gid; return &_root_gr; }
struct group *getgrnam(const char *name) { (void)name; return &_root_gr; }
int initgroups(const char *user, gid_t group) { (void)user; (void)group; return 0; }
void endgrent(void) {}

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
int ioctl(int fd, unsigned long req, ...) { (void)fd; (void)req; errno = ENOSYS; return -1; }

long sysconf(int name) {
    if (name == _SC_CLK_TCK) return 100;
    if (name == _SC_PAGESIZE) return 4096;
    return -1;
}

static uint32_t _umask_val = 0022;
uint32_t umask(uint32_t mask) { uint32_t old = _umask_val; _umask_val = mask & 0777; return old; }
int chmod(const char *p, uint32_t m) { (void)p; (void)m; return 0; }
int chown(const char *p, unsigned int o, unsigned int g) { (void)p; (void)o; (void)g; return 0; }
int mknod(const char *p, uint32_t m, uint64_t d) { (void)p; (void)m; (void)d; errno = ENOSYS; return -1; }
int link(const char *o, const char *n) { (void)o; (void)n; errno = ENOSYS; return -1; }
int symlink(const char *t, const char *l) { (void)t; (void)l; errno = ENOSYS; return -1; }
long readlink(const char *p, char *b, size_t s) { (void)p; (void)b; (void)s; errno = EINVAL; return -1; }
int utimes(const char *f, const struct timeval t[2]) { (void)f; (void)t; return 0; }
int rmdir(const char *p) { return unlink(p); }
int access(const char *p, int m) { (void)m; struct stat st; return stat(p, &st); }
int fchdir(int fd) { (void)fd; errno = ENOSYS; return -1; }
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
int poll(struct pollfd *fds, nfds_t nfds, int timeout) {
    (void)timeout;
    int ready = 0;
    for (nfds_t i = 0; i < nfds; i++) {
        fds[i].revents = 0;
        if (fds[i].fd == 0 && (fds[i].events & POLLIN)) {
            fds[i].revents = POLLIN;
            ready++;
        }
    }
    return ready;
}
int prctl(int opt, unsigned long a2, unsigned long a3, unsigned long a4, unsigned long a5) {
    (void)opt; (void)a2; (void)a3; (void)a4; (void)a5; return 0;
}

/* === Сетевые заглушки (до появления сетевого стека) === */
int h_errno = 0;
const char *hstrerror(int err) { (void)err; return "Host error"; }
struct hostent *gethostbyname(const char *n) { (void)n; return NULL; }
struct servent *getservbyname(const char *n, const char *p) { (void)n; (void)p; return NULL; }
int getaddrinfo(const char *n, const char *s, const struct addrinfo *h, struct addrinfo **r) {
    (void)n; (void)s; (void)h; (void)r; return -1;
}
void freeaddrinfo(struct addrinfo *r) { (void)r; }
int getnameinfo(const struct sockaddr *a, unsigned int al, char *h, unsigned int hl, char *s, unsigned int sl, int f) {
    (void)a; (void)al; (void)h; (void)hl; (void)s; (void)sl; (void)f; return -1;
}
int inet_aton(const char *cp, struct in_addr *inp) { (void)cp; (void)inp; return 0; }
char *inet_ntoa(struct in_addr in) { (void)in; return "0.0.0.0"; }
int socket(int d, int t, int p) { (void)d; (void)t; (void)p; errno = ENOSYS; return -1; }
int bind(int s, const struct sockaddr *a, socklen_t l) { (void)s; (void)a; (void)l; errno = ENOSYS; return -1; }
int connect(int s, const struct sockaddr *a, socklen_t l) { (void)s; (void)a; (void)l; errno = ENOSYS; return -1; }
int listen(int s, int b) { (void)s; (void)b; errno = ENOSYS; return -1; }
ssize_t sendto(int s, const void *b, size_t l, int f, const struct sockaddr *d, socklen_t dl) {
    (void)s; (void)b; (void)l; (void)f; (void)d; (void)dl; errno = ENOSYS; return -1;
}
int setsockopt(int s, int lv, int on, const void *ov, socklen_t ol) {
    (void)s; (void)lv; (void)on; (void)ov; (void)ol; errno = ENOSYS; return -1;
}
int getsockname(int s, struct sockaddr *a, socklen_t *l) { (void)s; (void)a; (void)l; errno = ENOSYS; return -1; }
int getpeername(int s, struct sockaddr *a, socklen_t *l) { (void)s; (void)a; (void)l; errno = ENOSYS; return -1; }
unsigned int if_nametoindex(const char *n) { (void)n; return 0; }
