/* Заголовочный файл sys/msg.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_MSG_H
#define _CUBE_SYS_MSG_H

#include <sys/ipc.h>

#define MSG_NOERROR 010000
#define MSG_EXCEPT  020000

struct msqid_ds {
    struct ipc_perm msg_perm;
    unsigned long msg_qnum;
    size_t msg_qbytes;
    pid_t msg_lspid;
    pid_t msg_lrpid;
};

struct msgbuf {
    long mtype;
    char mtext[1];
};

int msgget(key_t key, int msgflg);
int msgsnd(int msqid, const void *msgp, size_t msgsz, int msgflg);
ssize_t msgrcv(int msqid, void *msgp, size_t msgsz, long msgtyp, int msgflg);
int msgctl(int msqid, int cmd, struct msqid_ds *buf);

#endif
