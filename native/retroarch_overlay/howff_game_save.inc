/* SPDX-License-Identifier: GPL-3.0-or-later */

#include <errno.h>
#include <fcntl.h>
#include <unistd.h>

#if defined(HAVE_SCREENSHOTS) && defined(HAVE_RPNG)
static void howff_write_state_thumbnail(const char *state, int directory)
{
   char target[PATH_MAX_LENGTH];
   char temporary[PATH_MAX_LENGTH];
   video_driver_state_t *video = video_state_get_ptr();
   int length = snprintf(target, sizeof(target), "%s.png", state);
   int fd;
   bool published = false;
   if (length < 0 || (size_t)length >= sizeof(target))
      return;
   length = snprintf(temporary, sizeof(temporary), "%s.howff.XXXXXX", target);
   if (length < 0 || (size_t)length >= sizeof(temporary))
      return;
   /* The cached software frame precedes GLES overlay composition. A GPU
    * viewport readback could include the menu, so only use a core frame here. */
   if (config_get_ptr()->bools.savestate_thumbnail_enable && video->frame_cache_data
         && video->frame_cache_data != RETRO_HW_FRAME_BUFFER_VALID
         && !video_driver_is_hw_context() && video->frame_cache_width && video->frame_cache_height
         && (fd = mkstemp(temporary)) >= 0)
   {
      if (take_screenshot(NULL, temporary, true, false, true, false)
            && fsync(fd) == 0 && rename(temporary, target) == 0)
         published = true;
      close(fd);
      if (!published)
         unlink(temporary);
   }
   /* A previous preview must never label this newly written state. */
   if (published || unlink(target) == 0)
      fsync(directory);
}
#endif

/* Uses the frontend's existing RASTATE serializer and publishes a complete
 * state to the source directory before reporting success. */
bool howff_write_state(const char *target)
{
   char temporary[PATH_MAX_LENGTH];
   char parent[PATH_MAX_LENGTH];
   char *separator;
   int directory = -1;
   int descriptor = -1;
   bool committed = false;
   void *payload = NULL;
   size_t size;
   size_t offset = 0;
   int count;

   if (!target || target[0] != '/' || !core_info_current_supports_savestate())
      return false;
   if (strlcpy(parent, target, sizeof(parent)) >= sizeof(parent))
      return false;
   separator = strrchr(parent, '/');
   if (!separator || separator == parent || !separator[1])
      return false;
   *separator = '\0';
   directory = open(parent, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
   if (directory < 0)
      return false;

   size = core_serialize_size();
   if (!size || size > 256 * 1024 * 1024)
      goto finish;
   payload = content_get_serialized_data(&size);
   if (!payload || !size || size > 256 * 1024 * 1024)
      goto finish;
   count = snprintf(temporary, sizeof(temporary), "%s.howff.XXXXXX", target);
   if (count < 0 || (size_t)count >= sizeof(temporary))
      goto finish;
   descriptor = mkstemp(temporary);
   if (descriptor < 0)
      goto finish;

   while (offset < size)
   {
      ssize_t written = write(descriptor, (const uint8_t*)payload + offset, size - offset);
      if (written < 0 && errno == EINTR)
         continue;
      if (written <= 0)
         goto finish;
      offset += (size_t)written;
   }
   if (fsync(descriptor) == 0 && rename(temporary, target) == 0)
   {
      committed = fsync(directory) == 0;
#if defined(HAVE_SCREENSHOTS) && defined(HAVE_RPNG)
      if (committed)
         howff_write_state_thumbnail(target, directory);
#endif
   }

finish:
   if (descriptor >= 0)
   {
      close(descriptor);
      if (!committed)
         unlink(temporary);
   }
   close(directory);
   free(payload);
   return committed;
}
