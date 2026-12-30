#include "large-pages.inc"
unsigned sample_draws, sample_vertices;

template <> struct Shim<I_glDrawArrays, void(GLenum, GLint, GLsizei)> {
  static void API call(GLenum mode, GLint first, GLsizei n) {
    ++sample_draws;
    sample_vertices += n;
    ((decltype(&glDrawArrays))real[I_glDrawArrays])(mode, first, n);
  }
};

template <>
struct Shim<I_glDrawElements, void(GLenum, GLsizei, GLenum, const GLvoid *)> {
  static void API call(GLenum mode, GLsizei n, GLenum type, const GLvoid *p) {
    ++sample_draws;
    sample_vertices += n;
    ((decltype(&glDrawElements))real[I_glDrawElements])(mode, n, type, p);
    if (sample_waiting && sample_ready &&
        world_buffer(GL_ELEMENT_ARRAY_BUFFER) && world_buffer(GL_ARRAY_BUFFER))
      sample_waiting = false;
  }
};
