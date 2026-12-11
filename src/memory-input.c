/* SPDX-License-Identifier: GPL-2.0-or-later */

#include "memory-input.h"

#include <glib/gi18n.h>
#include <string.h>

typedef enum
{
  INPUT_OK,
  INPUT_INVALID,
  INPUT_TOO_LONG
} ParseResult;

static GQuark
input_error_domain (void)
{
  return g_quark_from_static_string ("zt47-memory-input-error");
}

static const gchar *
skip_space (const gchar *text)
{
  while (g_ascii_isspace (*text))
    ++text;
  return text;
}

static void
report_limit (guint limit, GError **error)
{
  g_set_error (error, input_error_domain (), INPUT_TOO_LONG,
               ngettext ("Only %u byte fits from this address.",
                         "Only %u bytes fit from this address.", limit), limit);
}

static ParseResult
append_hex (GByteArray *bytes, const gchar *start, const gchar *end, guint limit)
{
  gboolean prefix = end - start >= 2 && !g_ascii_strncasecmp (start, "0x", 2);
  gboolean suffix = end > start && (end[-1] == 'h' || end[-1] == 'H');
  if (prefix)
    start += 2;
  if (suffix)
    --end;

  gsize digits = end - start;
  if (!digits || digits % 2 || ((prefix || suffix) && digits != 2))
    return INPUT_INVALID;
  if (digits / 2 > limit - bytes->len)
    return INPUT_TOO_LONG;

  while (start < end)
    {
      gint high = g_ascii_xdigit_value (start[0]);
      gint low = g_ascii_xdigit_value (start[1]);
      if (high < 0 || low < 0)
        return INPUT_INVALID;
      guint8 value = (high << 4) | low;
      g_byte_array_append (bytes, &value, 1);
      start += 2;
    }

  return INPUT_OK;
}

static ParseResult
append_decimal (GByteArray *bytes, const gchar *start, const gchar *end, guint limit)
{
  guint number = 0;

  if (start == end)
    return INPUT_INVALID;

  while (start < end)
    {
      if (!g_ascii_isdigit (*start))
        return INPUT_INVALID;
      number = number * 10 + (*start - '0');
      if (number > 255)
        return INPUT_INVALID;
      ++start;
    }

  if (bytes->len == limit)
    return INPUT_TOO_LONG;
  guint8 value = number;
  g_byte_array_append (bytes, &value, 1);
  return INPUT_OK;
}

static GByteArray *
parse_text (const gchar *text, guint limit, GError **error)
{
  gsize length = strlen (text);

  if (length > limit)
    {
      report_limit (limit, error);
      return NULL;
    }
  if (!g_utf8_validate (text, length, NULL))
    {
      g_set_error_literal (error, input_error_domain (), INPUT_INVALID,
                           _("Enter valid UTF-8 text."));
      return NULL;
    }

  GByteArray *bytes = g_byte_array_sized_new (length);
  return g_byte_array_append (bytes, (const guint8 *) text, length);
}

GByteArray *
memory_input_parse (const gchar *text, MemoryInputFormat format,
                    guint limit, GError **error)
{
  if (format != MEMORY_INPUT_TEXT && text)
    text = skip_space (text);
  if (!text || !*text)
    {
      g_set_error_literal (error, input_error_domain (), INPUT_INVALID,
                           _("Enter data to write."));
      return NULL;
    }
  if (format == MEMORY_INPUT_TEXT)
    return parse_text (text, limit, error);
  if (format != MEMORY_INPUT_HEX && format != MEMORY_INPUT_DECIMAL)
    {
      g_set_error_literal (error, input_error_domain (), INPUT_INVALID,
                           _("Select Hexadecimal, Decimal, or Text."));
      return NULL;
    }

  GByteArray *bytes = g_byte_array_new ();
  guint group = 1;
  ParseResult result;

  for (;; ++group)
    {
      const gchar *end = text;
      while (*end && *end != ',' && !g_ascii_isspace (*end))
        ++end;
      result = format == MEMORY_INPUT_HEX
        ? append_hex (bytes, text, end, limit)
        : append_decimal (bytes, text, end, limit);
      if (result != INPUT_OK)
        break;

      text = skip_space (end);
      if (!*text)
        return bytes;
      if (*text == ',')
        text = skip_space (text + 1);
    }

  if (result == INPUT_TOO_LONG)
    report_limit (limit, error);
  else if (format == MEMORY_INPUT_HEX)
    g_set_error (error, input_error_domain (), result,
                 _("Use complete hex byte pairs in group %u, such as 2A or 2AFF."), group);
  else
    g_set_error (error, input_error_domain (), result,
                 _("Enter a decimal byte from 0 through 255 in group %u."), group);
  g_byte_array_unref (bytes);
  return NULL;
}
