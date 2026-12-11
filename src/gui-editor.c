/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09.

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

#include "gui-editor.h"
#include "zt47-paths.h"
#include "gui-theme.h"
#include "gui-app.h"
#include "gui-list-message.h"

#define MARKER_DIAGNOSTIC_ERROR "diagnostic-error"
#define MARKER_DIAGNOSTIC_WARNING "diagnostic-warning"
#define EDITOR_MIN_FONT_PT 6
#define EDITOR_MAX_FONT_PT 72
#define EDITOR_DEFAULT_FONT_PT 12

static GSList *live_editors;

static gchar *
editor_preferences_path (void)
{
  return g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                           "preferences.ini", NULL);
}

gchar *
gui_editor_load_saved_font (void)
{
  GKeyFile *prefs = g_key_file_new ();
  gchar *path = editor_preferences_path ();
  gchar *font = NULL;

  if (g_key_file_load_from_file (prefs, path, G_KEY_FILE_NONE, NULL))
    font = g_key_file_get_string (prefs, "Editor", "Font", NULL);

  g_free (path);
  g_key_file_free (prefs);

  if (!font || !*g_strstrip (font))
    {
      g_free (font);
      return g_strdup (DEFAULT_EDITOR_FONT);
    }
  return font;
}

void
gui_editor_save_font_preference (const gchar *font_name)
{
  if (!font_name || !*font_name)
    return;

  GKeyFile *prefs = g_key_file_new ();
  gchar *path = editor_preferences_path ();
  gchar *dir = g_path_get_dirname (path);
  gchar *data = NULL;
  gsize length = 0;
  GError *error = NULL;

  g_key_file_load_from_file (prefs, path, G_KEY_FILE_KEEP_COMMENTS, NULL);
  g_key_file_set_string (prefs, "Editor", "Font", font_name);
  data = g_key_file_to_data (prefs, &length, NULL);

  g_mkdir_with_parents (dir, 0700);
  if (!g_file_set_contents (path, data, length, &error))
    {
      g_warning ("Could not save font preference: %s", error->message);
      g_error_free (error);
    }

  g_free (data);
  g_free (dir);
  g_free (path);
  g_key_file_free (prefs);
}

static void
on_editor_widget_destroy (GtkWidget *widget, gpointer user_data)
{
  (void) widget;
  live_editors = g_slist_remove (live_editors, user_data);
}

static gboolean
on_editor_scroll_event (GtkWidget *widget, GdkEventScroll *event, gpointer user_data)
{
  GUIEditor *self = user_data;
  (void) widget;

  if (!(event->state & GDK_CONTROL_MASK))
    return FALSE;

  if (event->direction == GDK_SCROLL_UP)
    {
      gui_editor_adjust_font_size (self, 1);
      return TRUE;
    }
  if (event->direction == GDK_SCROLL_DOWN)
    {
      gui_editor_adjust_font_size (self, -1);
      return TRUE;
    }
  if (event->direction == GDK_SCROLL_SMOOTH)
    {
      gdouble dx = 0.0, dy = 0.0;
      if (gdk_event_get_scroll_deltas ((const GdkEvent *) event, &dx, &dy) && dy != 0.0)
        {
          self->zoom_scroll_accum += dy;
          while (self->zoom_scroll_accum <= -0.95)
            {
              gui_editor_adjust_font_size (self, 1);
              self->zoom_scroll_accum += 1.0;
            }
          while (self->zoom_scroll_accum >= 0.95)
            {
              gui_editor_adjust_font_size (self, -1);
              self->zoom_scroll_accum -= 1.0;
            }
        }
      return TRUE;
    }
  return FALSE;
}

static void
on_editor_text_changed (GtkTextBuffer *buffer, gpointer user_data)
{
  if (app && app->editor == user_data)
    gui_list_message_clear ();
}

static void
set_editor_mark_style (GtkSourceView *view, const gchar *category,
                       const gchar *icon_name, gint priority)
{
  GtkSourceMarkAttributes *attributes = gtk_source_mark_attributes_new ();
  gtk_source_mark_attributes_set_icon_name (attributes, icon_name);
  gtk_source_view_set_mark_attributes (view, category, attributes, priority);
  g_object_unref (attributes);
}

static void
add_editor_data_paths (GPtrArray *paths)
{
  gchar *root = zt47_get_runtime_root ();
  if (root)
    {
      g_ptr_array_add (paths, g_build_filename (root, "data", NULL));
      g_ptr_array_add (paths, g_build_filename (root, "share", PACKAGE, NULL));
      g_free (root);
    }
  g_ptr_array_add (paths, g_strdup (PACKAGE_DATA_DIR));
#ifdef SOURCE_DATA_DIR
  g_ptr_array_add (paths, g_strdup (SOURCE_DATA_DIR));
#endif
  g_ptr_array_add (paths, g_strdup ("data"));
  g_ptr_array_add (paths, g_strdup ("."));
}

GUIEditor *
gui_editor_new (void)
{
  GUIEditor *self;
  GPtrArray *dirs;
  const gchar * const *current_search_path;
  gchar **lang_spec_search_path;
  static gboolean scheme_paths_added;
  guint data_path_start;
  guint index;

  self = g_malloc0 (sizeof (GUIEditor));

  self->buffer = gtk_source_buffer_new (NULL);

  self->widget = gtk_source_view_new_with_buffer (self->buffer);
  gtk_style_context_add_class (gtk_widget_get_style_context (self->widget), "zt47-editor");

  self->scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (self->scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (self->scroll), "zt47-table-frame");

  gtk_container_add (GTK_CONTAINER (self->scroll), self->widget);

  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (self->scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  live_editors = g_slist_prepend (live_editors, self);
  g_signal_connect (self->widget, "destroy", G_CALLBACK (on_editor_widget_destroy), self);
  gtk_widget_add_events (self->widget, GDK_SCROLL_MASK | GDK_SMOOTH_SCROLL_MASK);
  gtk_widget_add_events (self->scroll, GDK_SCROLL_MASK | GDK_SMOOTH_SCROLL_MASK);
  g_signal_connect (self->widget, "scroll-event", G_CALLBACK (on_editor_scroll_event), self);
  g_signal_connect (self->scroll, "scroll-event", G_CALLBACK (on_editor_scroll_event), self);

  gchar *saved_font = gui_editor_load_saved_font ();
  gui_editor_set_font (self, saved_font);
  g_free (saved_font);

  self->hltag = gtk_text_buffer_create_tag (GTK_TEXT_BUFFER(self->buffer),
											HIGHLIGHT_TAG, NULL);
	
  self->lang_manager = gtk_source_language_manager_new ();

  self->style_scheme_manager = gtk_source_style_scheme_manager_get_default ();

  dirs = g_ptr_array_new();

  current_search_path = gtk_source_language_manager_get_search_path(self->lang_manager);

  for (; current_search_path != NULL && *current_search_path != NULL; ++current_search_path)
    g_ptr_array_add(dirs, g_strdup(*current_search_path));

  data_path_start = dirs->len;
  add_editor_data_paths (dirs);
  if (!scheme_paths_added)
    {
      for (index = data_path_start; index < dirs->len; index++)
        {
          gchar *styles = g_build_filename (g_ptr_array_index (dirs, index), "styles", NULL);
          gtk_source_style_scheme_manager_append_search_path (self->style_scheme_manager, styles);
          g_free (styles);
        }
      scheme_paths_added = TRUE;
    }
  g_ptr_array_add (dirs, NULL);

  lang_spec_search_path = (gchar **)g_ptr_array_free(dirs, FALSE);

  gtk_source_language_manager_set_search_path (self->lang_manager, lang_spec_search_path);
  g_strfreev (lang_spec_search_path);
  gui_theme_watch_editor (GTK_SOURCE_VIEW (self->widget), self->hltag);
  

  set_editor_mark_style (GTK_SOURCE_VIEW (self->widget), MARKER_BREAKPOINT, IMG_STOCK_MEDIA_RECORD, 0);
  set_editor_mark_style (GTK_SOURCE_VIEW (self->widget), MARKER_DIAGNOSTIC_WARNING, "dialog-warning", 1);
  set_editor_mark_style (GTK_SOURCE_VIEW (self->widget), MARKER_DIAGNOSTIC_ERROR, "dialog-error", 2);
  g_signal_connect (self->buffer, "changed", G_CALLBACK (on_editor_text_changed), self);

  return self;
}

void
gui_editor_show (GUIEditor * self)
{
  gtk_widget_show (GTK_WIDGET (self->widget));
  gtk_widget_show (GTK_WIDGET (self->scroll));
  gtk_source_view_set_show_line_numbers (GTK_SOURCE_VIEW(self->widget), TRUE);
  self->language = gtk_source_language_manager_get_language(self->lang_manager,"8085_asm");
  if (self->language != NULL){
	gtk_source_buffer_set_language (self->buffer, self->language);
	gtk_source_buffer_set_highlight_syntax (self->buffer, TRUE);
  }
  self->mark = gtk_text_buffer_get_insert (GTK_TEXT_BUFFER(self->buffer));
  gtk_source_view_set_show_line_marks (GTK_SOURCE_VIEW(self->widget), TRUE);
}

void
gui_editor_destroy (GUIEditor * self)
{
  live_editors = g_slist_remove (live_editors, self);
  gtk_widget_destroy (self->widget);
  g_clear_object (&self->font_provider);
  g_free (self->current_font);
  g_free (self);
}

/* return new string and clones the string passed to it */
gchar *
gui_editor_get_text (GUIEditor * self)
{
  g_assert (self);
  GtkTextIter start, end;
  gtk_text_buffer_get_bounds (GTK_TEXT_BUFFER(self->buffer), &start, &end);

  return gtk_text_buffer_get_text (GTK_TEXT_BUFFER (self->buffer), &start, &end, FALSE);
}

void
gui_editor_set_text (GUIEditor * self, const gchar * text)
{
  g_assert (self);
  gtk_text_buffer_set_text(GTK_TEXT_BUFFER(self->buffer),text,-1);
}


void
gui_editor_set_mark (GUIEditor * self, guint line_no, gboolean set)
{
  gtk_text_buffer_get_iter_at_line (GTK_TEXT_BUFFER(self->buffer), &(self->iter), line_no);
  gtk_source_buffer_create_source_mark (self->buffer, NULL, MARKER_BREAKPOINT, &(self->iter));
  g_assert (self);
}

void
gui_editor_set_highlight (GUIEditor * self, guint line_no, gboolean set)
{
  g_assert (self);
  GtkTextIter line_start, line_end;

  /* get line bounds */
  gtk_text_buffer_get_iter_at_line (GTK_TEXT_BUFFER (self->buffer), &line_start, (line_no));
  line_end = line_start;
  gtk_text_iter_forward_to_line_end (&line_end);

  if (set)
	gtk_text_buffer_apply_tag (GTK_TEXT_BUFFER(self->buffer), self->hltag, &line_start, &line_end);
  else
	gtk_text_buffer_remove_tag (GTK_TEXT_BUFFER(self->buffer), self->hltag, &line_start, &line_end);
}

void
gui_editor_toggle_mark (GUIEditor * self)
{
  g_assert (self);

  gint y_buf;
  GtkTextIter line_start, line_end;
  GtkTextMark *insert;
  GSList *marker_list;
  GtkSourceMark *marker;

  insert = gtk_text_buffer_get_insert (GTK_TEXT_BUFFER(self->buffer));
  gtk_text_buffer_get_iter_at_mark (GTK_TEXT_BUFFER(self->buffer), &(self->iter), insert);
  y_buf = gtk_text_iter_get_line(&(self->iter));

  /* get line bounds */
  gtk_text_buffer_get_iter_at_line (GTK_TEXT_BUFFER (self->buffer), &line_start, y_buf);
  line_end = line_start;
  gtk_text_iter_forward_to_line_end (&line_end);

  /* get the breakpoint markers already in the line */
  marker_list = gtk_source_buffer_get_source_marks_at_line (self->buffer, y_buf, MARKER_BREAKPOINT);

  if (marker_list != NULL && g_slist_length(marker_list)!=0)
	{
	  /* markers were found, so delete them */
	  gtk_source_buffer_remove_source_marks (self->buffer,  &line_start, &line_end, MARKER_BREAKPOINT);
	}
  else
	{
	  /* no marker found -> create one */
	  marker = gtk_source_buffer_create_source_mark (self->buffer, NULL, MARKER_BREAKPOINT, &(self->iter));
	}
  g_slist_free (marker_list);
	
}

void
gui_editor_toggle_mark_at_line (GUIEditor * self, gint line_no)
{
  g_assert (self);

  GtkTextIter line_start, line_end;
  GSList *marker_list;
  GtkSourceMark *marker;

  /* get line bounds */
  gtk_text_buffer_get_iter_at_line (GTK_TEXT_BUFFER (self->buffer), &line_start, line_no);
  line_end = line_start;
  gtk_text_iter_forward_to_line_end (&line_end);

  /* get the breakpoint markers already in the line */
  marker_list = gtk_source_buffer_get_source_marks_at_line (self->buffer, line_no, MARKER_BREAKPOINT);

  if (marker_list != NULL && g_slist_length(marker_list)!=0)
	{
	  /* markers were found, so delete them */
	  gtk_source_buffer_remove_source_marks (self->buffer,  &line_start, &line_end, MARKER_BREAKPOINT);
	}
  else
	{
	  /* no marker found -> create one */
	  marker = gtk_source_buffer_create_source_mark (self->buffer, NULL, MARKER_BREAKPOINT, &(line_start));
	}
  g_slist_free (marker_list);
	
}

void
gui_editor_set_margin_toggle_mark (GUIEditor * self)
{
  g_signal_connect ((gpointer) self->widget, "line-mark-activated",
                    G_CALLBACK (on_line_mark_activated),
                    self);
}

void
gui_editor_clear_all_highlights (GUIEditor * self)
{
  GtkTextIter buffer_start, buffer_end;

  gtk_text_buffer_get_bounds (GTK_TEXT_BUFFER(self->buffer), &buffer_start, &buffer_end);
  gtk_text_buffer_remove_tag (GTK_TEXT_BUFFER(self->buffer), self->hltag, &buffer_start, &buffer_end);
}

gboolean
gui_editor_is_marked (GUIEditor * self, gint ln)
{
  GSList *marks = gtk_source_buffer_get_source_marks_at_line (self->buffer, ln, MARKER_BREAKPOINT);
  gboolean marked = marks != NULL;
  g_slist_free (marks);
  return marked;
}

void
gui_editor_set_diagnostic (GUIEditor *self, gint line, gboolean warning)
{
  GtkTextBuffer *buffer = GTK_TEXT_BUFFER (self->buffer);
  GtkTextIter start;
  if (line <= 0 || line > gtk_text_buffer_get_line_count (buffer))
    return;

  gtk_text_buffer_get_iter_at_line (buffer, &start, line - 1);
  gtk_source_buffer_create_source_mark (self->buffer, NULL,
      warning ? MARKER_DIAGNOSTIC_WARNING : MARKER_DIAGNOSTIC_ERROR, &start);
}

void
gui_editor_clear_diagnostics (GUIEditor *self)
{
  GtkTextIter start, end;
  gtk_text_buffer_get_bounds (GTK_TEXT_BUFFER (self->buffer), &start, &end);
  gtk_source_buffer_remove_source_marks (self->buffer, &start, &end, MARKER_DIAGNOSTIC_ERROR);
  gtk_source_buffer_remove_source_marks (self->buffer, &start, &end, MARKER_DIAGNOSTIC_WARNING);
}

void
gui_editor_clear_all_marks (GUIEditor * self)
{
  GtkTextIter buffer_start, buffer_end;

  /* get buffer bounds */
  gtk_text_buffer_get_bounds (GTK_TEXT_BUFFER(self->buffer), &buffer_start, &buffer_end);

  /* delete all breakpoint mark */
  gtk_source_buffer_remove_source_marks (self->buffer, &buffer_start, &buffer_end, MARKER_BREAKPOINT);

}

void
gui_editor_goto_line (GUIEditor * self, gint ln)
{
  gtk_text_buffer_get_iter_at_line (GTK_TEXT_BUFFER(self->buffer), &(self->iter), (ln -1));

  gtk_text_buffer_place_cursor (GTK_TEXT_BUFFER(self->buffer), &(self->iter));

  gtk_text_buffer_move_mark (GTK_TEXT_BUFFER(self->buffer), self->mark, &(self->iter));

  gtk_text_view_scroll_mark_onscreen (GTK_TEXT_VIEW(self->widget), self->mark);
}

gint
gui_editor_get_line (GUIEditor * self)
{
  gtk_text_buffer_get_iter_at_mark (GTK_TEXT_BUFFER(self->buffer), &(self->iter), self->mark);

  return gtk_text_iter_get_line (&(self->iter));
}

void
gui_editor_insert (GUIEditor * self, gchar * text)
{
  gtk_text_buffer_insert_at_cursor (GTK_TEXT_BUFFER(self->buffer), text, -1);
}

void
gui_editor_set_readonly (GUIEditor * self, gboolean val)
{
  gtk_text_view_set_editable (GTK_TEXT_VIEW(self->widget), !val);
  gtk_text_view_set_cursor_visible(GTK_TEXT_VIEW(self->widget), !val);
}

void
gui_editor_set_show_line_numbers (GUIEditor * self, gboolean val)
{
  gtk_source_view_set_show_line_numbers (GTK_SOURCE_VIEW(self->widget), val);
}

void
gui_editor_grab_focus (GUIEditor * self)
{
  gtk_widget_grab_focus (self->widget);
}

const gchar *
gui_editor_get_font (GUIEditor *self)
{
  return self->current_font;
}

void
gui_editor_set_font (GUIEditor *self, const gchar *font_name)
{
  PangoFontDescription *font_desc = NULL;
  GString *css;
  const gchar *family;
  gint size;

  g_return_if_fail (self != NULL);
  g_return_if_fail (font_name != NULL);

  font_desc = pango_font_description_from_string (font_name);
  g_return_if_fail (font_desc != NULL);

  if (!self->font_provider)
    {
      self->font_provider = gtk_css_provider_new ();
      gtk_style_context_add_provider (gtk_widget_get_style_context (self->widget),
                                      GTK_STYLE_PROVIDER (self->font_provider),
                                      GTK_STYLE_PROVIDER_PRIORITY_USER);
    }

  css = g_string_new ("textview {");
  family = pango_font_description_get_family (font_desc);
  if (family && *family)
    g_string_append_printf (css, " font-family: \"%s\", monospace;", family);
  else
    g_string_append (css, " font-family: monospace;");

  size = pango_font_description_get_size (font_desc);
  const gboolean is_abs = pango_font_description_get_size_is_absolute (font_desc);
  gint size_units = (size > 0) ? (size / PANGO_SCALE) : EDITOR_DEFAULT_FONT_PT;
  size_units = CLAMP (size_units, EDITOR_MIN_FONT_PT, EDITOR_MAX_FONT_PT);
  if (is_abs)
    {
      pango_font_description_set_absolute_size (font_desc, size_units * PANGO_SCALE);
      g_string_append_printf (css, " font-size: %dpx;", size_units);
    }
  else
    {
      pango_font_description_set_size (font_desc, size_units * PANGO_SCALE);
      g_string_append_printf (css, " font-size: %dpt;", size_units);
    }
  if (pango_font_description_get_weight (font_desc) >= PANGO_WEIGHT_BOLD)
    g_string_append (css, " font-weight: bold;");
  if (pango_font_description_get_style (font_desc) != PANGO_STYLE_NORMAL)
    g_string_append (css, " font-style: italic;");
  g_string_append (css, " }");

  gtk_css_provider_load_from_data (self->font_provider, css->str, -1, NULL);
  g_string_free (css, TRUE);

  gchar *normalized = pango_font_description_to_string (font_desc);
  g_free (self->current_font);
  self->current_font = normalized;

  pango_font_description_free (font_desc);
}

void
gui_editor_set_font_and_save (GUIEditor *self, const gchar *font_name)
{
  g_return_if_fail (self != NULL);
  g_return_if_fail (font_name != NULL);

  gui_editor_set_font (self, font_name);
  for (GSList *it = live_editors; it; it = it->next)
    {
      GUIEditor *other = it->data;
      if (other && other != self)
        gui_editor_set_font (other, self->current_font);
    }
  gui_editor_save_font_preference (self->current_font);
}

void
gui_editor_adjust_font_size (GUIEditor *self, gint delta_pt)
{
  g_return_if_fail (self != NULL);
  if (delta_pt == 0)
    return;

  const gchar *base = (self->current_font && *self->current_font) ?
                      self->current_font : DEFAULT_EDITOR_FONT;
  PangoFontDescription *desc = pango_font_description_from_string (base);
  g_return_if_fail (desc != NULL);

  const gboolean is_abs = pango_font_description_get_size_is_absolute (desc);
  const gint raw_size = pango_font_description_get_size (desc);
  const gint cur_units = (raw_size > 0) ? (raw_size / PANGO_SCALE) : EDITOR_DEFAULT_FONT_PT;
  const gint next_units = CLAMP (cur_units + delta_pt, EDITOR_MIN_FONT_PT, EDITOR_MAX_FONT_PT);

  if (next_units != cur_units)
    {
      if (is_abs)
        pango_font_description_set_absolute_size (desc, next_units * PANGO_SCALE);
      else
        pango_font_description_set_size (desc, next_units * PANGO_SCALE);
      gchar *updated = pango_font_description_to_string (desc);
      gui_editor_set_font_and_save (self, updated);
      g_free (updated);
    }

  pango_font_description_free (desc);
}

static void
gui_editor_begin_print (GtkPrintOperation *operation, GtkPrintContext *context, GUIEditor *editor)
{
  g_assert (editor->buffer);

  /* Create a print compositor from the buffer */
  editor->print_compositor = gtk_source_print_compositor_new (editor->buffer);

  /* Set some formatting options for pages */
  gtk_source_print_compositor_set_print_header (editor->print_compositor, TRUE);
  gtk_source_print_compositor_set_print_footer (editor->print_compositor, TRUE);
  gtk_source_print_compositor_set_header_format (editor->print_compositor, TRUE, NULL, "%N/%Q", NULL);
  gtk_source_print_compositor_set_footer_format (editor->print_compositor, TRUE, NULL, PACKAGE_URL, NULL);
  gtk_source_print_compositor_set_left_margin (editor->print_compositor, 15.0, GTK_UNIT_MM);
  gtk_source_print_compositor_set_right_margin (editor->print_compositor, 15.0, GTK_UNIT_MM);
  gtk_source_print_compositor_set_bottom_margin (editor->print_compositor, 15.0, GTK_UNIT_MM);

  /* Pagination */
  while (!gtk_source_print_compositor_paginate (editor->print_compositor, context));
  gtk_print_operation_set_n_pages (operation, gtk_source_print_compositor_get_n_pages (editor->print_compositor));
}

static void
gui_editor_draw_page (GtkPrintOperation *operation, GtkPrintContext *context, gint page_nr, GUIEditor *editor)
{
  gtk_source_print_compositor_draw_page (editor->print_compositor, context, page_nr);
}

void
gui_editor_print (GUIEditor *editor)
{
  editor->print_operation = gtk_print_operation_new ();
#ifdef G_OS_WIN32
  gtk_print_operation_set_unit (editor->print_operation, GTK_UNIT_POINTS);
#endif
  GtkPrintOperationResult res;
  GError *error;
  GtkWidget *error_dialog;

  g_signal_connect (editor->print_operation, "begin-print", G_CALLBACK (gui_editor_begin_print), editor);
  g_signal_connect (editor->print_operation, "draw-page", G_CALLBACK (gui_editor_draw_page), editor);
  gtk_print_operation_set_show_progress (editor->print_operation, TRUE);
  res = gtk_print_operation_run (editor->print_operation, GTK_PRINT_OPERATION_ACTION_PRINT_DIALOG, NULL, &error);
  if (res == GTK_PRINT_OPERATION_RESULT_ERROR )
  {
    error_dialog = gtk_message_dialog_new (GTK_WINDOW (editor->scroll),
						GTK_DIALOG_DESTROY_WITH_PARENT,
						GTK_MESSAGE_ERROR,
						GTK_BUTTONS_CLOSE,
						"Error printing file:\n%s",
						error->message);
    gtk_widget_show (error_dialog);
    g_error_free (error);
  }

  g_object_unref (editor->print_operation);
}

GdkPixbuf *
gui_editor_get_stock_icon (GtkWidget *widget, const gchar *stock_id, GtkIconSize size)
{
  GdkScreen *screen = gtk_widget_get_screen (widget);
  GtkIconTheme *theme = gtk_icon_theme_get_for_screen (screen);
  gint marker_size;
  gtk_icon_size_lookup (size,
		  NULL,
		  &marker_size);


  GdkPixbuf *pixbuf;
  pixbuf = gtk_icon_theme_load_icon (theme, stock_id, marker_size, 0, NULL);

  return pixbuf;
}

