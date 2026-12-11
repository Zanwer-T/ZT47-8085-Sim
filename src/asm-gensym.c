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

#include "asm-gensym.h"
#include "asm-ds-symtable.h"
#include "asm-err-comm.h"
#include "8085.h"

#define ASM_DS_MAX_BYTES 500

gboolean
asm_gensym_generate (AsmSource *src, gint address)
{
  for (guint i = 0; i < src->entries_total; i++)
    {
      AsmSourceEntry *entry = src->entries[i];
      gint line = entry->listing_buffer_line_no + 1;
      AsmSymType type;
      gint size;
      gint value = address;

      if (!asm_source_entry_get_size (entry, &size))
        {
          asm_err_comm_send (line, _("Invalid data size or undefined symbol"), ASM_ERR_ERROR);
          return FALSE;
        }
      if (entry->s_op == ID_PSEUDO_DS && (size < 0 || size > ASM_DS_MAX_BYTES))
        {
          asm_err_comm_send (line, _("DS requires a size from 0 to 500 bytes"), ASM_ERR_ERROR);
          return FALSE;
        }
      if (size > EEF_ADDR_T_MAX + 1 - address ||
          (address > EEF_ADDR_T_MAX && entry->s_op != ID_PSEUDO_EQU))
        {
          asm_err_comm_send (line, _("Program exceeds 8085 memory at this address"), ASM_ERR_ERROR);
          return FALSE;
        }

      entry->address = address;
      entry->size = size;
      address += size;

      if (!entry->s_id[0])
        continue;
      if (entry->s_op == ID_PSEUDO_EQU)
        {
          type = ASM_SYM_MACRO;
          if (!asm_source_entry_parse_operand (entry, &value))
            {
              asm_err_comm_send (line, _("Invalid EQU value or undefined symbol"), ASM_ERR_ERROR);
              return FALSE;
            }
        }
      else if (entry->s_op == ID_PSEUDO_DB || entry->s_op == ID_PSEUDO_DS)
        type = ASM_SYM_VARIABLE;
      else
        type = ASM_SYM_LABEL;

      if (!asm_sym_add (type, entry->s_id, GINT_TO_POINTER (value), size, entry->listing_buffer_line_no))
        {
          asm_err_comm_send (line, _("Redefinition of symbol"), ASM_ERR_ERROR);
          return FALSE;
        }
    }

  return TRUE;
}
