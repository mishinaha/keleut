#include <sys/types.h>
#include <sys/wait.h>
#include <sys/resource.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
int main(int argc, char**argv) {
  int status;
  struct rusage usage;
  if (!fork()){
    execv(argv[1],argv+1);
    return 2;
  }
  if (wait4(-1,&status,0,&usage)<0||status!=0)return 3;
  printf("%ld\n",usage.ru_maxrss);
}
