/* SPDX-License-Identifier: GPL-3.0-or-later */

/* Included by RetroArch's GLES GL2 driver after gl2_draw_texture(). */
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#define HOWFF_OVERLAY_MAGIC UINT32_C(0x314f5748)
#define HOWFF_OVERLAY_MAX_SIDE UINT32_C(1280)

struct howff_overlay_frame
{
   uint32_t magic;
   uint32_t width;
   uint32_t height;
   uint32_t submitted;
   uint32_t consumed;
   uint32_t consumer;
   uint32_t visible;
   uint32_t rect[4];
   uint32_t presented;
   uint8_t pixels[];
};

typedef char howff_overlay_header_size[
      offsetof(struct howff_overlay_frame, pixels) == 48 ? 1 : -1];

struct howff_overlay
{
   struct howff_overlay_frame *frame;
   size_t length;
   uint8_t *scratch;
   GLuint texture;
   uint32_t drawn;
};

static void howff_gl2_overlay_release(gl2_t *gl)
{
   struct howff_overlay *overlay = gl->howff_overlay;
   if (!overlay)
      return;
   if (overlay->texture)
      glDeleteTextures(1, &overlay->texture);
   __atomic_store_n(&overlay->frame->presented, 0, __ATOMIC_RELEASE);
   munmap(overlay->frame, overlay->length);
   free(overlay->scratch);
   free(overlay);
   gl->howff_overlay = NULL;
}

static void howff_gl2_overlay_attach(gl2_t *gl)
{
   int fd;
   struct stat info;
   size_t length;
   struct howff_overlay_frame *frame;
   struct howff_overlay *overlay;
   const char *path = getenv("HOWFF_GAME_SURFACE");
   if (!path || !*path)
      return;
   fd = open(path, O_RDWR | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
   if (fd < 0)
      return;
   if (fstat(fd, &info) < 0 || !S_ISREG(info.st_mode)
         || info.st_uid != geteuid() || (info.st_mode & 077)
         || info.st_size < (off_t)sizeof(*frame)
         || info.st_size > (off_t)(sizeof(*frame)
               + HOWFF_OVERLAY_MAX_SIDE * HOWFF_OVERLAY_MAX_SIDE * 4))
   {
      close(fd);
      return;
   }
   length = (size_t)info.st_size;
   frame = mmap(NULL, length, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
   close(fd);
   if (frame == MAP_FAILED)
      return;
   if (__atomic_load_n(&frame->magic, __ATOMIC_ACQUIRE) != HOWFF_OVERLAY_MAGIC
         || !frame->width || !frame->height
         || frame->width > HOWFF_OVERLAY_MAX_SIDE
         || frame->height > HOWFF_OVERLAY_MAX_SIDE
         || length != sizeof(*frame) + frame->width * frame->height * 4)
   {
      munmap(frame, length);
      return;
   }
   overlay = calloc(1, sizeof(*overlay));
   if (!overlay)
   {
      munmap(frame, length);
      return;
   }
   overlay->scratch = malloc(length - sizeof(*frame));
   if (!overlay->scratch)
   {
      free(overlay);
      munmap(frame, length);
      return;
   }
   overlay->frame = frame;
   overlay->length = length;
   gl->howff_overlay = overlay;
   __atomic_add_fetch(&frame->consumer, 1, __ATOMIC_RELEASE);
}

static void howff_gl2_overlay_upload(gl2_t *gl, struct howff_overlay *overlay)
{
   GLint unpack;
   struct howff_overlay_frame *frame = overlay->frame;
   uint32_t generation = __atomic_load_n(&frame->submitted, __ATOMIC_ACQUIRE);
   if (!generation || generation == __atomic_load_n(&frame->consumed, __ATOMIC_RELAXED))
      return;

   glGetIntegerv(GL_UNPACK_ALIGNMENT, &unpack);
   glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
   if (!overlay->texture)
   {
      glGenTextures(1, &overlay->texture);
      glBindTexture(GL_TEXTURE_2D, overlay->texture);
      glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
      glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
      glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
      glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
      glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, frame->width, frame->height,
            0, GL_RGBA, GL_UNSIGNED_BYTE, frame->pixels);
   }
   else
   {
      uint32_t x = frame->rect[0];
      uint32_t y = frame->rect[1];
      uint32_t width = frame->rect[2];
      uint32_t height = frame->rect[3];
      if (x < frame->width && y < frame->height
            && width && width <= frame->width - x
            && height && height <= frame->height - y)
      {
         size_t stride = frame->width * 4;
         const uint8_t *pixels = frame->pixels + y * stride + x * 4;
         if (width < frame->width)
         {
            uint32_t row;
            size_t bytes = width * 4;
            for (row = 0; row < height; ++row)
               memcpy(overlay->scratch + row * bytes, pixels + row * stride, bytes);
            pixels = overlay->scratch;
         }
         glBindTexture(GL_TEXTURE_2D, overlay->texture);
         glTexSubImage2D(GL_TEXTURE_2D, 0, x, y, width, height,
               GL_RGBA, GL_UNSIGNED_BYTE, pixels);
      }
   }
   glPixelStorei(GL_UNPACK_ALIGNMENT, unpack);
   glBindTexture(GL_TEXTURE_2D, gl->texture[gl->tex_index]);
   __atomic_store_n(&frame->consumed, generation, __ATOMIC_RELEASE);
}

static void howff_gl2_overlay_draw(gl2_t *gl)
{
   struct howff_overlay *overlay;
   GLuint menu_texture;
   float menu_alpha;
   bool menu_fullscreen;
   if (!gl->howff_overlay_checked)
   {
      gl->howff_overlay_checked = true;
      howff_gl2_overlay_attach(gl);
   }
   overlay = gl->howff_overlay;
   if (!overlay)
      return;
   howff_gl2_overlay_upload(gl, overlay);
   if (!overlay->texture || !__atomic_load_n(&overlay->frame->visible, __ATOMIC_ACQUIRE))
      return;

   menu_texture = gl->menu_texture;
   menu_alpha = gl->menu_texture_alpha;
   menu_fullscreen = (gl->flags & GL2_FLAG_MENU_TEXTURE_FULLSCREEN) != 0;
   gl->menu_texture = overlay->texture;
   gl->menu_texture_alpha = 1.0f;
   gl->flags |= GL2_FLAG_MENU_TEXTURE_FULLSCREEN;
   gl2_draw_texture(gl);
   gl->menu_texture = menu_texture;
   gl->menu_texture_alpha = menu_alpha;
   if (!menu_fullscreen)
      gl->flags &= ~GL2_FLAG_MENU_TEXTURE_FULLSCREEN;
   glBindTexture(GL_TEXTURE_2D, gl->texture[gl->tex_index]);
   overlay->drawn = __atomic_load_n(&overlay->frame->consumed, __ATOMIC_RELAXED);
}

static void howff_gl2_overlay_presented(gl2_t *gl)
{
   struct howff_overlay *overlay = gl->howff_overlay;
   if (overlay && overlay->drawn)
   {
      if (__atomic_load_n(&overlay->frame->presented, __ATOMIC_RELAXED) != overlay->drawn)
         __atomic_store_n(&overlay->frame->presented, overlay->drawn, __ATOMIC_RELEASE);
      overlay->drawn = 0;
   }
}
