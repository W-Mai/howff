/* SPDX-License-Identifier: GPL-3.0-or-later */
#include <encodings/crc32.h>
#include <pthread.h>
#include <sys/stat.h>
#if defined(HAVE_RPNG)
#include <formats/rpng.h>
#endif

#define HOWFF_MAX_STATE (64u * 1024 * 1024)
#define HOWFF_INTERVAL_US INT64_C(60000000)

struct howff_capture {
   char directory[PATH_MAX_LENGTH];
   uint64_t sequence;
   void *data;
   size_t bytes;
   uint32_t *pixels;
   unsigned width, height;
};

static pthread_t howff_writer;
static bool howff_started, howff_room, howff_connected, howff_writing;
static uint64_t howff_sequence;
static int64_t howff_next;
static pthread_mutex_t howff_io = PTHREAD_MUTEX_INITIALIZER;

static bool howff_blob(const char *path, const void *data, size_t size)
{
   char temp[PATH_MAX_LENGTH];
   size_t done = 0;
   int fd;
   bool ok = false;
   int n = snprintf(temp, sizeof(temp), "%s.XXXXXX", path);
   if (n < 0 || (size_t)n >= sizeof(temp) || (fd = mkstemp(temp)) < 0)
      return false;
   while (done < size)
   {
      ssize_t count = write(fd, (const uint8_t*)data + done, size - done);
      if (count < 0 && errno == EINTR)
         continue;
      if (count <= 0)
         break;
      done += (size_t)count;
   }
   ok = done == size && fsync(fd) == 0;
   if (close(fd) || !ok || rename(temp, path))
   {
      unlink(temp);
      return false;
   }
   return true;
}

static void howff_free_capture(struct howff_capture *job)
{
   free(job->data);
   free(job->pixels);
   free(job);
}

/* The worker only accesses owned data. The commit record is the publication point. */
static void *howff_publish(void *arg)
{
   struct howff_capture *job = (struct howff_capture*)arg;
   char path[PATH_MAX_LENGTH], meta[160];
   unsigned slot = job->sequence & 1;
   bool photo = false;
   int n;
   int fd = open(job->directory, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
   if (fd < 0)
      goto end;
   snprintf(path, sizeof(path), "%s/%u.json", job->directory, slot);
   if ((unlink(path) && errno != ENOENT) || fsync(fd))
      goto end;
   snprintf(path, sizeof(path), "%s/%u.state", job->directory, slot);
   if (!howff_blob(path, job->data, job->bytes))
      goto end;
   snprintf(path, sizeof(path), "%s/%u.state.png", job->directory, slot);
   unlink(path);
#if defined(HAVE_RPNG)
   if (job->pixels)
   {
      char temp[PATH_MAX_LENGTH];
      int image;
      snprintf(temp, sizeof(temp), "%s/image.XXXXXX", job->directory);
      image = mkstemp(temp);
      if (image >= 0)
      {
         photo = rpng_save_image_argb(temp, job->pixels, job->width, job->height,
               job->width * sizeof(uint32_t)) && !fsync(image) && !rename(temp, path);
         close(image);
         if (!photo)
            unlink(temp);
      }
   }
#endif
   if (fsync(fd))
      goto end;
   n = snprintf(meta, sizeof(meta),
         "{\"sequence\":%llu,\"bytes\":%zu,\"crc\":%u,\"photo\":%s}",
         (unsigned long long)job->sequence, job->bytes,
         (unsigned)encoding_crc32(0, (const uint8_t*)job->data, job->bytes),
         photo ? "true" : "false");
   snprintf(path, sizeof(path), "%s/%u.json", job->directory, slot);
   if (n > 0 && (size_t)n < sizeof(meta) && howff_blob(path, meta, n) && !fsync(fd))
      howff_sequence = job->sequence;
end:
   if (fd >= 0)
      close(fd);
   howff_free_capture(job);
   pthread_mutex_lock(&howff_io);
   howff_writing = false;
   pthread_mutex_unlock(&howff_io);
   return NULL;
}

static void howff_copy_frame(struct howff_capture *job)
{
#if defined(HAVE_RPNG)
   video_driver_state_t *v = video_state_get_ptr();
   unsigned x, y, w = v->frame_cache_width, h = v->frame_cache_height;
   bool rgb32 = v->pix_fmt == RETRO_PIXEL_FORMAT_XRGB8888;
   if (!v->frame_cache_data || v->frame_cache_data == RETRO_HW_FRAME_BUFFER_VALID
         || video_driver_is_hw_context() || !w || !h || w > 2048 || h > 2048
         || v->frame_cache_pitch < (rgb32 ? 4u : 2u) * w
         || (!rgb32 && v->pix_fmt != RETRO_PIXEL_FORMAT_RGB565))
      return;
   job->pixels = (uint32_t*)malloc(w * h * sizeof(uint32_t));
   if (!job->pixels)
      return;
   job->width = w;
   job->height = h;
   for (y = 0; y < h; y++)
   {
      const uint8_t *row = (const uint8_t*)v->frame_cache_data + y * v->frame_cache_pitch;
      for (x = 0; x < w; x++)
      {
         uint32_t rgb;
         if (rgb32)
            memcpy(&rgb, row + x * 4, 4);
         else
         {
            uint16_t c;
            memcpy(&c, row + x * 2, 2);
            rgb = ((c & 0xf800u) << 8) | ((c & 0x7e0u) << 5) | ((c & 31u) << 3);
            rgb |= (rgb >> 5) & 0x070007u;
            rgb |= (rgb >> 6) & 0x000300u;
         }
         job->pixels[y * w + x] = rgb | 0xff000000u;
      }
   }
#else
   (void)job;
#endif
}

static void howff_capture_frame(void)
{
   struct howff_capture *job;
   size_t size;
   const char *dir = getenv("HOWFF_CHECKPOINT_DIR");
   if (!dir || dir[0] != '/' || strlen(dir) + 32 >= PATH_MAX_LENGTH
         || !core_info_current_supports_savestate())
      return;
   if (howff_started)
   {
      bool busy;
      pthread_mutex_lock(&howff_io);
      busy = howff_writing;
      pthread_mutex_unlock(&howff_io);
      if (busy)
         return;
      pthread_join(howff_writer, NULL);
      howff_started = false;
   }
   size = core_serialize_size();
   if (!size || size > HOWFF_MAX_STATE)
      return;
   job = (struct howff_capture*)calloc(1, sizeof(*job));
   if (!job)
      return;
   strcpy(job->directory, dir);
   job->sequence = howff_sequence + 1;
   job->data = content_get_serialized_data(&size);
   job->bytes = size;
   if (!job->data || size < 16 || size > HOWFF_MAX_STATE)
   {
      howff_free_capture(job);
      return;
   }
   howff_copy_frame(job);
   howff_writing = true;
   if (pthread_create(&howff_writer, NULL, howff_publish, job))
   {
      howff_writing = false;
      howff_free_capture(job);
   }
   else
      howff_started = true;
}

bool howff_checkpoint_open(void)
{
   const char *seq = getenv("HOWFF_CHECKPOINT_SEQUENCE");
   const char *path = getenv("HOWFF_CHECKPOINT_LOAD");
   const char *crc = getenv("HOWFF_CHECKPOINT_CRC");
   struct stat st;
   uint8_t *data;
   size_t offset = 0;
   int fd;
   bool ok = false;
   howff_next = 0;
   howff_room = getenv("HOWFF_CHECKPOINT_HOST") != NULL;
   howff_connected = false;
   howff_sequence = seq ? strtoull(seq, NULL, 10) : 0;
   if (!path)
      return true;
   if (!crc || (fd = open(path, O_RDONLY | O_NOFOLLOW | O_CLOEXEC)) < 0)
      return false;
   if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size < 16
         || st.st_size > HOWFF_MAX_STATE || !(data = (uint8_t*)malloc(st.st_size)))
   {
      close(fd);
      return false;
   }
   while (offset < (size_t)st.st_size)
   {
      ssize_t n = read(fd, data + offset, st.st_size - offset);
      if (n < 0 && errno == EINTR)
         continue;
      if (n <= 0)
         break;
      offset += (size_t)n;
   }
   close(fd);
   if (offset == (size_t)st.st_size && !memcmp(data, "RASTATE", 7)
         && encoding_crc32(0, data, offset) == strtoul(crc, NULL, 10))
      ok = content_deserialize_state(data, offset);
   free(data);
   return ok;
}

void howff_checkpoint_tick(int64_t now, bool online, bool host_connected, bool allowed)
{
   if (!allowed || !getenv("HOWFF_CHECKPOINT_DIR") || online != howff_room
         || (howff_room && !host_connected))
   {
      if (allowed && howff_connected)
         howff_capture_frame();
      howff_next = 0;
      howff_connected = false;
      return;
   }
   howff_connected = howff_room;
   if (!howff_next)
      howff_next = now + HOWFF_INTERVAL_US;
   else if (now >= howff_next)
   {
      howff_next = now + HOWFF_INTERVAL_US;
      howff_capture_frame();
   }
}

void howff_checkpoint_close(void)
{
   if (howff_connected)
      howff_capture_frame();
   if (howff_started)
      pthread_join(howff_writer, NULL);
   howff_started = false;
   howff_connected = false;
}
