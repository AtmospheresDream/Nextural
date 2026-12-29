extern int stun_port, turn_port;
#define NX_ONLINE_HOST "127.0.0.1"
#define NX_ONLINE_PORT 1
#define NX_ONLINE_SECURE 0
#define NX_ONLINE_STUN "127.0.0.1"
#define NX_ONLINE_STUN_PORT ((uint16_t)stun_port)
#define NX_ONLINE_TURN "127.0.0.1"
#define NX_ONLINE_TURN_PORT ((uint16_t)turn_port)
#define NX_ONLINE_TURN_PORT_2 ((uint16_t)(turn_port + 1))
#define NX_ONLINE_KEY_COUNT 1
#define NX_ONLINE_KEYS {{0}}
