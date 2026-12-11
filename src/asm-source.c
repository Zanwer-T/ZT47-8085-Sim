/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.

  Modified 2026-12-09 for AZ47 8085 Sim crash recovery.

  GNUSim8085 is free software; you can redistribute it and/or modify
  it under the terms of the GNU General Public License as published by
  the Free Software Foundation; either version 2 of the License, or
  (at your option) any later version.

  GNUSim8085 is distributed in the hope that it will be useful,
  but WITHOUT ANY WARRANTY; without even the implied warranty of
  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
  GNU General Public License for more details.

  You should have received a copy of the GNU General Public License
  along with GNUSim8085; if not, write to the Free Software
  Foundation, Inc., 51 Franklin Street - Fifth Floor, Boston, MA
  02110-1301, USA.
*/

#include "asm-source.h"
#include "asm-err-comm.h"
#include "asm-token.h"
#include "asm-ds-symtable.h"
#include <errno.h>

static gboolean
asm_source_create_listing_buffer (AsmSource *self, const gchar *text)
{
  gchar **lines = g_strsplit (text, "\n", ASM_SOURCE_MAX_LINES + 1);
  guint count = g_strv_length (lines);

  if (count > ASM_SOURCE_MAX_LINES)
    {
      asm_err_comm_send (ASM_SOURCE_MAX_LINES + 1, _("Source has too many lines"), ASM_ERR_ERROR);
      g_strfreev (lines);
      return FALSE;
    }

  for (guint i = 0; i < count; i++)
    self->listing_buffer[i] = g_string_new (lines[i]);
  self->listing_buffer_total = count;
  g_strfreev (lines);
  return TRUE;
}

static gboolean
asm_source_parse_from_listing (AsmSource *self)
{
  gboolean valid = TRUE;

  for (guint i = 0; i < self->listing_buffer_total; i++)
    {
      gchar *line = g_strdup (self->listing_buffer[i]->str);
      gchar *comment = strchr (line, ';');
      if (comment)
        *comment = '\0';
      g_strstrip (line);

      if (*line)
        {
          AsmSourceEntry *entry = asm_source_entry_new (line, i);
          if (entry)
            self->entries[self->entries_total++] = entry;
          else
            valid = FALSE;
        }
      g_free (line);
    }
  return valid;
}

AsmSourceEntry *
asm_source_entry_new (gchar *str, gint line_no)
{
  AsmSourceEntry parsed = { 0 };
  AsmSourceEntry *entry = NULL;
  const gchar *error = NULL;
  AsmTokenizer *tokenizer = asm_tokenizer_new (str);
  gchar *opcode = NULL;
  gchar *operand = NULL;
  gchar *arg1 = NULL;
  gchar *arg2 = NULL;
  gchar *extra = NULL;

  asm_tokenizer_ready (tokenizer);
  opcode = asm_tokenizer_next (tokenizer, ' ');
  if (!opcode)
    {
      error = _("Expected an instruction or directive");
      goto done;
    }

  if (g_str_has_suffix (opcode, ":"))
    {
      gsize length = strlen (opcode) - 1;
      if (length == 0 || length >= sizeof parsed.s_id)
        {
          error = _("Invalid or too long label");
          goto done;
        }
      memcpy (parsed.s_id, opcode, length);
      g_free (opcode);
      opcode = asm_tokenizer_next (tokenizer, ' ');
      if (!opcode)
        {
          error = _("Label should be given to a code line");
          goto done;
        }
    }

  parsed.listing_buffer_line_no = line_no;
  parsed.s_op_id_pseudo = asm_id_pseudo_lookup (opcode);
  if (parsed.s_op_id_pseudo)
    {
      parsed.s_op = parsed.s_op_id_pseudo->op_num;
      parsed.s_opnd_size = parsed.s_op_id_pseudo->user_args;
    }
  else
    {
      IdOpcode *id = asm_id_opcode_lookup (opcode, NULL, NULL);
      if (!id)
        {
          error = _("Invalid instruction or directive");
          goto done;
        }
      if (id->num_args)
        {
          arg1 = asm_tokenizer_next (tokenizer, ',');
          if (id->num_args == 2)
            arg2 = asm_tokenizer_next (tokenizer, ' ');
          if (arg1 && (id->num_args != 2 || arg2))
            id = asm_id_opcode_lookup (opcode, arg1, arg2);
          else
            id = NULL;
          if (!id)
            {
              error = _("Missing or invalid register operand");
              goto done;
            }
        }
      parsed.s_op_id_opcode = id;
      parsed.s_op = id->op_num;
      parsed.b_op = id->op_num;
      parsed.s_opnd_size = id->user_args;
    }

  if (parsed.s_opnd_size)
    {
      operand = asm_tokenizer_next (tokenizer, ' ');
      if (!operand)
        {
          error = _("Missing operand");
          goto done;
        }
      if (strlen (operand) >= sizeof parsed.s_opnd)
        {
          error = _("Operand is too long");
          goto done;
        }
      g_strlcpy (parsed.s_opnd, operand, sizeof parsed.s_opnd);
    }

  extra = asm_tokenizer_next (tokenizer, ' ');
  if (extra)
    {
      error = _("Extra characters in line");
      goto done;
    }

  entry = g_new (AsmSourceEntry, 1);
  *entry = parsed;

done:
  if (error)
    asm_err_comm_send (line_no + 1, error, ASM_ERR_ERROR);
  g_free (extra);
  g_free (arg2);
  g_free (arg1);
  g_free (operand);
  g_free (opcode);
  asm_tokenizer_destroy (tokenizer);
  return entry;
}

AsmSource *
asm_source_new (const gchar *text)
{
  AsmSource *source = g_new0 (AsmSource, 1);
  if (!asm_source_create_listing_buffer (source, text) ||
      !asm_source_parse_from_listing (source))
    {
      asm_source_destroy (source);
      return NULL;
    }
  return source;
}

void
asm_source_entry_destroy (AsmSourceEntry *entry)
{
  g_free (entry);
}

void
asm_source_destroy (AsmSource *src)
{
  for (guint i = 0; i < src->listing_buffer_total; i++)
    g_string_free (src->listing_buffer[i], TRUE);
  for (guint i = 0; i < src->entries_total; i++)
    asm_source_entry_destroy (src->entries[i]);
  g_free (src);
}

gboolean
asm_util_parse_number (const gchar *str, gint *value)
{
  gint base = 10;
  gchar *end;
  gint64 parsed;
  const gchar *end_of_number;

  if (!str || !*str)
    return FALSE;

  end_of_number = str + strlen (str);
  switch (g_ascii_tolower (end_of_number[-1]))
    {
    case 'h': base = 16; end_of_number--; break;
    case 'b': base = 2; end_of_number--; break;
    case 'o': base = 8; end_of_number--; break;
    }
  if (base == 16 ? !g_ascii_isxdigit (str[0]) : !g_ascii_isdigit (str[0]))
    return FALSE;

  errno = 0;
  parsed = g_ascii_strtoll (str, &end, base);
  if (end == str || end != end_of_number || errno == ERANGE ||
      parsed < 0 || parsed > G_MAXINT)
    return FALSE;

  *value = (gint) parsed;
  return TRUE;
}

gboolean
asm_source_parse_value (const gchar *symbol, gint *value)
{
  if (!symbol || !symbol[0])
    return FALSE;
  if (g_ascii_isdigit (symbol[0]))
    return asm_util_parse_number (symbol, value);

  const gchar *sign = strpbrk (symbol, "+-");
  gint offset = 0;
  if (sign && !asm_util_parse_number (sign + 1, &offset))
    return FALSE;
  if (sign && *sign == '-')
    offset = -offset;

  gchar *name = sign ? g_strndup (symbol, sign - symbol) : g_strdup (symbol);
  AsmSymEntry *entry = asm_sym_query (name);
  g_free (name);
  if (!entry)
    return FALSE;

  gint64 parsed = (gint64) GPOINTER_TO_INT (entry->data) + offset;
  if (parsed < G_MININT || parsed > G_MAXINT)
    return FALSE;

  *value = (gint) parsed;
  return TRUE;
}

gboolean
asm_source_entry_parse_operand (AsmSourceEntry *entry, gint *value)
{
  return asm_source_parse_value (entry->s_opnd, value);
}

gboolean
asm_source_entry_get_size (AsmSourceEntry *entry, gint *size)
{
  *size = 0;
  if (entry->s_op < 256)
    *size = entry->s_opnd_size + 1;
  else if (entry->s_op == ID_PSEUDO_DB)
    {
      *size = 1;
      for (const gchar *p = entry->s_opnd; *p; p++)
        if (*p == ',')
          (*size)++;
    }
  else if (entry->s_op == ID_PSEUDO_DS)
    return asm_source_entry_parse_operand (entry, size);

  return TRUE;
}
