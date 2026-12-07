/* Заголовочный файл net/if.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_NET_IF_H
#define _CUBE_NET_IF_H

#define IFNAMSIZ 16

struct ifreq {
    char ifr_name[IFNAMSIZ];
};

unsigned int if_nametoindex(const char *ifname);

#endif
