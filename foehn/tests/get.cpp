#include "get.h"
#include <stdlib.h>

static const char *wish(const char *name, const char *otherwise) { return getenv(name) ? getenv(name) : otherwise; }

const char *get_host = wish("GET_HOST", "127.0.0.1"), *get_curl = wish("GET_CURL", "/usr/bin/curl");
int get_port = atoi(wish("GET_PORT", "0")), get_secure = atoi(wish("GET_SECURE", "0")), get_keys = atoi(wish("GET_KEYS", "1"));
const char *online_host = wish("ONLINE_HOST", ""), *online_stun = "127.0.0.1", *sign_opener = wish("SIGN_OPENER", "/bin/false");
