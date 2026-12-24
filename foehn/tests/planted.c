#include <unistd.h>

__attribute__((constructor)) static void run_before_the_game(void) { _exit(7); }
