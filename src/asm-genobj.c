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

#include "asm-genobj.h"
#include "asm-err-comm.h"
#include "8085.h"

#define ASM_GENOBJ_INIT_BYTES 500

static gboolean
add_numbers_to_block (const gchar *operand, EefMemBlock *block)
{
  gchar **values = g_strsplit (operand, ",", -1);
  gboolean valid = TRUE;

  for (gchar **item = values; *item; item++)
    {
      gint value;
      if (!asm_source_parse_value (*item, &value) ||
          value < -128 || value > EEF_DATA_T_MAX)
        {
          valid = FALSE;
          break;
        }
      eef_mem_block_grow (block, value);
    }
  g_strfreev (values);
  return valid;
}

EefMemBlock *
asm_genobj_generate (AsmSource *src, gint start_address)
{
  EefMemBlock *block = eef_mem_block_new (ASM_GENOBJ_INIT_BYTES);
  gboolean valid = TRUE;
  eef_mem_block_set_start_addr (block, start_address);

  for (guint i = 0; i < src->entries_total; i++)
    {
      AsmSourceEntry *entry = src->entries[i];
      gint line = entry->listing_buffer_line_no + 1;

      if (entry->s_op == ID_PSEUDO_DS)
        {
          eef_mem_block_grow_n (block, 0, entry->size);
          continue;
        }
      if (entry->s_op == ID_PSEUDO_DB)
        {
          if (!add_numbers_to_block (entry->s_opnd, block))
            {
              asm_err_comm_send (line, _("DB requires a comma-separated list of byte values"), ASM_ERR_ERROR);
              valid = FALSE;
            }
          continue;
        }
      if (entry->s_op >= 256)
        continue;

      eef_mem_block_grow (block, entry->b_op);
      if (entry->s_opnd_size == 0)
        continue;

      gint value;
      gint minimum = entry->s_opnd_size == 1 ? -128 : -32768;
      gint maximum = entry->s_opnd_size == 1 ? EEF_DATA_T_MAX : EEF_ADDR_T_MAX;

      if (!asm_source_entry_parse_operand (entry, &value))
        {
          asm_err_comm_send (line, _("Invalid operand or undefined symbol"), ASM_ERR_ERROR);
          valid = FALSE;
          continue;
        }
      if (value < minimum || value > maximum)
        {
          asm_err_comm_send (line, _("Operand does not fit the instruction"), ASM_ERR_ERROR);
          valid = FALSE;
          continue;
        }

      eef_split16 (value, &entry->b_opnd2, &entry->b_opnd1);
      eef_mem_block_grow (block, entry->b_opnd1);
      if (entry->s_opnd_size == 2)
        eef_mem_block_grow (block, entry->b_opnd2);
    }

  if (!valid)
    {
      eef_mem_block_delete (block, TRUE);
      return NULL;
    }
  return block;
}
