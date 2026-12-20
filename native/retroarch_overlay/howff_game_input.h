/* SPDX-License-Identifier: GPL-3.0-or-later */
#ifndef HOWFF_GAME_INPUT_H
#define HOWFF_GAME_INPUT_H

#include <stdbool.h>
#include <stdint.h>

enum howff_pad_action
{
   HOWFF_PAD_NONE,
   HOWFF_PAD_TOGGLE,
   HOWFF_PAD_UP,
   HOWFF_PAD_DOWN,
   HOWFF_PAD_CONFIRM,
   HOWFF_PAD_BACK
};

struct howff_game_input
{
   uint64_t held;
   uint64_t consumed;
   bool panel;
   bool locked;
};

struct howff_pad_event
{
   enum howff_pad_action action;
   bool consume;
};

static inline struct howff_pad_event howff_game_button(
      struct howff_game_input *input, unsigned index, bool pressed,
      unsigned fn_index, unsigned x_index, enum howff_pad_action action)
{
   struct howff_pad_event event = { HOWFF_PAD_NONE, false };
   uint64_t bit;
   bool was_held;

   if (index >= 64 || fn_index >= 64 || x_index >= 64)
      return event;
   bit = UINT64_C(1) << index;
   was_held = (input->held & bit) != 0;
   if (!pressed)
   {
      event.consume = (input->consumed & bit) != 0;
      input->held &= ~bit;
      input->consumed &= ~bit;
      return event;
   }

   input->held |= bit;
   if (input->locked)
      input->consumed |= bit;
   else if (!was_held && index == x_index && (input->held & (UINT64_C(1) << fn_index)))
   {
      input->consumed |= bit;
      event.action = HOWFF_PAD_TOGGLE;
   }
   else if (input->panel)
   {
      input->consumed |= bit;
      if (!was_held)
         event.action = action;
   }
   event.consume = (input->consumed & bit) != 0;
   return event;
}

static inline void howff_game_panel(struct howff_game_input *input, bool shown)
{
   if (shown)
      input->consumed |= input->held;
   input->panel = shown;
}

static inline uint64_t howff_game_buttons(const struct howff_game_input *input, uint64_t raw)
{
   return input->panel || input->locked ? 0 : raw & ~input->consumed;
}

#endif
