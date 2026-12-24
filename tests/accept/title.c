#include <stdio.h>
#include <string.h>

int main(void)
{
    static const int signature[7] = {5, 3, 6, 3, 2, 5, 3};
    int rows = 0;
    for (int y = 0; y < 300; ++y) {
        int previous = 0, run = 0, gap = 0, bands[7] = {0}, found = 0;
        for (int x = 0; x < 1024; ++x) {
            int r = getchar(), g = getchar(), b = getchar();
            if (b == EOF)
                return 1;
            int color = (r > 175 ? 4 : 0) + (g > 175 ? 2 : 0) + (b > 175 ? 1 : 0);
            if ((r >= 70 && r <= 175) || (g >= 70 && g <= 175) || (b >= 70 && b <= 175) || !color) {
                if (++gap == 4) {
                    previous = run = 0;
                    memset(bands, 0, sizeof bands);
                }
                continue;
            }
            gap = 0;
            if (color != previous) {
                run = 0;
                previous = color;
            }
            if (++run == 3) {
                memmove(bands, bands + 1, 6 * sizeof *bands);
                bands[6] = color;
                found |= !memcmp(bands, signature, sizeof bands);
            }
        }
        rows += found;
    }
    printf("%d\n", rows);
    return ferror(stdin) || getchar() != EOF;
}
