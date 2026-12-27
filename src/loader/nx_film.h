#ifndef NX_FILM_H
#define NX_FILM_H

void nx_film_open(void);
void nx_film_own_settings(void);
void nx_film_begin(void);
void nx_film_end(void);
void nx_film_forget(void *context);
int nx_film_step(void);

#endif
