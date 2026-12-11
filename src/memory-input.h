/* SPDX-License-Identifier: GPL-2.0-or-later */

#ifndef ZT47_MEMORY_INPUT_H
#define ZT47_MEMORY_INPUT_H

#include <glib.h>

typedef enum
{
  MEMORY_INPUT_HEX,
  MEMORY_INPUT_DECIMAL,
  MEMORY_INPUT_TEXT
} MemoryInputFormat;

/* Return a new nonempty byte array, or NULL and an error on invalid input. */
GByteArray *memory_input_parse (const gchar *text, MemoryInputFormat format,
                                guint limit, GError **error);

#endif
