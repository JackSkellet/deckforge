/* Test-only syscall instrumentation for an owned, private simulated host.
 * Not linked into or shipped with Deckforge. Never reads session contents. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
static int fired;
static int mode(char *buf) {
 const char *p=getenv("DECKFORGE_TEST_SAVE_ARM"); if(!p)return 0;
 int fd=open(p,O_RDONLY);if(fd<0)return 0;ssize_t n=read(fd,buf,63);close(fd);if(n<=0)return 0;buf[n]=0;return 1;
}
static int kind(int fd) {
 const char *root=getenv("DECKFORGE_TEST_SAVE_ROOT");if(!root)return 0;
 char link[64],p[PATH_MAX];snprintf(link,sizeof(link),"/proc/self/fd/%d",fd);
 ssize_t n=readlink(link,p,sizeof(p)-1);if(n<0)return 0;p[n]=0;
 if(!strcmp(p,root))return 2;
 size_t size=strlen(root);if(strncmp(p,root,size)||p[size]!='/')return 0;
 const char *name=p+size+1;
 return !strcmp(name,"session.tmp")||(!strncmp(name,".session-",9)&&strstr(name,".tmp"))?1:0;
}
static void record(const char *key,const char *text) {
 const char *p=getenv(key);if(!p)return;
 int fd=syscall(SYS_openat,AT_FDCWD,p,O_WRONLY|O_CREAT|O_APPEND,0600);if(fd<0)return;
 syscall(SYS_write,fd,text,strlen(text));syscall(SYS_write,fd,"\n",1);syscall(SYS_close,fd);
}
/* Existing test-progress IPC replies only after its stderr record is written.
 * Arm/clear synchronously here so native tests need no network or CSP changes. */
static void progress(int fd,const char *buf,size_t n) {
 if(fd!=2||!getenv("DECKFORGE_TEST_SAVE_PROGRESS"))return;
 static char line[512];static size_t used;
 for(size_t i=0;i<n;i++) {
  if(buf[i]!='\n') {if(used<sizeof(line)-1)line[used++]=buf[i];continue;}
  line[used]=0;used=0;
  const char *arm=getenv("DECKFORGE_TEST_SAVE_ARM");
  if(!arm||strstr(line,"Native fixture progress: ")!=line)continue;
  if(strstr(line,"deckforge-save-arm")) {
   int target=syscall(SYS_openat,AT_FDCWD,arm,O_WRONLY|O_CREAT|O_TRUNC,0600);
   if(target>=0){syscall(SYS_write,target,"file-error",10);syscall(SYS_close,target);}
  } else if(strstr(line,"deckforge-save-clear"))syscall(SYS_unlinkat,AT_FDCWD,arm,0);
 }
}
ssize_t write(int fd,const void *buf,size_t n) {
 progress(fd,buf,n);
 static ssize_t (*next)(int,const void*,size_t);if(!next)next=dlsym(RTLD_NEXT,"write");
 char m[64];if(!fired&&n>1&&kind(fd)==1&&mode(m)&&!strcmp(m,"partial-stop")){
  fired=1;ssize_t result=next(fd,buf,n/2);record("DECKFORGE_TEST_SAVE_HIT","partial-write");raise(SIGSTOP);return result;
 }
 return next(fd,buf,n);
}
int fsync(int fd) {
 static int (*next)(int);if(!next)next=dlsym(RTLD_NEXT,"fsync");
 char m[64];int k=kind(fd);if(!k||!mode(m))return next(fd);
 record("DECKFORGE_TEST_SAVE_TRACE",k==1?"file-sync-enter":"directory-sync-enter");
 if((k==1&&!strcmp(m,"file-error"))||(k==2&&!strcmp(m,"directory-error"))){errno=EIO;return -1;}
 if(k==2&&!strcmp(m,"directory-stop")&&!fired){fired=1;record("DECKFORGE_TEST_SAVE_HIT","directory-before-sync");raise(SIGSTOP);}
 int result=next(fd);
 if(!result)record("DECKFORGE_TEST_SAVE_TRACE",k==1?"file-sync-done":"directory-sync-done");
 if(k==1&&!strcmp(m,"file-stop")&&!fired){fired=1;record("DECKFORGE_TEST_SAVE_HIT","file-after-sync");raise(SIGSTOP);}
 return result;
}
