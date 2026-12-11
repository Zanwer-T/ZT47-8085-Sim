/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09. Use checked whole-file operations for non-local GIO files.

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

#include "file-op-gio.h"

#include <gio/gio.h>
#include <string.h>

gboolean
file_op_read_uri (const gchar *uri, gchar **text, gsize *length, GError **error)
{
  GFile *file = g_file_new_for_uri (uri);
  gboolean loaded = g_file_load_contents (file, NULL, text, length, NULL, error);

  g_object_unref (file);
  return loaded;
}

gboolean
file_op_write_uri (const gchar *uri, const gchar *text, GError **error)
{
  GFile *file = g_file_new_for_uri (uri);
  gboolean written = g_file_replace_contents (file, text, strlen (text), NULL,
                                               TRUE, G_FILE_CREATE_NONE,
                                               NULL, NULL, error);

  g_object_unref (file);
  return written;
}
