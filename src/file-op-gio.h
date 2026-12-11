/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09. Expose the GIO backend to the common document workflow.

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

#ifndef FILE_OP_GIO_H
#define FILE_OP_GIO_H

#include <glib.h>

gboolean file_op_read_uri (const gchar *uri, gchar **text, gsize *length, GError **error);
gboolean file_op_write_uri (const gchar *uri, const gchar *text, GError **error);

#endif
