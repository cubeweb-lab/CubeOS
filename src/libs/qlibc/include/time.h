/* Заголовочный файл time.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_TIME_H
#define _CUBE_TIME_H

#include <stddef.h>
#include <stdint.h>

#define CLOCK_REALTIME           0
#define CLOCK_MONOTONIC          1
#define CLOCK_PROCESS_CPUTIME_ID 2
#define CLOCK_THREAD_CPUTIME_ID  3

#define TIMER_ABSTIME 1
#define CLOCKS_PER_SEC 1000000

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
int clock_settime(int clk_id, const struct timespec *tp);
int clock_getres(int clk_id, struct timespec *res);
int64_t clock(void);
int nanosleep(const struct timespec *req, struct timespec *rem);
int64_t time(int64_t *tloc);
double difftime(int64_t time1, int64_t time0);
int64_t mktime(struct tm *tm);
int64_t timegm(struct tm *tm);

struct tm *localtime(const int64_t *timep);
struct tm *localtime_r(const int64_t *timep, struct tm *result);
struct tm *gmtime(const int64_t *timep);
struct tm *gmtime_r(const int64_t *timep, struct tm *result);

char *asctime(const struct tm *tm);
char *asctime_r(const struct tm *tm, char *buf);
char *ctime(const int64_t *timep);
char *ctime_r(const int64_t *timep, char *buf);
size_t strftime(char *s, size_t max, const char *format, const struct tm *tm);
char *strptime(const char *s, const char *format, struct tm *tm);

int timespec_get(struct timespec *ts, int base);
#define TIME_UTC 1

#endif
