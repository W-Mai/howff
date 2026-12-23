/* SPDX-License-Identifier: GPL-3.0-or-later */
#ifndef HOWFF_GAME_CONTROL_H
#define HOWFF_GAME_CONTROL_H

#include <stdbool.h>
#include <stdint.h>

void howff_control_pad(unsigned port, int fd);
bool howff_control_key(unsigned port, unsigned index, bool pressed);
bool howff_control_hat(unsigned port, int horizontal, int vertical);
uint64_t howff_control_buttons(unsigned port, uint64_t raw);
bool howff_control_axes(unsigned port);
bool howff_load_slot(const char *path, bool backup, bool autoload, int slot);
void howff_control_state_loaded(const char *path, bool success);

#endif
