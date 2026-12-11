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

#include "asm-err-comm.h"

static GArray *diagnostics;

static void
diagnostic_clear (gpointer data)
{
  AsmDiagnostic *item = data;
  g_free (item->message);
}

void
asm_err_comm_begin (void)
{
  g_assert (diagnostics == NULL);
  diagnostics = g_array_new (FALSE, FALSE, sizeof (AsmDiagnostic));
  g_array_set_clear_func (diagnostics, diagnostic_clear);
}

GArray *
asm_err_comm_finish (void)
{
  GArray *result = diagnostics;
  diagnostics = NULL;
  return result;
}

void
asm_err_comm_send (gint line_no, const gchar *err_msg, AsmErrType type)
{
  AsmDiagnostic item = { line_no, type, NULL };
  g_assert (diagnostics && err_msg);

  item.message = g_strdup (err_msg);
  g_array_append_val (diagnostics, item);
}
