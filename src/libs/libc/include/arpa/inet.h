/* Заголовочный файл arpa/inet.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_ARPA_INET_H
#define _CUBE_ARPA_INET_H

#include <netinet/in.h>
#include <endian.h>

#define htons(x) htobe16(x)
#define ntohs(x) be16toh(x)
#define htonl(x) htobe32(x)
#define ntohl(x) be32toh(x)

int inet_aton(const char *cp, struct in_addr *inp);
char *inet_ntoa(struct in_addr in);

#endif
