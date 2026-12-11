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

#include "8085-memblock.h"

EefMemBlock *
eef_mem_block_new (gsize max_size)
{
  EefMemBlock *block = g_new0 (EefMemBlock, 1);
  block->size_allocated = MAX (max_size, 1);
  block->buffer = g_new (eef_data_t, block->size_allocated);
  return block;
}

void
eef_mem_block_delete (EefMemBlock *self, gboolean also_buffer)
{
  if (self && also_buffer)
    g_free (self->buffer);
  g_free (self);
}

void
eef_mem_block_set_start_addr (EefMemBlock *self, eef_addr_t address)
{
  self->start_addr = address;
}

void
eef_mem_block_grow (EefMemBlock *self, eef_data_t data)
{
  if (self->size == self->size_allocated)
    {
      self->size_allocated *= 2;
      self->buffer = g_realloc (self->buffer, self->size_allocated);
    }
  self->buffer[self->size++] = data;
}

void
eef_mem_block_grow_n (EefMemBlock *self, eef_data_t data, gint n)
{
  for (gint i = 0; i < n; i++)
    eef_mem_block_grow (self, data);
}
