/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.

  Modified 2026-12-09 for AZ47 8085 Sim error recovery.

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

#include "callbacks.h"
#include "zt47-paths.h"
#include "config.h"
#include "interface.h"
#include "gui-app.h"
#include "gui-editor.h"
#include "8085-asm.h"
#include "asm-source.h"
#include "gui-view.h"
#include "bridge.h"
#include "asm-listing.h"
#include "file-op.h"
#include "gui-debugger.h"
#include "gui-keybinds.h"
#include "gui-theme.h"
#include "gui-list-memory.h"
#include "gui-list-io.h"

#define DEFAULT_LOAD_ADDR 0x4200

GUIEditor *edit = NULL;
GtkWidget *wind = NULL;
GtkWidget *tutorial = NULL;
GtkWidget *filew = NULL;

gboolean
on_window_main_delete_event (GtkWidget * widget,
							 GdkEvent * event, gpointer user_data)
{
  if (gtk_text_buffer_get_modified ((GtkTextBuffer *)app->editor->buffer))
	{
	  if (!file_op_confirm_save())
		return TRUE;
	}
  gui_app_destroy ();
  return FALSE;
}

gint
conv_hex_to_dec (gchar * hex)
{
  return strtoul ((const char *) hex, NULL, 16);
}

GString *
conv_dec_to_hex (gint dec)
{
  GString *hex;
  hex = g_string_new ("");

  if (dec == 0)
	{
	  g_string_append (hex, "0");
	  return hex;
	}

  while (dec)
	{
	  gint lfbits;
	  gchar digit[2] = "X";
	  lfbits = dec & 0xF;

	  if (lfbits < 10)
		digit[0] = '0' + lfbits;
	  else
		digit[0] = 'A' + lfbits - 10;

	  g_string_prepend (hex, digit);

	  dec >>= 4;
	}

  return hex;
}

void
on_new1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  file_op_editor_new ();
}


void
on_open1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  file_op_editor_open ();
}


void
on_save1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  file_op_editor_save ();
}


void
on_save_as1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  file_op_editor_save_as ();
}


void
on_print_activate (GtkAction * menuitem, gpointer user_data)
{
  g_assert (app->editor);
  gui_editor_print (app->editor);
}

void on_font_select_activate (GtkAction * menuitem, gpointer user_data)
{
  GtkWidget *font_selection_dialog = NULL;
  const gchar *font_name = gui_editor_get_font (app->editor);
  gint action = 0;
  g_assert (app->editor);
  font_selection_dialog = gtk_font_chooser_dialog_new (_("Select font"), NULL);
  gtk_font_chooser_set_font (GTK_FONT_CHOOSER (font_selection_dialog), font_name);
  action = gtk_dialog_run (GTK_DIALOG (font_selection_dialog));
  switch (action) 
  {
    case GTK_RESPONSE_OK:
      {
        gchar *chosen_font = gtk_font_chooser_get_font (GTK_FONT_CHOOSER (font_selection_dialog));
        if (chosen_font)
          {
            gui_editor_set_font_and_save (app->editor, chosen_font);
            g_free (chosen_font);
          }
      }
      break;
    default:
      break;
  }
  
  gtk_widget_destroy(font_selection_dialog);
}

void
on_quit1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  if (gtk_text_buffer_get_modified ((GtkTextBuffer *)app->editor->buffer))
	{
	  if (!file_op_confirm_save())
		return;
	}
  gtk_main_quit ();
}


void
on_registers1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  eef_reset_reg ();
  gui_view_update_reg_flag (FALSE);
}


void
on_flags1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  eef_reset_flag ();
  gui_view_update_reg_flag (FALSE);
}


void
on_io_ports1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  eef_reset_io ();
  gui_view_update_io_mem ();
  gui_list_io_update ();
}


void
on_main_memory1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  eef_reset_mem ();
  gui_view_update_io_mem ();
  gui_list_memory_update ();
  gui_debugger_refresh_disassembly ();
}


void
on_reset_all1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  (void) menuitem;
  (void) user_data;
  if (b_get_state () != B_STATE_IDLE)
    b_debug_stop ();
  eef_reset_all ();
  gui_debugger_clear ();
  gui_view_update_reg_flag (TRUE);
  gui_view_update_io_mem ();
  gui_list_io_update ();
  gui_list_memory_update ();
  gui_debugger_refresh_disassembly ();
}

void
on_zoom_in_activate (GtkAction *action, gpointer data)
{
  (void) action;
  (void) data;
  if (app && app->editor)
    gui_editor_adjust_font_size (app->editor, 1);
}

void
on_zoom_out_activate (GtkAction *action, gpointer data)
{
  (void) action;
  (void) data;
  if (app && app->editor)
    gui_editor_adjust_font_size (app->editor, -1);
}

void
on_keybindings_activate (GtkAction *action, gpointer data)
{
  (void) action;
  (void) data;
  if (app && app->window_main)
    gui_keybinds_show_dialog (GTK_WINDOW (app->window_main));
}


static gint
editor_load_address (void)
{
  GtkWidget *widget = lookup_widget (app->window_main, "main_entry_sa");
  const gchar *text = gtk_entry_get_text (GTK_ENTRY (widget));
  gint address;

  if (!*text)
    return DEFAULT_LOAD_ADDR;
  return asm_util_parse_number (text, &address) ? address : -1;
}

guint
eef_asm_validate_editor (const gchar *text)
{
  return eef_asm_validate (text, editor_load_address ());
}

static gboolean
assemble_editor (void)
{
  if (b_get_state () != B_STATE_IDLE)
    return FALSE;

  gchar *text = gui_editor_get_text (app->editor);
  gboolean success = b_assemble (text, editor_load_address ());
  g_free (text);

  if (!success)
    gui_app_show_msg (GTK_MESSAGE_WARNING, _("Program has errors. Check the Message pane."));
  return success;
}

void
on_assemble1_activate (GtkMenuItem *menuitem, gpointer user_data)
{
  assemble_editor ();
}

static gboolean
can_run_editor (void)
{
  BState state = b_get_state ();
  return state == B_STATE_DEBUG || (state == B_STATE_IDLE && assemble_editor ());
}

void
on_execute1_activate (GtkMenuItem *menuitem, gpointer user_data)
{
  if (can_run_editor () && !b_execute ())
    gui_app_show_msg (GTK_MESSAGE_ERROR, _("Error executing program"));
}

void
on_step_in1_activate (GtkMenuItem *menuitem, gpointer user_data)
{
  if (can_run_editor () && !b_resume_execution (B_TRACE_IN))
    gui_app_show_msg (GTK_MESSAGE_ERROR, _("Could not step into the instruction"));
}

void
on_step_over1_activate (GtkMenuItem *menuitem, gpointer user_data)
{
  if (can_run_editor () && !b_resume_execution (B_TRACE_OVER))
    gui_app_show_msg (GTK_MESSAGE_ERROR, _("Could not step over the instruction"));
}

void
on_step_out1_activate (GtkMenuItem *menuitem, gpointer user_data)
{
  if (can_run_editor () && !b_resume_execution (B_TRACE_OUT))
    gui_app_show_msg (GTK_MESSAGE_ERROR, _("Could not step out of the subroutine"));
}

void
on_toggle_breakpoint1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  b_toggle_breakpoint ();
}


void
on_clear_all_breakpoints1_activate (GtkMenuItem * menuitem,
									gpointer user_data)
{
  gui_editor_clear_all_marks (app->editor);
}


void
on_stop_execution1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  b_debug_stop ();
}


void
on_help_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  gchar *html_file_name = NULL;
  gchar *root = zt47_get_runtime_root ();
  (void) menuitem;
  (void) user_data;

  if (root)
    {
      html_file_name = g_build_filename (root, "share", "doc", PACKAGE, "help", "userguide.htm", NULL);
      if (!g_file_test (html_file_name, G_FILE_TEST_IS_REGULAR))
        {
          g_free (html_file_name);
          html_file_name = g_build_filename (root, "SharedSupport", "help", "userguide.htm", NULL);
        }
      if (!g_file_test (html_file_name, G_FILE_TEST_IS_REGULAR))
        {
          g_free (html_file_name);
          html_file_name = g_build_filename (root, "help", "userguide.htm", NULL);
        }
      g_free (root);
    }
  if (!html_file_name || !g_file_test (html_file_name, G_FILE_TEST_IS_REGULAR))
    {
      g_free (html_file_name);
      html_file_name = g_build_filename (PACKAGE_HELP_DIR, "userguide.htm", NULL);
    }
  if (!html_file_name || !g_file_test (html_file_name, G_FILE_TEST_IS_REGULAR))
    {
      g_free (html_file_name);
      gchar *cwd = g_get_current_dir ();
      html_file_name = g_build_filename (cwd, "doc", "help", "userguide.htm", NULL);
      g_free (cwd);
    }

  if (g_file_test (html_file_name, G_FILE_TEST_IS_REGULAR))
    {
      gchar *html_help_uri = g_filename_to_uri (html_file_name, NULL, NULL);
      if (html_help_uri)
        {
          GError *uri_err = NULL;
          if (!gtk_show_uri_on_window (GTK_WINDOW (app->window_main), html_help_uri, GDK_CURRENT_TIME, &uri_err))
            {
              g_clear_error (&uri_err);
              g_app_info_launch_default_for_uri (html_help_uri, NULL, NULL);
            }
          g_free (html_help_uri);
        }
    }
  else
    show_tutorial ();

  g_free (html_file_name);
}


void
on_assembler_tutorial1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  show_tutorial ();
}


void
on_about1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  /* create about box */
  create_dialog_about ();
}


void
show_hide_side_pane (GtkToggleAction * menuitem, gpointer user_data)
{
  GtkWidget *side_pane;
  side_pane = lookup_widget (app->window_main, "zt47_inspector");
  if (gtk_toggle_action_get_active (menuitem))
	  gtk_widget_hide (side_pane);
  else
	  gtk_widget_show (side_pane);
}


void
on_main_io_set_clicked (GtkButton * button, gpointer user_data)
{

}

static void
entry_to_mm (gchar * entry_name, gchar * spin_name, guint8 * base)
{
  GtkSpinButton *sb;
  GtkEntry *entry;
  const gchar *s;
  gint val;

  g_assert (spin_name);
  g_assert (base);

  sb = GTK_SPIN_BUTTON (lookup_widget (app->window_main, spin_name));
  g_assert (sb);

  entry = GTK_ENTRY (lookup_widget (app->window_main, entry_name));
  g_assert (entry);

  s = gtk_entry_get_text (entry);

  if (b_get_state () == B_STATE_RUNNING)
    return;

  if (!asm_util_parse_number (s, &val) || val < 0 || val > 255)
	{
	  gui_app_show_msg (GTK_MESSAGE_INFO,
						_("Enter a valid number within range"));
	  return;
	}

  base[(gint) gtk_spin_button_get_value (sb)] = val;
  if (!strcmp (entry_name,"main_mem_entry"))
    gui_list_memory_update_single (gtk_spin_button_get_value_as_int (sb));
  if (!strcmp (entry_name,"main_io_entry"))
    gui_list_io_update_single (gtk_spin_button_get_value_as_int (sb));
}

static void
spin_to_entry (GtkSpinButton * sb, gchar * entry_name, guint8 * base)
{
  GtkEntry *entry;
  gint val, addr;
  gchar s[10] = "";
  g_assert (base);
  g_assert (sb);
  g_assert (entry_name);
  /* set the value to text box */

  entry = GTK_ENTRY (lookup_widget (app->window_main, entry_name));
  g_assert (entry);

  addr = gtk_spin_button_get_value (GTK_SPIN_BUTTON (sb));
  g_assert (0 <= addr && addr < 65536);
  val = base[addr];

  g_ascii_dtostr (s, 10, val);


  gtk_entry_set_text (entry, s);
}

void
on_main_io_spin_changed (GtkEditable * editable, gpointer user_data)
{
  spin_to_entry (GTK_SPIN_BUTTON (editable), "main_io_entry", sys.io);
}


void
on_main_io_update_clicked (GtkButton * button, gpointer user_data)
{
  entry_to_mm ("main_io_entry", "main_io_spin", sys.io);
}


void
on_main_mem_spin_changed (GtkEditable * editable, gpointer user_data)
{
  spin_to_entry (GTK_SPIN_BUTTON (editable), "main_mem_entry", sys.mem);

}


void
on_main_mem_update_clicked (GtkButton * button, gpointer user_data)
{
  entry_to_mm ("main_mem_entry", "main_mem_spin", sys.mem);
}

void
on_show_listing1_activate (GtkMenuItem * menuitem, gpointer user_data)
{
  GString *list;
  GtkWidget *cont;

  if (!assemble_editor () || !b_get_src ())
    return;

  list = asm_listing_generate (b_get_src ());

  //gui_editor_set_text (app->editor, list->str);

  /* show */
  wind = create_window_listing ();
  cont = lookup_widget (wind, "listing_vbox");
  g_assert (cont);
  edit = gui_editor_new ();
  g_assert (edit);
  gui_editor_show (edit);
  gui_editor_set_text (edit, list->str);
  gui_editor_set_readonly (edit, TRUE);
  gtk_box_pack_end (GTK_BOX (cont), edit->scroll, TRUE, TRUE, 0);
  gtk_window_maximize (GTK_WINDOW (wind));
  gtk_widget_show_all (wind);
  /* TODO clean up of listing window editor on delete event */

  /* clean up */
  g_string_free (list, TRUE);
}

void
on_listing_save_clicked (GtkButton * button, gpointer user_data)
{
  gchar *ltext;
  //i_save ();
  /* FIXME : the save dialog is getting hung in listing window! */
  g_assert (edit);
  ltext = gui_editor_get_text (edit);
  file_op_listing_save (ltext);
  g_free (ltext);
}

void
on_listing_print_clicked (GtkButton * button, gpointer user_data)
{
  g_assert (edit);
  gui_editor_print (edit);
}

void
on_main_but_to_hex_clicked (GtkButton * button, gpointer user_data)
{
  GtkWidget *hex_entry, *dec_entry;
  GString *hex;
  gint dec;

  hex_entry = lookup_widget (app->window_main, "main_entry_hex");
  g_assert (hex_entry);
  dec_entry = lookup_widget (app->window_main, "main_entry_dec");
  g_assert (dec_entry);

  if (!asm_util_parse_number (gtk_entry_get_text (GTK_ENTRY (dec_entry)), &dec))
    {
      gui_app_show_msg (GTK_MESSAGE_WARNING, _("Enter a valid decimal number"));
      return;
    }
  hex = conv_dec_to_hex (dec);

  gtk_entry_set_text (GTK_ENTRY (hex_entry), hex->str);
  g_string_free (hex, TRUE);

}


void
on_main_but_to_dec_clicked (GtkButton * button, gpointer user_data)
{
  GtkWidget *hex_entry, *dec_entry;
  gchar *hex;
  gint dec;
  GString *dec_t;

  hex_entry = lookup_widget (app->window_main, "main_entry_hex");
  g_assert (hex_entry);
  dec_entry = lookup_widget (app->window_main, "main_entry_dec");
  g_assert (dec_entry);

  hex = (gchar *) gtk_entry_get_text (GTK_ENTRY (hex_entry));
  dec = conv_hex_to_dec (hex);

  dec_t = g_string_new ("");
  g_string_printf (dec_t, "%d", dec);
  gtk_entry_set_text (GTK_ENTRY (dec_entry), dec_t->str);
  g_string_free (dec_t, TRUE);

}

void
on_main_entry_dec_activate (GtkEntry * entry, gpointer user_data)
{
  on_main_but_to_hex_clicked (NULL, NULL);
}


void
on_main_entry_hex_activate (GtkEntry * entry, gpointer user_data)
{
  on_main_but_to_dec_clicked (NULL, NULL);
}

void
on_start_but_tutorial_clicked (GtkButton * button, gpointer user_data)
{
  show_tutorial ();
  on_start_but_close_clicked (button, NULL);
}


void
on_start_but_open_clicked (GtkButton * button, gpointer user_data)
{
  on_open1_activate (NULL, NULL);
  on_start_but_close_clicked (button, NULL);
}


void
on_start_but_close_clicked (GtkButton * button, gpointer user_data)
{
  GtkWidget *swd;

  swd = lookup_widget (GTK_WIDGET (button), "window_start");
  gtk_widget_destroy (swd);
}

static void
set_io_list_address (GtkEntry *entry)
{
  gint address;
  if (!asm_util_parse_number (gtk_entry_get_text (entry), &address) ||
      address < 0 || address > EEF_DATA_T_MAX)
    {
      gui_app_show_msg (GTK_MESSAGE_INFO, _("Enter an I/O port from 00h through FFh."));
      return;
    }
  gchar text[4];
  g_snprintf (text, sizeof text, "%02Xh", address);
  gtk_entry_set_text (entry, text);
  gui_list_io_set_start (address);
  gui_list_io_update ();
}

void
on_io_list_start_clicked (GtkButton *button, gpointer data)
{
  set_io_list_address (GTK_ENTRY (lookup_widget (app->window_main, "io_list_start")));
}

void
on_io_list_start_changed (GtkEntry *entry, gpointer data)
{
  set_io_list_address (entry);
}
void
show_tutorial ()
{
  GString* tutorial_text = read_tutorial ();
  GtkWidget *cont;

  /* show */
  tutorial = create_window_tutorial ();
  cont = lookup_widget (tutorial, "tutorial_vbox");
  g_assert (cont);
  edit = gui_editor_new ();
  g_assert (edit);
  gui_editor_show (edit);
  if (tutorial_text == NULL)
  {
    tutorial_text = g_string_new (_("The tutorial file, asm-guide.txt, was not found. It should be present in directory - "));
    g_string_append (tutorial_text, PACKAGE_DOC_DIR);  
  }
  gui_editor_set_text (edit, tutorial_text->str);
  gui_editor_set_readonly (edit, TRUE);
  gui_editor_set_show_line_numbers (edit, FALSE);
  gtk_box_pack_end (GTK_BOX (cont), edit->scroll, TRUE, TRUE, 0);
  gtk_window_maximize (GTK_WINDOW (tutorial));
  gtk_widget_show_all (tutorial);

  /* clean up */
  g_string_free (tutorial_text, TRUE);
}

void
on_line_mark_activated (GtkSourceView *view, GtkTextIter *iter,
                        GdkEventButton *event, gpointer editor)
{
  if ((event->button == 1) && (event->type == GDK_BUTTON_PRESS))
  {
    gint line_no = gtk_text_iter_get_line (iter);
    gui_editor_toggle_mark_at_line ((GUIEditor *) editor, line_no);
  }
}

void
on_debug_activate (GtkAction *action, gpointer data)
{
  (void) action;
  (void) data;
  if (b_get_state () == B_STATE_IDLE && assemble_editor ())
    b_enter_debug_mode ();
}

void
on_theme_settings_activate (GtkAction *action, gpointer data)
{
  (void) action;
  (void) data;
  gui_theme_show_settings_dialog (GTK_WINDOW (app->window_main));
}

void
on_pause_execution_activate (GtkAction *action, gpointer data)
{
  b_pause_execution ();
}

void
on_continue_execution_activate (GtkAction *action, gpointer data)
{
  b_continue_execution ();
}

void
on_run_to_cursor_activate (GtkAction *action, gpointer data)
{
  GtkTextBuffer *buffer = GTK_TEXT_BUFFER (app->editor->buffer);
  GtkTextIter cursor;
  gtk_text_buffer_get_iter_at_mark (buffer, &cursor, gtk_text_buffer_get_insert (buffer));
  const gint line = gtk_text_iter_get_line (&cursor);
  if (b_get_state () == B_STATE_DEBUG)
    b_run_to_cursor (line);
  else if (b_get_state () == B_STATE_IDLE)
    {
      gchar *source = gui_editor_get_text (app->editor);
      b_assemble_to_cursor (source, editor_load_address (), line);
      g_free (source);
    }
}

enum { WATCH_ADDRESS, WATCH_TEXT, WATCH_ENABLED };

typedef struct
{
  GtkListStore *store;
  GtkTreeView *view;
  GtkEntry *entry;
} WatchpointDialog;

static void
watchpoint_row (GtkListStore *store, guint address, gboolean enabled, GtkTreeIter *iter)
{
  gchar name[6];
  g_snprintf (name, sizeof name, "%04Xh", address);
  gtk_list_store_insert_with_values (store, iter, -1, WATCH_ADDRESS, address,
                                     WATCH_TEXT, name, WATCH_ENABLED, enabled, -1);
}

static gboolean
parse_watchpoint_address (const gchar *text, guint *value)
{
  guint number = 0;
  gint digit;

  while (g_ascii_isspace (*text))
    ++text;
  if (g_ascii_strncasecmp (text, "0x", 2) == 0)
    text += 2;
  if (!g_ascii_isxdigit (*text))
    return FALSE;

  while ((digit = g_ascii_xdigit_value (*text)) >= 0)
    {
      number = (number << 4) | digit;
      if (number > EEF_ADDR_T_MAX)
        return FALSE;
      ++text;
    }

  if (*text == 'h' || *text == 'H')
    ++text;
  while (g_ascii_isspace (*text))
    ++text;
  if (*text)
    return FALSE;

  *value = number;
  return TRUE;
}

static void
on_watchpoint_entry_changed (GtkEditable *editable, gpointer unused)
{
  (void) unused;
  gtk_entry_set_icon_from_icon_name (GTK_ENTRY (editable), GTK_ENTRY_ICON_SECONDARY, NULL);
}

static void
watchpoint_add (GtkWidget *control, gpointer data)
{
  WatchpointDialog *controls = data;
  const gchar *text = gtk_entry_get_text (controls->entry);
  guint address = 0;

  (void) control;
  if (!parse_watchpoint_address (text, &address))
    {
      gtk_entry_set_icon_from_icon_name (controls->entry, GTK_ENTRY_ICON_SECONDARY,
                                        "dialog-error-symbolic");
      gtk_entry_set_icon_tooltip_text (controls->entry, GTK_ENTRY_ICON_SECONDARY,
                                      _("Enter a hexadecimal address from 0000h through FFFFh."));
      gtk_widget_grab_focus (GTK_WIDGET (controls->entry));
      return;
    }

  GtkTreeModel *model = GTK_TREE_MODEL (controls->store);
  GtkTreeIter iter;
  gboolean found = FALSE;
  for (gboolean valid = gtk_tree_model_get_iter_first (model, &iter); valid;
       valid = gtk_tree_model_iter_next (model, &iter))
    {
      guint existing;
      gtk_tree_model_get (model, &iter, WATCH_ADDRESS, &existing, -1);
      if (existing == address)
        {
          found = TRUE;
          break;
        }
    }

  if (found)
    gtk_list_store_set (controls->store, &iter, WATCH_ENABLED, TRUE, -1);
  else
    watchpoint_row (controls->store, address, TRUE, &iter);
  b_set_memory_watchpoint (address, B_WATCHPOINT_ENABLED);

  GtkTreePath *path = gtk_tree_model_get_path (model, &iter);
  gtk_tree_view_set_cursor (controls->view, path, NULL, FALSE);
  gtk_tree_view_scroll_to_cell (controls->view, path, NULL, FALSE, 0, 0);
  gtk_tree_path_free (path);
  gtk_entry_set_icon_from_icon_name (controls->entry, GTK_ENTRY_ICON_SECONDARY, NULL);
  gtk_entry_set_text (controls->entry, "");
}

static void
watchpoint_remove (GtkButton *button, gpointer data)
{
  WatchpointDialog *controls = data;
  GtkTreeIter iter;
  guint address;
  (void) button;
  if (gtk_tree_selection_get_selected (gtk_tree_view_get_selection (controls->view), NULL, &iter))
    {
      gtk_tree_model_get (GTK_TREE_MODEL (controls->store), &iter, WATCH_ADDRESS, &address, -1);
      b_set_memory_watchpoint (address, B_WATCHPOINT_NONE);
      gtk_list_store_remove (controls->store, &iter);
    }
}

static gboolean
on_watchpoint_view_key (GtkWidget *widget, GdkEventKey *event, gpointer data)
{
  (void) widget;
  if (event->keyval == GDK_KEY_Delete || event->keyval == GDK_KEY_KP_Delete)
    {
      watchpoint_remove (NULL, data);
      return TRUE;
    }
  return FALSE;
}

static void
watchpoint_toggle (GtkCellRendererToggle *renderer, gchar *path, gpointer data)
{
  GtkListStore *store = data;
  GtkTreeModel *model = GTK_TREE_MODEL (store);
  GtkTreeIter iter;
  guint address;
  gboolean enabled;
  if (gtk_tree_model_get_iter_from_string (model, &iter, path))
    {
      gtk_tree_model_get (model, &iter, WATCH_ADDRESS, &address, WATCH_ENABLED, &enabled, -1);
      b_set_memory_watchpoint (address, enabled ? B_WATCHPOINT_DISABLED : B_WATCHPOINT_ENABLED);
      gtk_list_store_set (store, &iter, WATCH_ENABLED, !enabled, -1);
    }
}

void
on_watchpoints_activate (GtkAction *action, gpointer data)
{
  GtkWidget *dialog = gtk_dialog_new_with_buttons (_("Memory Write Watchpoints"),
    GTK_WINDOW (app->window_main), GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT,
    _("_Close"), GTK_RESPONSE_CLOSE, NULL);
  GtkWidget *content = gtk_dialog_get_content_area (GTK_DIALOG (dialog));
  GtkWidget *tools = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 5);
  GtkWidget *scroller = gtk_scrolled_window_new (NULL, NULL);
  GtkWidget *entry = gtk_entry_new ();
  GtkWidget *add = gtk_button_new_with_mnemonic (_("_Add"));
  GtkWidget *remove = gtk_button_new_with_mnemonic (_("_Remove"));
  GtkWidget *address_label = gtk_label_new_with_mnemonic (_("_Address"));
  GtkListStore *store = gtk_list_store_new (3, G_TYPE_UINT, G_TYPE_STRING, G_TYPE_BOOLEAN);
  GtkWidget *view = gtk_tree_view_new_with_model (GTK_TREE_MODEL (store));
  GtkCellRenderer *toggle = gtk_cell_renderer_toggle_new ();
  WatchpointDialog controls = { store, GTK_TREE_VIEW (view), GTK_ENTRY (entry) };
  GtkTreeIter iter;

  gtk_window_set_default_size (GTK_WINDOW (dialog), 355, 285);
  gtk_container_set_border_width (GTK_CONTAINER (content), 10);
  gtk_box_set_spacing (GTK_BOX (content), 6);
  gtk_label_set_mnemonic_widget (GTK_LABEL (address_label), entry);
  gtk_entry_set_width_chars (GTK_ENTRY (entry), 8);
  gtk_entry_set_placeholder_text (GTK_ENTRY (entry), "0000h");
  gtk_entry_set_max_length (GTK_ENTRY (entry), 12);
  gtk_box_pack_start (GTK_BOX (tools), address_label, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (tools), entry, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (tools), add, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (tools), remove, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (content), tools, FALSE, TRUE, 0);
  gtk_container_add (GTK_CONTAINER (scroller), view);
  gtk_box_pack_start (GTK_BOX (content), scroller, TRUE, TRUE, 0);
  gtk_tree_view_insert_column_with_attributes (controls.view, -1, _("Enabled"), toggle,
                                               "active", WATCH_ENABLED, NULL);
  gtk_tree_view_insert_column_with_attributes (controls.view, -1, _("Address"),
                                               gtk_cell_renderer_text_new (),
                                               "text", WATCH_TEXT, NULL);
  gtk_tree_sortable_set_sort_column_id (GTK_TREE_SORTABLE (store), WATCH_ADDRESS, GTK_SORT_ASCENDING);
  for (guint address = 0; address <= EEF_ADDR_T_MAX; ++address)
    {
      const BWatchpoint watchpoint = b_get_memory_watchpoint (address);
      if (watchpoint != B_WATCHPOINT_NONE)
        watchpoint_row (store, address, watchpoint == B_WATCHPOINT_ENABLED, &iter);
    }
  g_signal_connect (toggle, "toggled", G_CALLBACK (watchpoint_toggle), store);
  g_signal_connect (add, "clicked", G_CALLBACK (watchpoint_add), &controls);
  g_signal_connect (entry, "activate", G_CALLBACK (watchpoint_add), &controls);
  g_signal_connect (entry, "changed", G_CALLBACK (on_watchpoint_entry_changed), NULL);
  g_signal_connect (remove, "clicked", G_CALLBACK (watchpoint_remove), &controls);
  g_signal_connect (view, "key-press-event", G_CALLBACK (on_watchpoint_view_key), &controls);
  gtk_widget_show_all (content);
  gtk_widget_grab_focus (entry);
  gtk_dialog_run (GTK_DIALOG (dialog));
  gtk_widget_destroy (dialog);
  g_object_unref (store);
}

