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

#include "config.h"
#include "gui-list-message.h"
#include "gui-app.h"
#include "asm-err-comm.h"

static GtkListStore *store;

enum
{
  C_LINE,
  C_LINE_TEXT,
  C_LEVEL,
  C_MESSAGE,
  N_COLS
};

static void
add_column (GtkTreeView *view, gint index, const gchar *title)
{
  GtkCellRenderer *renderer = gtk_cell_renderer_text_new ();
  if (index == C_MESSAGE)
    g_object_set (renderer, "wrap-mode", PANGO_WRAP_WORD_CHAR, "wrap-width", 380, NULL);
  GtkTreeViewColumn *column =
    gtk_tree_view_column_new_with_attributes (title, renderer, "text", index, NULL);
  gtk_tree_view_column_set_resizable (column, TRUE);
  if (index == C_MESSAGE)
    gtk_tree_view_column_set_expand (column, TRUE);
  gtk_tree_view_append_column (view, column);
}

static void
on_diagnostic_activated (GtkTreeView *view, GtkTreePath *path,
                         GtkTreeViewColumn *column, gpointer user_data)
{
  GtkTreeModel *model = gtk_tree_view_get_model (view);
  GtkTreeIter iter;
  gint line;

  if (!gtk_tree_model_get_iter (model, &iter, path))
    return;

  gtk_tree_model_get (model, &iter, C_LINE, &line, -1);
  if (line <= 0)
    return;

  gui_editor_grab_focus (app->editor);
  gui_editor_goto_line (app->editor, line);
}

void
gui_list_message_attach_me (void)
{
  GtkWidget *container = lookup_widget (app->window_main, "zt47_diagnostics");
  store = gtk_list_store_new (N_COLS, G_TYPE_INT, G_TYPE_STRING, G_TYPE_STRING, G_TYPE_STRING);
  GtkWidget *view = gtk_tree_view_new_with_model (GTK_TREE_MODEL (store));
  GtkWidget *scroll = gtk_scrolled_window_new (NULL, NULL);

  add_column (GTK_TREE_VIEW (view), C_LEVEL, _("Level"));
  add_column (GTK_TREE_VIEW (view), C_LINE_TEXT, _("Line"));
  add_column (GTK_TREE_VIEW (view), C_MESSAGE, _("Assembler Message"));
  gtk_tree_view_set_activate_on_single_click (GTK_TREE_VIEW (view), TRUE);
  g_signal_connect (view, "row-activated", G_CALLBACK (on_diagnostic_activated), NULL);

  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (scroll),
                                  GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (scroll), "zt47-table-frame");
  gtk_scrolled_window_set_min_content_height (GTK_SCROLLED_WINDOW (scroll), 56);
  atk_object_set_name (gtk_widget_get_accessible (view), _("Assembler and debugger diagnostics"));
  gtk_container_add (GTK_CONTAINER (scroll), view);
  gtk_box_pack_end (GTK_BOX (container), scroll, TRUE, TRUE, 0);
  gtk_widget_show_all (scroll);
}

void
gui_list_message_clear (void)
{
  if (store && gtk_tree_model_iter_n_children (GTK_TREE_MODEL (store), NULL) > 0)
    {
      gtk_list_store_clear (store);
      gui_editor_clear_diagnostics (app->editor);
    }
}

void
gui_list_message_add (const gchar *msg, gint line, gint type)
{
  if (!store)
    return;

  const gchar *level = _("Info");
  if (type == ASM_ERR_ERROR)
    level = _("Error");
  else if (type == ASM_ERR_WARNING)
    level = _("Warning");

  gchar *line_text = line > 0 ? g_strdup_printf ("%d", line) : NULL;
  gtk_list_store_insert_with_values (store, NULL, -1, C_LINE, line, C_LINE_TEXT, line_text,
                                     C_LEVEL, level, C_MESSAGE, msg, -1);
  g_free (line_text);

  if (line > 0 && (type == ASM_ERR_ERROR || type == ASM_ERR_WARNING))
    gui_editor_set_diagnostic (app->editor, line, type == ASM_ERR_WARNING);
}
