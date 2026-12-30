#include <stdio.h>
#include <stdlib.h>
#include <time.h>

struct TestMesh {
  const unsigned char *vertices;
  const unsigned *indices;
  unsigned nv, ni, reserved[9], ebo, vbo;
};

static const TestMesh *test_mesh = (const TestMesh *)0x6621a8;
bool sample_waiting;
static bool sample_ready;
static bool test_pages = false;
static unsigned test_bytes, test_area, test_walls, test_flat, test_resident,
    test_resets, test_faces;
static long long test_cost;

static long long page_time() {
  timespec now;
  clock_gettime(CLOCK_MONOTONIC, &now);
  return now.tv_sec * 1000000000LL + now.tv_nsec;
}

static bool world_buffer(GLenum target) {
  GLint id = 0;
  bool vertices = target == GL_ARRAY_BUFFER;
  ((decltype(&glGetIntegerv))real[I_glGetIntegerv])(
      vertices ? GL_ARRAY_BUFFER_BINDING : GL_ELEMENT_ARRAY_BUFFER_BINDING,
      &id);
  return id && (unsigned)id == (vertices ? test_mesh->vbo : test_mesh->ebo);
}

template <>
struct Shim<I_glBufferDataARB,
            void(GLenum, GLsizeiptrARB, const GLvoid *, GLenum)> {
  static void API call(GLenum target, GLsizeiptrARB bytes, const GLvoid *p,
                       GLenum usage) {
    if (world_buffer(target)) {
      if (sample_waiting && target == GL_ARRAY_BUFFER)
        sample_ready = true;
      if (test_pages) {
        fprintf(stderr, "\nworld buffer %x bytes %d initial %d\n", target,
                bytes, !!p);
        if (target == GL_ARRAY_BUFFER) {
          ++test_resets;
          test_resident = 0;
        }
        if (p)
          test_bytes += bytes;
      }
    }
    ((decltype(&glBufferDataARB))real[I_glBufferDataARB])(target, bytes, p,
                                                          usage);
  }
};

template <>
struct Shim<I_glBufferSubDataARB,
            void(GLenum, GLintptrARB, GLsizeiptrARB, const GLvoid *)> {
  static void API call(GLenum target, GLintptrARB offset, GLsizeiptrARB bytes,
                       const GLvoid *p) {
    auto start = test_pages ? page_time() : 0;
    ((decltype(&glBufferSubDataARB))real[I_glBufferSubDataARB])(target, offset,
                                                                bytes, p);
    if (!test_pages)
      return;
    auto cost = page_time() - start;
    if (!world_buffer(target))
      return;
    test_cost += cost;
    test_bytes += bytes;
    static const unsigned *indices;
    static unsigned count;
    if (target == GL_ELEMENT_ARRAY_BUFFER) {
      indices = (const unsigned *)p;
      count = bytes / 4;
      return;
    }
    if (!indices)
      return;
    for (unsigned i = 0; i + 2 < count; i += 3) {
      auto vertex = [&](unsigned j) {
        unsigned k = indices[i + j] - offset / 32;
        if (k >= (unsigned)bytes / 32)
          exit(6);
        return (const float *)((const unsigned char *)p + k * 32);
      };
      auto a = vertex(0), b = vertex(1), c = vertex(2);
      int cell = (int)((a[0] + 20480) / 8192);
      if (cell >= 0 && cell < 32) {
        test_area |= 1u << cell;
        test_resident |= 1u << cell;
      }
      if (cell == 3) {
        if (a[1] == b[1] && a[1] == c[1])
          ++test_flat;
        if (a[0] == b[0] && a[0] == c[0])
          ++test_walls;
      }
      ++test_faces;
    }
    indices = nullptr;
  }
};

void sample_start(bool watch) {
  sample_waiting = true;
  sample_ready = false;
  test_pages = watch;
}
void page_frame(int frame) {
  if (test_bytes || frame == 59 || frame == 235 || frame == 300)
    fprintf(stderr,
            "\npage %d bytes %u area %x resident %x walls %u flat %u triangles "
            "%u resets %u writes %lld us\n",
            frame, test_bytes, test_area, test_resident, test_walls, test_flat,
            test_faces, test_resets, test_cost / 1000);
  test_bytes = test_area = test_walls = test_flat = test_faces = test_resets =
      0;
  test_cost = 0;
}
