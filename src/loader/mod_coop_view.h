#ifndef NX_MOD_COOP_VIEW_H
#define NX_MOD_COOP_VIEW_H

enum { COOP_HERE, COOP_LEFT, COOP_RIGHT, COOP_ABOVE, COOP_BELOW };

typedef struct {
    float view[16], lens[16];
} coop_view;

typedef struct {
    float x, y, w, h;
} coop_box;

int coop_read_view(coop_view *v);
float coop_view_point(const coop_view *v, const float at[3], float out[2]);
float coop_view_size(const coop_view *v, float height, float depth);
int coop_view_side(const coop_view *v, const float at[3], int before, float *along);
int coop_view_free(const coop_box *b, const coop_box *taken, int n);
void coop_view_place(coop_box *b, const coop_box *taken, int n, float width, float top, float bottom, int down);

#endif
