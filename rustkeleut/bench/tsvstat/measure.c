/* 測定用の Python プロセスの大きな RSS を子の最大値に混ぜないため、
   小さなプロセスを経由して 1 回分のコマンドを起動する。Linux 用。 */
#define _GNU_SOURCE
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static void fail(const char *what) {
    perror(what);
    exit(125);
}

static long long now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0)
        fail("clock_gettime");
    return ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

static long long micros(struct timeval t) {
    return t.tv_sec * 1000000LL + t.tv_usec;
}

int main(int argc, char **argv) {
    if (argc < 3) {
        fputs("usage: measure OUTPUT COMMAND [ARG ...]\n", stderr);
        return 125;
    }
    pid_t parent = getpid();
    long long start = now_ns();
    pid_t pid = fork();
    if (pid < 0)
        fail("fork");
    if (pid == 0) {
        /* 測定がタイムアウトしても実行中のコマンドを残さない。 */
        if (prctl(PR_SET_PDEATHSIG, SIGKILL) != 0)
            fail("prctl");
        if (getppid() != parent)
            _exit(125);
        execvp(argv[2], &argv[2]);
        fail("execvp");
    }
    struct rusage usage;
    int status;
    while (wait4(pid, &status, 0, &usage) < 0)
        if (errno != EINTR)
            fail("wait4");
    long long elapsed = now_ns() - start;
    FILE *out = fopen(argv[1], "w");
    if (!out)
        fail("fopen");
    if (fprintf(out, "{\"wall_ns\":%lld,\"user_us\":%lld,\"sys_us\":%lld,\"rss_kib\":%ld}\n",
                elapsed, micros(usage.ru_utime), micros(usage.ru_stime), usage.ru_maxrss) < 0
        || fclose(out) != 0)
        fail("metrics");
    return WIFEXITED(status) ? WEXITSTATUS(status) : 128 + WTERMSIG(status);
}
