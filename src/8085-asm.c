/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.

  Modified 2026-12-09 for AZ47 8085 Sim.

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

#include "8085-asm.h"
#include "8085-link.h"
#include "gui-list-message.h"

void
eef_asm_init (void)
{
  gui_list_message_clear ();
}

static gboolean
compile_source (const gchar *text, gint load_address,
                AsmSource **source, EefMemBlock **block)
{
  *source = NULL;
  *block = NULL;
  if (load_address < 0 || load_address > EEF_ADDR_T_MAX)
    {
      asm_err_comm_send (0, _("Load address must be between 0000H and FFFFH"), ASM_ERR_ERROR);
      return FALSE;
    }

  AsmSource *parsed = asm_source_new (text);
  if (!parsed)
    return FALSE;

  if (asm_gensym_generate (parsed, load_address))
    *block = asm_genobj_generate (parsed, load_address);

  if (!*block)
    {
      asm_source_destroy (parsed);
      return FALSE;
    }

  *source = parsed;
  return TRUE;
}

static guint
publish_diagnostics (GArray *diagnostics)
{
  guint errors = 0;
  for (guint i = 0; i < diagnostics->len; i++)
    {
      const AsmDiagnostic *item = &g_array_index (diagnostics, AsmDiagnostic, i);
      gui_list_message_add (item->message, item->line, item->type);
      if (item->type == ASM_ERR_ERROR)
        errors++;
    }
  g_array_unref (diagnostics);
  return errors;
}

guint
eef_asm_validate (const gchar *text, gint load_address)
{
  AsmSource *source;
  EefMemBlock *block;

  eef_asm_init ();
  asm_err_comm_begin ();
  GHashTable *live_symbols = asm_sym_exchange (NULL);
  gboolean valid = compile_source (text, load_address, &source, &block);
  g_hash_table_destroy (asm_sym_exchange (live_symbols));
  if (valid)
    {
      asm_source_destroy (source);
      eef_mem_block_delete (block, TRUE);
    }
  return publish_diagnostics (asm_err_comm_finish ());
}

gint
eef_asm_find_instruction (const AsmSource *source, gint line)
{
  for (guint i = 0; i < source->entries_total; i++)
    {
      const AsmSourceEntry *entry = source->entries[i];
      if (entry->s_op < 256 && entry->listing_buffer_line_no == line)
        return entry->address;
    }
  return -1;
}

static gboolean
assemble (const gchar *text, gint load_address, gint line,
          AsmSource **source, EefMemBlock **block, eef_addr_t *destination)
{
  asm_err_comm_begin ();
  GHashTable *live_symbols = asm_sym_exchange (NULL);
  gboolean valid = compile_source (text, load_address, source, block);

  if (valid && destination)
    {
      gint address = eef_asm_find_instruction (*source, line);
      if (address >= 0)
        *destination = address;
      else
        {
          asm_err_comm_send (line + 1, _("This line has no executable instruction."),
                             ASM_ERR_ERROR);
          asm_source_destroy (*source);
          eef_mem_block_delete (*block, TRUE);
          *source = NULL;
          *block = NULL;
          valid = FALSE;
        }
    }

  if (valid)
    {
      if (live_symbols)
        g_hash_table_destroy (live_symbols);
      eef_link_clear ();
      for (guint i = 0; i < (*source)->entries_total; i++)
        {
          const AsmSourceEntry *entry = (*source)->entries[i];
          if (entry->s_op < 256)
            eef_link_add (entry->address, entry->listing_buffer_line_no);
        }
      eef_load_mem_block (*block);
      asm_err_comm_send (0, _("Program assembled successfully"), ASM_ERR_MESSAGE);
    }
  else
    g_hash_table_destroy (asm_sym_exchange (live_symbols));

  publish_diagnostics (asm_err_comm_finish ());
  return valid;
}

gboolean
eef_asm_assemble (const gchar *text, gint load_address,
                  AsmSource **source, EefMemBlock **block)
{
  return assemble (text, load_address, -1, source, block, NULL);
}

gboolean
eef_asm_assemble_to_cursor (const gchar *text, gint load_address, gint line,
                            AsmSource **source, EefMemBlock **block,
                            eef_addr_t *destination)
{
  return assemble (text, load_address, line, source, block, destination);
}
