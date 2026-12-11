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

#include "asm-ds-symtable.h"

static GHashTable *hash_table;

void
asm_sym_init (void)
{
  g_assert (hash_table == NULL);
  asm_sym_exchange (NULL);
}

GHashTable *
asm_sym_exchange (GHashTable *replacement)
{
  GHashTable *old = hash_table;
  hash_table = replacement;
  if (!hash_table)
    hash_table = g_hash_table_new_full (g_str_hash, g_str_equal, NULL, g_free);
  return old;
}

AsmSymEntry *
asm_sym_add (AsmSymType type, char *name, gpointer data, gint no_of_data, gint listing_no)
{
  if (asm_sym_query (name))
    return NULL;

  AsmSymEntry *entry = g_new (AsmSymEntry, 1);
  entry->type = type;
  g_strlcpy (entry->name, name, sizeof entry->name);
  entry->data = data;
  entry->no_of_data = no_of_data;
  entry->listing_no = listing_no;
  g_hash_table_insert (hash_table, entry->name, entry);
  return entry;
}

AsmSymEntry *
asm_sym_query (char *name)
{
  return g_hash_table_lookup (hash_table, name);
}

void
asm_sym_scan (GHFunc cb, gpointer userdata)
{
  g_hash_table_foreach (hash_table, cb, userdata);
}

typedef struct
{
  guint16 address;
  AsmSymType type;
} SymbolLocation;

static gboolean
symbol_matches_location (gpointer key, gpointer value, gpointer user_data)
{
  const AsmSymEntry *entry = value;
  const SymbolLocation *location = user_data;
  return entry->type == location->type &&
         entry->data == GUINT_TO_POINTER (location->address);
}

gchar *
asm_sym_symbol_at (guint16 address, AsmSymType type)
{
  SymbolLocation location = { address, type };
  AsmSymEntry *entry = g_hash_table_find (hash_table, symbol_matches_location, &location);
  return entry ? entry->name : "ERR";
}
