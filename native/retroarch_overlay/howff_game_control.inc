/* SPDX-License-Identifier: GPL-3.0-or-later */
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <unistd.h>

#include "howff_game_control.h"
#include "howff_game_input.h"

/* The session owner passes a connected local stream to the two processes. */
static int howff_control_fd = -1;
static bool howff_control_initialized;
static bool howff_control_paired;
static bool howff_control_power;
static bool howff_control_paused_game;
static bool howff_control_hat_held;
static int howff_control_joypad = -1;
static int howff_control_builtin = -1;
static struct howff_game_input howff_control_input;
static uint8_t howff_control_request[7];
static size_t howff_control_request_len;
static char howff_control_load_path[PATH_MAX_LENGTH];
static uint32_t howff_control_load_id;

extern bool howff_write_state(const char *target);

static void howff_control_update_pause(void)
{
   bool blocked = howff_control_input.panel || howff_control_input.locked;
   if (blocked && !howff_control_paired
         && !(runloop_state_get_ptr()->flags & RUNLOOP_FLAG_PAUSED))
   {
      command_event(CMD_EVENT_PAUSE, NULL);
      howff_control_paused_game =
            (runloop_state_get_ptr()->flags & RUNLOOP_FLAG_PAUSED) != 0;
   }
   if (!blocked && howff_control_paused_game)
   {
      command_event(CMD_EVENT_UNPAUSE, NULL);
      howff_control_paused_game = false;
   }
}

static void howff_control_set_panel(bool open)
{
   howff_game_panel(&howff_control_input, open);
   howff_control_update_pause();
}

static void howff_control_set_lock(bool locked)
{
   howff_control_input.locked = locked;
   if (locked)
      howff_control_input.consumed |= howff_control_input.held;
   howff_control_update_pause();
}

static void howff_control_disconnect(void)
{
   if (howff_control_fd >= 0)
      close(howff_control_fd);
   howff_control_fd = -1;
   howff_control_set_lock(false);
   howff_control_set_panel(false);
}

static void howff_control_init(void)
{
   struct sockaddr_storage address;
   socklen_t size = sizeof(address);
   const char *value = getenv("HOWFF_GAME_CONTROL_FD");
   char *end;
   long fd;
   if (!value || !*value)
      return;
   fd = strtol(value, &end, 10);
   if (*end || fd < 3 || fd > INT_MAX ||
         getpeername((int)fd, (struct sockaddr*)&address, &size) != 0 ||
         address.ss_family != AF_UNIX)
      return;
   if (fcntl((int)fd, F_SETFD, FD_CLOEXEC) < 0)
      return;
   value = getenv("HOWFF_GAME_PAIRED");
   howff_control_paired = value && !strcmp(value, "1");
   value = getenv("HOWFF_GAME_POWER");
   howff_control_power = value && !strcmp(value, "1");
   if (howff_control_power)
      howff_control_joypad = howff_control_builtin;
   howff_control_fd = (int)fd;
}

static bool howff_control_post(char key)
{
   ssize_t sent = send(howff_control_fd, &key, 1, MSG_DONTWAIT | MSG_NOSIGNAL);
   if (sent == 1)
      return true;
   if (sent < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR))
      return false;
   howff_control_disconnect();
   return false;
}

static void howff_control_state_result(uint32_t id, bool success)
{
   uint8_t message[] = {
      'r', (uint8_t)id, (uint8_t)(id >> 8), (uint8_t)(id >> 16),
      (uint8_t)(id >> 24), success ? 1 : 0
   };
   if (howff_control_fd >= 0
         && send(howff_control_fd, message, sizeof(message),
            MSG_DONTWAIT | MSG_NOSIGNAL) != (ssize_t)sizeof(message))
      howff_control_disconnect();
}

void howff_control_state_loaded(const char *path, bool success)
{
   if (!*howff_control_load_path || strcmp(path, howff_control_load_path))
      return;
   *howff_control_load_path = '\0';
   howff_control_state_result(howff_control_load_id, success);
}

static void howff_control_state(void)
{
   uint8_t *data = howff_control_request;
   uint32_t id   = (uint32_t)data[1] | (uint32_t)data[2] << 8
      | (uint32_t)data[3] << 16 | (uint32_t)data[4] << 24;
   int slot      = (int16_t)((unsigned)data[5] | (unsigned)data[6] << 8);
   char path[PATH_MAX_LENGTH];
   struct stat info;
   bool exists;
   if (howff_control_paired || !howff_control_input.panel || slot < -3 || slot > 999
         || *howff_control_load_path)
   {
      howff_control_state_result(id, false);
      return;
   }
   if (slot < -1)
   {
      /* The guard resolves history order to a verified physical generation. */
      int n;
      const char *dir = getenv("HOWFF_CHECKPOINT_DIR");
      if (data[0] != 'L' || !dir || dir[0] != '/'
            || (n = snprintf(path, sizeof(path), "%s/%d.state", dir, -2 - slot)) < 0
            || (size_t)n >= sizeof(path))
      {
         howff_control_state_result(id, false);
         return;
      }
   }
   else if (!runloop_get_savestate_path(path, sizeof(path), slot))
   {
      howff_control_state_result(id, false);
      return;
   }
   exists = lstat(path, &info) == 0 && S_ISREG(info.st_mode);
   if (data[0] == 'I')
      howff_control_state_result(id, exists);
   else if (data[0] == 'S')
      howff_control_state_result(id, slot >= 0 && howff_write_state(path));
   else
   {
      if (exists && howff_load_slot(path, false, false, slot))
      {
         strlcpy(howff_control_load_path, path, sizeof(howff_control_load_path));
         howff_control_load_id = id;
      }
      else
         howff_control_state_result(id, false);
   }
}

void howff_control_pad(unsigned port, int fd)
{
   struct stat builtin, attached;
   if (stat("/dev/input/by-path/platform-odroidgo3-joypad-event-joystick", &builtin) == 0
         && fstat(fd, &attached) == 0 && builtin.st_rdev == attached.st_rdev)
   {
      howff_control_builtin = (int)port;
      if (howff_control_power)
         howff_control_joypad = (int)port;
   }
}

static void howff_control_pad_edge(unsigned index, bool pressed)
{
   uint8_t message[] = { 'e', (uint8_t)index, pressed ? 1 : 0 };
   if (send(howff_control_fd, message, sizeof(message),
            MSG_DONTWAIT | MSG_NOSIGNAL) != (ssize_t)sizeof(message))
      howff_control_disconnect();
}

bool howff_control_key(unsigned port, unsigned index, bool pressed)
{
   static const char messages[] = {
      [HOWFF_PAD_UP] = 'u', [HOWFF_PAD_DOWN] = 'd',
      [HOWFF_PAD_CONFIRM] = 'a', [HOWFF_PAD_BACK] = 'b'
   };
   struct howff_pad_event event;
   enum howff_pad_action action = HOWFF_PAD_NONE;
   if (howff_control_fd < 0)
      return false;
   if (howff_control_joypad >= 0 && howff_control_joypad != (int)port)
      return howff_control_input.locked;
   if (index == 16 && pressed && howff_control_joypad < 0)
      howff_control_joypad = (int)port;
   if (howff_control_joypad != (int)port)
      return false;
   if (index == 1)
      action = HOWFF_PAD_CONFIRM;
   else if (index == 0)
      action = HOWFF_PAD_BACK;
   else if (index == 8)
      action = HOWFF_PAD_UP;
   else if (index == 9)
      action = HOWFF_PAD_DOWN;
   if (howff_control_power && index < 64
         && pressed != ((howff_control_input.held & (UINT64_C(1) << index)) != 0))
      howff_control_pad_edge(index, pressed);
   event = howff_game_button(&howff_control_input, index, pressed, 16, 2, action);
   if (event.action == HOWFF_PAD_TOGGLE)
   {
      char key = howff_control_input.panel ? 'x' : 'o';
      if (howff_control_post(key) && key == 'o')
         howff_control_set_panel(true);
   }
   else if (event.action != HOWFF_PAD_NONE && messages[event.action])
      howff_control_post(messages[event.action]);
   return event.consume;
}

bool howff_control_hat(unsigned port, int horizontal, int vertical)
{
   if (howff_control_input.locked)
      return true;
   if (howff_control_joypad != (int)port)
      return false;
   if (!horizontal && !vertical)
      howff_control_hat_held = false;
   else if (howff_control_input.panel && !howff_control_hat_held)
   {
      howff_control_hat_held = true;
      if (vertical)
         howff_control_post(vertical < 0 ? 'u' : 'd');
   }
   return howff_control_input.panel || howff_control_hat_held;
}

uint64_t howff_control_buttons(unsigned port, uint64_t raw)
{
   if (howff_control_input.locked)
      return 0;
   return howff_control_joypad == (int)port
      ? howff_game_buttons(&howff_control_input, raw) : raw;
}

bool howff_control_axes(unsigned port)
{
   return howff_control_input.locked
      || (howff_control_joypad == (int)port && howff_control_input.panel);
}

static void howff_control_poll(void)
{
   unsigned index;
   if (!howff_control_initialized)
   {
      howff_control_initialized = true;
      howff_control_init();
      if (howff_control_fd >= 0 && !howff_control_paired)
         howff_control_post('v');
   }
   if (howff_control_fd < 0)
      return;
   for (index = 0; index < 16; ++index)
   {
      char action;
      ssize_t count = recv(howff_control_fd, &action, 1, MSG_DONTWAIT);
      if (count < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR))
         return;
      if (count <= 0)
      {
         howff_control_disconnect();
         return;
      }
      if (howff_control_request_len || action == 'S' || action == 'L' || action == 'I')
      {
         howff_control_request[howff_control_request_len++] = (uint8_t)action;
         if (howff_control_request_len == sizeof(howff_control_request))
         {
            howff_control_request_len = 0;
            howff_control_state();
         }
      }
      else if (action == 'h')
         howff_control_set_panel(false);
      else if (action == 'P' || action == 'R')
         howff_control_set_lock(action == 'P');
      else if (action == 'q' && howff_control_input.panel && !howff_control_input.locked)
         command_event(CMD_EVENT_QUIT, NULL);
   }
}
