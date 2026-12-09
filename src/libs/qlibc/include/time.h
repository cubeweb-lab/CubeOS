/* Заголовочный файл time.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_TIME_H
#define _CUBE_TIME_H

#include <stddef.h>
#include <stdint.h>

#define CLOCK_REALTIME  0
#define CLOCK_MONOTONIC 1

struct timespec {
    int64_t tv_sec;
    int64_t tv_nsec;
};

struct tm {
    int tm_sec;
    int tm_min;
    int tm_hour;
    int tm_mday;
    int tm_mon;
    int tm_year;
    int tm_wday;
    int tm_yday;
    int tm_isdst;
};

int clock_gettime(int clk_id, struct timespec *tp);
int nanosleep(const struct timespec *req, struct timespec *rem);
int64_t time(int64_t *tloc);
struct tm *localtime(const int64_t *timep);
struct tm *localtime_r(const int64_t *timep, struct tm *result);
struct tm *gmtime(const int64_t *timep);
int64_t mktime(struct tm *tm);
size_t strftime(char *s, size_t max, const char *format, const struct tm *tm);

#endif
