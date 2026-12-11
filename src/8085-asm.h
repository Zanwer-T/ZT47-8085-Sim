/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.

  Modified 2026-12-09 for AZ47 8085 Sim save validation.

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

/*
 * Main assembler definition file
 * Use this file to interface with the assembler
 * and possibly to some extent with 8085
 *
 * R. Sridhar
 */

#ifndef __8085_ASM_H__
#define __8085_ASM_H__

#include <glib.h>

#include "asm-ds-limits.h"
#include "asm-id.h"
#include "asm-source.h"
#include "asm-genobj.h"
#include "asm-gensym.h"
#include "asm-err-comm.h"
#include "asm-ds-symtable.h"

G_BEGIN_DECLS

/* call this when you are prepraring to assemble */
void eef_asm_init(void);

/* Report diagnostics for this source without changing the active program. */
guint eef_asm_validate (const gchar *text, gint load_address);
guint eef_asm_validate_editor (const gchar *text);

/* assemble this text and load it into memory */
gboolean eef_asm_assemble (const char *text, gint load_address, AsmSource **src_r, EefMemBlock **block_r);
/* Load the program only if the zero-based line maps to an instruction. */
gboolean eef_asm_assemble_to_cursor (const gchar *text, gint load_address, gint line,
                                   AsmSource **source, EefMemBlock **block,
                                   eef_addr_t *destination);
gint eef_asm_find_instruction (const AsmSource *source, gint line);

G_END_DECLS

#endif /* __8085_ASM_H__ */
