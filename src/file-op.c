/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09. Shared document workflow, safer writes, and save-time assembly validation.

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
#include "file-op.h"
#include "8085-asm.h"
#include "gui-app.h"
#include "gui-editor.h"
#include "support.h"

#include <glib/gstdio.h>
#include "zt47-paths.h"
#ifdef G_OS_WIN32
#include <errno.h>
#include <fcntl.h>
#include <glib/gwin32.h>
#include <io.h>
#include <windows.h>
#endif
#ifdef ENABLE_GIO_FILE_OP
#include "file-op-gio.h"
#endif

static gchar *document_location;
static gchar *last_folder_uri;

static gboolean
is_uri (const gchar *location)
{
  gchar *scheme;
  gboolean result;

  if (g_path_is_absolute (location))
    return FALSE;
#ifdef G_OS_WIN32
  if (g_ascii_isalpha (location[0]) && location[1] == ':')
    return FALSE;
#endif
  scheme = g_uri_parse_scheme (location);
  result = scheme != NULL;
  g_free (scheme);
  return result;
}

static void
remember_document (const gchar *location)
{
  g_free (document_location);
  document_location = g_strdup (location);
}

static void
remember_recent (const gchar *location)
{
  gchar *uri;
  gchar *absolute;

  if (is_uri (location))
    uri = g_strdup (location);
  else
    {
      if (g_path_is_absolute (location))
        absolute = g_strdup (location);
      else
        {
          gchar *directory = g_get_current_dir ();

          absolute = g_build_filename (directory, location, NULL);
          g_free (directory);
        }
      uri = g_filename_to_uri (absolute, NULL, NULL);
      g_free (absolute);
    }

  if (uri)
    gtk_recent_manager_add_item (gtk_recent_manager_get_default (), uri);
  g_free (uri);
}

static void
report_file_error (const gchar *format, const gchar *location, GError *error)
{
  gchar *display_name = is_uri (location) ? g_strdup (location) :
                       g_filename_display_name (location);
  gchar *message = g_strdup_printf (format, display_name,
                                    error ? error->message : _("Unknown error"));

  gui_app_show_msg (GTK_MESSAGE_ERROR, message);
  g_free (message);
  g_free (display_name);
  g_clear_error (&error);
}

static gchar *
get_local_path (const gchar *location, GError **error)
{
  if (!is_uri (location))
    return g_strdup (location);
  if (g_ascii_strncasecmp (location, "file:", 5) == 0)
    return g_filename_from_uri (location, NULL, error);
  return NULL;
}

static gboolean
read_source (const gchar *location, gchar **text, gsize *length, GError **error)
{
  gchar *path = get_local_path (location, error);
  gboolean read;

  if (path)
    {
      read = g_file_get_contents (path, text, length, error);
      g_free (path);
      return read;
    }
  if (*error)
    return FALSE;
#ifdef ENABLE_GIO_FILE_OP
  return file_op_read_uri (location, text, length, error);
#else
  g_set_error_literal (error, G_FILE_ERROR, G_FILE_ERROR_INVAL,
                       _("This build supports local files only."));
  return FALSE;
#endif
}

#ifdef G_OS_WIN32
/*
 * Write beside the destination, close successfully, then replace in one call.
 * GLib's local setter can unlink an existing Windows destination before rename.
 */
static gboolean
replace_local_file (const gchar *path, const gchar *text, GError **error)
{
  gchar *directory = g_path_get_dirname (path);
  gchar *temporary = g_build_filename (directory, ".az47-save-XXXXXX", NULL);
  gint fd = g_mkstemp_full (temporary, O_RDWR | O_BINARY, 0600);
  gboolean written = FALSE;

  if (fd < 0)
    {
      gint failure = errno;

      g_set_error_literal (error, G_FILE_ERROR, g_file_error_from_errno (failure),
                           g_strerror (failure));
    }
  else
    {
      FILE *stream = _fdopen (fd, "wb");
      gint failure = 0;

      if (stream)
        {
          gsize length = strlen (text);

          if (fwrite (text, 1, length, stream) != length)
            failure = errno ? errno : EIO;
          if (fclose (stream) != 0 && failure == 0)
            failure = errno ? errno : EIO;
        }
      else
        {
          failure = errno ? errno : EIO;
          _close (fd);
        }

      if (failure)
        g_set_error_literal (error, G_FILE_ERROR, g_file_error_from_errno (failure),
                             g_strerror (failure));
      else
        {
          gunichar2 *wide_temp = g_utf8_to_utf16 (temporary, -1, NULL, NULL, error);
          gunichar2 *wide_path = wide_temp ?
                               g_utf8_to_utf16 (path, -1, NULL, NULL, error) : NULL;

          if (wide_path)
            {
              written = MoveFileExW ((LPCWSTR) wide_temp, (LPCWSTR) wide_path,
                                     MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH);
              if (!written)
                {
                  gchar *reason = g_win32_error_message (GetLastError ());

                  g_set_error_literal (error, G_FILE_ERROR, G_FILE_ERROR_FAILED, reason);
                  g_free (reason);
                }
            }
          g_free (wide_path);
          g_free (wide_temp);
        }

      if (!written)
        g_unlink (temporary);
    }

  g_free (temporary);
  g_free (directory);
  return written;
}
#else
static gboolean
replace_local_file (const gchar *path, const gchar *text, GError **error)
{
  return g_file_set_contents (path, text, -1, error);
}
#endif

static gboolean
write_source (const gchar *location, const gchar *text, GError **error)
{
  gchar *path = get_local_path (location, error);
  gboolean written;

  if (path)
    {
      written = replace_local_file (path, text, error);
      g_free (path);
      return written;
    }
  if (*error)
    return FALSE;
#ifdef ENABLE_GIO_FILE_OP
  return file_op_write_uri (location, text, error);
#else
  g_set_error_literal (error, G_FILE_ERROR, G_FILE_ERROR_INVAL,
                       _("This build supports local files only."));
  return FALSE;
#endif
}

static gboolean
open_document (const gchar *location, gboolean replace)
{
  gchar *text = NULL;
  gsize length;
  GError *error = NULL;
  const gchar *line;
  guint line_number = 0;

  if (!read_source (location, &text, &length, &error))
    {
      report_file_error (_("Could not open %s.\n%s"), location, error);
      return FALSE;
    }

  if (length > G_MAXINT || !g_utf8_validate (text, length, NULL))
    {
      g_set_error_literal (&error, G_FILE_ERROR, G_FILE_ERROR_INVAL,
                           _("The file is too large or is not UTF-8 text."));
      report_file_error (_("Could not open %s.\n%s"), location, error);
      g_free (text);
      return FALSE;
    }

  gui_editor_clear_all_marks (app->editor);
  gui_editor_set_text (app->editor, text);
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);

  for (line = text; line; line_number++)
    {
      if (g_str_has_prefix (line, ";@"))
        gui_editor_set_mark (app->editor, line_number, TRUE);

      line = strchr (line, '\n');
      if (line)
        line++;
    }

  g_free (text);
  if (replace)
    remember_document (location);
  return TRUE;
}

void
ori_open (gchar *location, gboolean replace)
{
  if (location && *location)
    open_document (location, replace);
}

static gchar *
examples_directory (void)
{
  gchar *root = zt47_get_runtime_root ();
  if (root)
    {
      gchar *installed = g_build_filename (root, "share", "doc", PACKAGE, "examples", NULL);
      if (!g_file_test (installed, G_FILE_TEST_IS_DIR))
        {
          g_free (installed);
          installed = g_build_filename (root, "SharedSupport", "examples", NULL);
        }
      if (!g_file_test (installed, G_FILE_TEST_IS_DIR))
        {
          g_free (installed);
          installed = g_build_filename (root, "examples", NULL);
        }
      g_free (root);
      if (g_file_test (installed, G_FILE_TEST_IS_DIR))
        return installed;
      g_free (installed);
    }
  if (g_file_test (PACKAGE_DOC_DIR "/examples", G_FILE_TEST_IS_DIR))
    return g_strdup (PACKAGE_DOC_DIR "/examples");
#ifdef SOURCE_DATA_DIR
  return g_build_filename (SOURCE_DATA_DIR, "..", "doc", "examples", NULL);
#else
  return g_build_filename ("doc", "examples", NULL);
#endif
}

static gint
compare_example_names (gconstpointer left, gconstpointer right)
{
  return g_strcmp0 (*(gchar * const *) left, *(gchar * const *) right);
}

void
file_op_show_examples (GtkAction *action, gpointer user_data)
{
  gchar *directory = examples_directory ();
  GDir *files = g_dir_open (directory, 0, NULL);
  GPtrArray *names = g_ptr_array_new_with_free_func (g_free);
  const gchar *name;

  if (files)
    {
      while ((name = g_dir_read_name (files)))
        if (g_str_has_suffix (name, ".asm"))
          g_ptr_array_add (names, g_strdup (name));
      g_dir_close (files);
    }
  g_ptr_array_sort (names, compare_example_names);

  if (names->len == 0)
    gui_app_show_msg (GTK_MESSAGE_ERROR, _("The bundled examples could not be found."));
  else
    {
      GtkWidget *dialog = gtk_dialog_new_with_buttons (_("Open Example"),
        GTK_WINDOW (app->window_main), GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT,
        _("_Cancel"), GTK_RESPONSE_CANCEL, _("_Open Copy"), GTK_RESPONSE_ACCEPT, NULL);
      GtkWidget *content = gtk_dialog_get_content_area (GTK_DIALOG (dialog));
      GtkWidget *choices = gtk_combo_box_text_new ();
      GtkWidget *label = gtk_label_new_with_mnemonic (_("_Assembly program"));
      gtk_label_set_mnemonic_widget (GTK_LABEL (label), choices);
      gtk_widget_set_halign (label, GTK_ALIGN_START);
      gtk_container_set_border_width (GTK_CONTAINER (content), 12);
      gtk_box_set_spacing (GTK_BOX (content), 6);
      gtk_box_pack_start (GTK_BOX (content), label, FALSE, FALSE, 0);
      gtk_box_pack_start (GTK_BOX (content), choices, FALSE, TRUE, 0);
      for (guint i = 0; i < names->len; i++)
        {
          const gchar *file = g_ptr_array_index (names, i);
          gchar *display = g_filename_display_name (file);
          gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (choices), display);
          g_free (display);
        }
      gtk_combo_box_set_active (GTK_COMBO_BOX (choices), 0);
      gtk_dialog_set_default_response (GTK_DIALOG (dialog), GTK_RESPONSE_ACCEPT);
      gtk_widget_show_all (content);
      gint response = gtk_dialog_run (GTK_DIALOG (dialog));
      gint selected = gtk_combo_box_get_active (GTK_COMBO_BOX (choices));
      gtk_widget_destroy (dialog);
      if (response == GTK_RESPONSE_ACCEPT && selected >= 0 &&
          (!gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)) ||
           file_op_confirm_save ()))
        {
          gchar *path = g_build_filename (directory, g_ptr_array_index (names, selected), NULL);
          if (open_document (path, FALSE))
            g_clear_pointer (&document_location, g_free);
          g_free (path);
        }
    }
  g_ptr_array_unref (names);
  g_free (directory);
}

static void
show_save_status (guint errors)
{
  GtkStatusbar *bar = GTK_STATUSBAR (lookup_widget (app->window_main, "main_statusbar"));
  guint context = gtk_statusbar_get_context_id (bar, "Save");
  gchar *message;

  if (errors)
    message = g_strdup_printf (ngettext ("Saved with %u assembly error.",
                                         "Saved with %u assembly errors.", errors),
                               errors);
  else
    message = g_strdup (_("Saved. Assembly check passed."));

  gtk_statusbar_pop (bar, context);
  gtk_statusbar_push (bar, context, message);
  g_free (message);
}

static gboolean
save_document (const gchar *location, gboolean replace)
{
  gchar *text = gui_editor_get_text (app->editor);
  GError *error = NULL;

  if (!write_source (location, text, &error))
    {
      report_file_error (_("Could not save %s.\n%s"), location, error);
      g_free (text);
      return FALSE;
    }

  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);
  if (replace)
    remember_document (location);
  remember_recent (location);
  show_save_status (eef_asm_validate_editor (text));

  g_free (text);
  return TRUE;
}

void
file_op_editor_new (void)
{
  const gchar *source = "\n;<Program title>\n\njmp start\n\n;data\n\n\n"
                         ";code\n\nstart: nop\n\n\nhlt";

  if (gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)) &&
      !file_op_confirm_save ())
    return;

  g_clear_pointer (&document_location, g_free);
  gui_editor_clear_all_marks (app->editor);
  gui_editor_set_text (app->editor, source);
  gui_editor_goto_line (app->editor, 13);
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);
}

GtkWidget *
create_file_dialog (const gchar *title, GtkFileChooserAction action, const gchar *stock)
{
  GtkWidget *dialog = gtk_file_chooser_dialog_new (title, GTK_WINDOW (app->window_main),
                                                   action, GTK_STOCK_CANCEL,
                                                   GTK_RESPONSE_CANCEL, stock,
                                                   GTK_RESPONSE_ACCEPT, NULL);
  GtkFileChooser *chooser = GTK_FILE_CHOOSER (dialog);
  GtkFileFilter *filter = gtk_file_filter_new ();

  if (last_folder_uri)
    gtk_file_chooser_set_current_folder_uri (chooser, last_folder_uri);
  else
    {
      const gchar *directory = g_get_user_special_dir (G_USER_DIRECTORY_DOCUMENTS);

      if (directory)
        gtk_file_chooser_set_current_folder (chooser, directory);
    }

#ifdef ENABLE_GIO_FILE_OP
  gtk_file_chooser_set_local_only (chooser, FALSE);
#endif
  gtk_file_chooser_set_do_overwrite_confirmation (chooser,
                                                  action == GTK_FILE_CHOOSER_ACTION_SAVE);
  gtk_dialog_set_default_response (GTK_DIALOG (dialog), GTK_RESPONSE_ACCEPT);

  gtk_file_filter_set_name (filter, _("ASM Files"));
  gtk_file_filter_add_pattern (filter, "*.asm");
  gtk_file_chooser_add_filter (chooser, filter);
  filter = gtk_file_filter_new ();
  gtk_file_filter_set_name (filter, _("All Files"));
  gtk_file_filter_add_pattern (filter, "*");
  gtk_file_chooser_add_filter (chooser, filter);
  return dialog;
}

static gchar *
choose_location (const gchar *title, GtkFileChooserAction action, const gchar *stock)
{
  GtkWidget *dialog = create_file_dialog (title, action, stock);
  GtkFileChooser *chooser = GTK_FILE_CHOOSER (dialog);
  gchar *location = NULL;

  if (action == GTK_FILE_CHOOSER_ACTION_SAVE && document_location &&
      !is_uri (document_location))
    {
      gchar *basename = g_path_get_basename (document_location);
      gchar *name = g_filename_display_name (basename);

      gtk_file_chooser_set_current_name (chooser, name);
      g_free (name);
      g_free (basename);
    }

  if (gtk_dialog_run (GTK_DIALOG (dialog)) == GTK_RESPONSE_ACCEPT)
    {
      location = gtk_file_chooser_get_filename (chooser);
#ifdef ENABLE_GIO_FILE_OP
      if (!location)
        location = gtk_file_chooser_get_uri (chooser);
#endif
      g_free (last_folder_uri);
      last_folder_uri = gtk_file_chooser_get_current_folder_uri (chooser);
    }

  gtk_widget_destroy (dialog);
  return location;
}

static gboolean
save_as (const gchar *title)
{
  gchar *location = choose_location (title, GTK_FILE_CHOOSER_ACTION_SAVE, GTK_STOCK_SAVE);
  gboolean saved = location && save_document (location, TRUE);

  g_free (location);
  return saved;
}

gboolean
file_op_editor_save (void)
{
  if (document_location)
    return save_document (document_location, FALSE);
  return save_as (_("Save File"));
}

void
file_op_editor_save_as (void)
{
  save_as (_("Save File As"));
}

void
file_op_editor_open (void)
{
  gchar *location;

  if (gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)) &&
      !file_op_confirm_save ())
    return;

  location = choose_location (_("Open File"), GTK_FILE_CHOOSER_ACTION_OPEN, GTK_STOCK_OPEN);
  if (location && open_document (location, TRUE))
    remember_recent (location);
  g_free (location);
}

void
file_op_listing_save (gchar *text)
{
  gchar *location = choose_location (_("Save Listing"), GTK_FILE_CHOOSER_ACTION_SAVE,
                                      GTK_STOCK_SAVE);
  GError *error = NULL;

  if (!location)
    return;

  if (write_source (location, text, &error))
    remember_recent (location);
  else
    report_file_error (_("Could not save %s.\n%s"), location, error);

  g_free (location);
}

gboolean
file_op_confirm_save (void)
{
  GtkWidget *dialog = gtk_message_dialog_new (GTK_WINDOW (app->window_main),
                                               GTK_DIALOG_DESTROY_WITH_PARENT,
                                               GTK_MESSAGE_QUESTION, GTK_BUTTONS_NONE,
                                               "%s", _("Save your changes?"));
  gint response;

  gtk_message_dialog_format_secondary_text (GTK_MESSAGE_DIALOG (dialog), "%s",
                                            _("Unsaved changes will be lost if you discard them."));
  gtk_window_set_resizable (GTK_WINDOW (dialog), FALSE);
  gtk_dialog_add_button (GTK_DIALOG (dialog), GTK_STOCK_DISCARD, GTK_RESPONSE_CLOSE);
  gtk_dialog_add_button (GTK_DIALOG (dialog), GTK_STOCK_CANCEL, GTK_RESPONSE_CANCEL);
  gtk_dialog_add_button (GTK_DIALOG (dialog), GTK_STOCK_SAVE, GTK_RESPONSE_OK);
  gtk_dialog_set_default_response (GTK_DIALOG (dialog), GTK_RESPONSE_CANCEL);

  response = gtk_dialog_run (GTK_DIALOG (dialog));
  gtk_widget_destroy (dialog);
  if (response == GTK_RESPONSE_OK)
    return file_op_editor_save ();
  return response == GTK_RESPONSE_CLOSE;
}
