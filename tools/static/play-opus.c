/* play-opus: decodes an .opus file and writes raw 16-bit stereo 48 kHz PCM to standard output.
   On the Kindle: play-opus track.opus [gain_file] | aplay -q -D default -t raw -f S16_LE -r 48000 -c 2
   gain_file (optional): a number between 0 and 1 (linear gain), read again every ~0.5 s; it is the volume of the
   music app (aplay has none). */
#include <opusfile.h>
#include <stdio.h>
#include <stdlib.h>

static float read_gain(const char *path, float fallback) {
    FILE *f = fopen(path, "r");
    if (!f) return fallback;
    float g = fallback;
    if (fscanf(f, "%f", &g) != 1) g = fallback;
    fclose(f);
    if (g < 0) g = 0;
    if (g > 1) g = 1;
    return g;
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: play-opus file.opus [gain_file]\n"); return 2; }
    int err; OggOpusFile *f = op_open_file(argv[1], &err);
    if (!f) { fprintf(stderr, "cannot open (%d)\n", err); return 1; }
    const char *gain_path = argc > 2 ? argv[2] : NULL;
    float gain = gain_path ? read_gain(gain_path, 1) : 1;
    opus_int16 pcm[5760 * 2];
    int rounds = 0;
    for (;;) {
        int n = op_read_stereo(f, pcm, sizeof pcm / sizeof *pcm);
        if (n == OP_HOLE) continue;
        if (n <= 0) break;
        if (gain_path && ++rounds % 4 == 0) gain = read_gain(gain_path, gain);
        if (gain < 0.999f)
            for (int i = 0; i < 2 * n; i++) pcm[i] = (opus_int16)(pcm[i] * gain);
        if (fwrite(pcm, 4, n, stdout) != (size_t)n) break;
    }
    op_free(f); return 0;
}
