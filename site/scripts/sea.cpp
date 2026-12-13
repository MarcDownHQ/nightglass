// Lune ocean strip. Build with scripts/render-sea.sh (FFTW, OpenMP, ffmpeg).
#include <algorithm>
#include <cmath>
#include <complex>
#include <cstdio>
#include <cstdlib>
#include <fftw3.h>
#include <random>

namespace {
constexpr int N = 1024, width = 1920, height = 224;
constexpr float tau = 6.28318530718f, period = 8, tile = 96, focal = 1080, eye = 5;
using Complex = std::complex<float>;
Complex spectrum[N * N], field[N * N];
float speed[N * N];
unsigned char pixels[height][width][3];

void init() {
    // Wind-driven deep water. Quantizing the dispersion relation to multiples
    // of 1/period makes the entire wave field seamless at the loop boundary.
    std::mt19937 gen(81);
    std::normal_distribution<float> gaussian;
    float variance = 0;
    for (int i = 1; i < N * N; ++i) {
        auto wave = [](int v) { return (v < N / 2 ? v : v - N) * tau / tile; };
        float x = wave(i % N), z = wave(i / N), k2 = x * x + z * z;
        float wind = (z - .28f * x) / sqrtf(k2 * 1.0784f);
        float power = expf(-.19f / k2 - .009f * k2) * (wind * wind + .025f) / (k2 * k2);
        spectrum[i] = Complex(gaussian(gen), gaussian(gen)) * sqrtf(power);
        speed[i] = copysignf(roundf(sqrtf(9.81f * sqrtf(k2)) * period / tau), wind);
        variance += power * k2;
    }
    for (auto &a : spectrum)
        a *= .161f / sqrtf(variance);
}

struct Surface {
    float h, dx, dz;
};
Surface grid[N * N];

int at(int i, int j) { return (i & (N - 1)) + (j & (N - 1)) * N; }
void simulate(fftwf_plan plan, float time) {
#pragma omp parallel for
    for (int i = 0; i < N * N; ++i)
        field[i] = spectrum[i] * std::polar(1.f, speed[i] * time * tau / period);
    fftwf_execute(plan);
#pragma omp parallel for
    for (int j = 0; j < N; ++j) {
        for (int i = 0; i < N; ++i) {
            auto h = [](int x, int z) { return field[at(x, z)].real(); };
            grid[at(i, j)] = {h(i, j), (h(i + 1, j) - h(i - 1, j)) * (N / (2 * tile)),
                              (h(i, j + 1) - h(i, j - 1)) * (N / (2 * tile))};
        }
    }
}

Surface sample(float x, float z) {
    x *= N / tile;
    z *= N / tile;
    int i = floorf(x), j = floorf(z);
    auto lerp = [](Surface a, Surface b, float t) {
        return Surface{a.h + t * (b.h - a.h), a.dx + t * (b.dx - a.dx), a.dz + t * (b.dz - a.dz)};
    };
    return lerp(lerp(grid[at(i, j)], grid[at(i + 1, j)], x - i),
                lerp(grid[at(i, j + 1)], grid[at(i + 1, j + 1)], x - i), z - j);
}

struct RGB {
    float r, g, b;
};
RGB shade(float x, float z, Surface wave, float time) {
    // Two shorter trains of capillary waves break up the reflection.
    auto ripple = sample(x * .39f + z * 2.7f, -x * 2.7f + z * .39f + time * 12);
    float dx = wave.dx - .24f * ripple.dz;
    float dz = wave.dz + .34f * ripple.dx;
    float view = x / z, tilt = (eye - wave.h) / z;
    float incidence = std::clamp(
        (tilt + view * dx + dz) / sqrtf((1 + view * view + tilt * tilt) * (1 + dx * dx + dz * dz)), 0.f, 1.f);
    float fresnel = powf(1 - incidence, 5);
    float transmitted = std::clamp(wave.h * 2.f + .3f, 0.f, 1.f);
    float foam = std::clamp((wave.h - .295f) * 4.7f + ripple.h * 1.52f + ripple.dz * .86f, 0.f, 1.f);
    float haze = expf(-210.f / z);
    float offset = view - (1434 - 960) / focal;
    float path = expf(-offset * offset * 20);
    // Compare the normal with the half vector to the extended moon disk.
    float hx = offset - dx * (.21f + tilt);
    float hz = (.205f - tilt) + dz * 1.86f;
    float rough = 1 + 6 * haze;
    float core = expf(-(hx * hx * 255 + hz * hz * 75) / rough);
    float halo = expf(-(hx * hx * 43 + hz * hz * 16) / rough);
    float light = (core * 1.9f + .39f * halo) * (.45f + .55f * fresnel) + path * (.052f + .54f * haze);
    float rim = transmitted * (1 - fresnel);
    return {3 + 12 * fresnel + 42 * haze + 265 * light + 114 * foam,
            23 + 39 * fresnel + 52 * haze + 248 * light + 36 * rim + 135 * foam,
            50 + 53 * fresnel + 54 * haze + 222 * light + 42 * rim + 135 * foam};
}

void render(float time) {
// Rasterize near to far, retaining the silhouette where swells occlude
// each other. Four subpixels per pixel, with additional depth samples.
#pragma omp parallel for schedule(dynamic, 16)
    for (int x = 0; x < width; ++x) {
        RGB result[height] = {};
        for (int s = 0; s < 2; ++s) {
            float ray = (x + .25f + .5f * s - width / 2) / focal;
            int edge = height * 2;
            for (float v = height * 1.15f; v > 0 && edge; v -= .25f) {
                float z = eye * focal / (v + 9);
                Surface w = sample(ray * z, z);
                int y = std::max(0, int((v - w.h * focal / z) * 2 + .5f));
                if (y >= edge)
                    continue;
                RGB color = shade(ray * z, z, w, time);
                while (edge > y) {
                    RGB &c = result[--edge / 2];
                    c.r += color.r;
                    c.g += color.g;
                    c.b += color.b;
                }
            }
        }
        auto channel = [](float v) { return static_cast<unsigned char>(std::min(v * .25f, 255.f)); };
        for (int j = 0; j < height; ++j) {
            auto &c = result[j];
            pixels[j][x][0] = channel(c.r);
            pixels[j][x][1] = channel(c.g);
            pixels[j][x][2] = channel(c.b);
        }
    }
}
} // namespace
int main(int argc, char **argv) {
    init();
    auto data = reinterpret_cast<fftwf_complex *>(field);
    auto plan = fftwf_plan_dft_2d(N, N, data, data, FFTW_BACKWARD, FFTW_ESTIMATE);
    int frames = argc > 1 ? atoi(argv[1]) : 24 * period;
    for (int i = 0; i < frames; ++i) {
        float t = float(i) / 24;
        simulate(plan, t);
        render(t);
        if (!fwrite(pixels, sizeof pixels, 1, stdout))
            return 1;
    }
    fftwf_destroy_plan(plan);
}
