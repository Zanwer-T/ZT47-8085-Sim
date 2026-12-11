/*
  Copyright (C) 2010  Debajit Biswas <http://launchpad.net/~debjitbis08>
  Copyright (C) 2018  Onkar Shinde <onkarshinde@gmail.com>

  This file is part of GNUSim8085.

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
/* ZT47-8085-Sim changes, 2026-12-09: full 0000h-FFFFh I/O-style Address/Data memory table. */

#include "gui-list-memory.h"
#include "bridge.h"
#include "gui-app.h"
#include "gui-debugger.h"
#include "gui-view.h"
#include "memory-input.h"

enum
{
  MEM_COL_ADDR_HEX,
  MEM_COL_ADDR_DEC,
  MEM_COL_DATA_HEX,
  MEM_COL_DATA_DEC,
  MEM_COL_COUNT
};

static GtkTreeView *view;
static GtkEntry *address_entry;
static GtkWidget *write_data_button;
static GtkLabel *selection_label;
static GtkListStore *store;
static GtkTreeViewColumn *columns[MEM_COL_COUNT];
static GtkCellRenderer *renderers[MEM_COL_COUNT];
static eef_addr_t selection;
static gboolean updating_cursor;
static gchar pending_edit_char;

static GtkTreeModel *
ensure_memory_store (void)
{
  if (!store)
    {
      GtkTreeIter iter;
      store = gtk_list_store_new (1, G_TYPE_UINT);
      for (guint address = 0; address <= EEF_ADDR_T_MAX; ++address)
        gtk_list_store_insert_with_values (store, &iter, -1, 0, address, -1);
    }
  return GTK_TREE_MODEL (store);
}

static gboolean
parse_hex (const gchar *text, guint max, guint *value)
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
      if (number > max)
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

static gboolean
parse_dec_byte (const gchar *text, guint *value)
{
  guint number = 0;
  const gchar *p = text;

  while (g_ascii_isspace (*p))
    ++p;
  if (g_ascii_isdigit (*p))
    {
      const gchar *scan = p;
      while (g_ascii_isdigit (*scan))
        {
          number = number * 10 + (*scan - '0');
          if (number > EEF_DATA_T_MAX)
            break;
          ++scan;
        }
      while (g_ascii_isspace (*scan))
        ++scan;
      if (*scan == '\0' && number <= EEF_DATA_T_MAX)
        {
          *value = number;
          return TRUE;
        }
    }

  gint parsed = 0;
  if (asm_util_parse_number ((gchar *) text, &parsed) &&
      parsed >= 0 && parsed <= EEF_DATA_T_MAX)
    {
      *value = (guint) parsed;
      return TRUE;
    }
  return FALSE;
}

static void
refresh_selection (void)
{
  if (!selection_label)
    return;

  const eef_data_t val = sys.mem[selection];
  const gboolean written = gui_debugger_memory_written (selection);
  gchar ascii_part[12] = "";
  if (g_ascii_isprint (val))
    g_snprintf (ascii_part, sizeof ascii_part, "   '%c'", (gchar) val);

  gchar *text = written ?
    g_strdup_printf (_("Selected %04Xh   %02Xh (%u)%s   ·   recent write"),
                     selection, val, (guint) val, ascii_part) :
    g_strdup_printf (_("Selected %04Xh   %02Xh (%u)%s"),
                     selection, val, (guint) val, ascii_part);
  if (!g_str_equal (gtk_label_get_text (selection_label), text))
    gtk_label_set_text (selection_label, text);
  g_free (text);

  if (write_data_button)
    gtk_widget_set_sensitive (write_data_button, b_get_state () != B_STATE_RUNNING);
}

static void
move_to (eef_addr_t address, guint col_index, gboolean scroll, gboolean start_edit)
{
  if (!view || !gtk_tree_view_get_model (view))
    return;

  if (col_index != MEM_COL_DATA_DEC)
    col_index = MEM_COL_DATA_HEX;

  GtkTreePath *path = gtk_tree_path_new_from_indices (address, -1);
  GtkTreeViewColumn *column = columns[col_index];
  GtkCellRenderer *renderer = renderers[col_index];
  const gboolean was_updating = updating_cursor;

  updating_cursor = TRUE;
  selection = address;
  gtk_tree_selection_select_path (gtk_tree_view_get_selection (view), path);
  gtk_tree_view_set_cursor_on_cell (view, path, column, renderer, start_edit);
  updating_cursor = was_updating;

  if (scroll)
    gtk_tree_view_scroll_to_cell (view, path, NULL, FALSE, 0.0f, 0.0f);
  gtk_tree_path_free (path);
  refresh_selection ();
  gtk_widget_queue_draw (GTK_WIDGET (view));
}

static void
on_selection_changed (GtkTreeSelection *tree_sel, gpointer unused)
{
  GtkTreeModel *model = NULL;
  GtkTreeIter iter;
  guint address = 0;

  (void) unused;
  if (updating_cursor)
    return;

  if (gtk_tree_selection_get_selected (tree_sel, &model, &iter))
    {
      gtk_tree_model_get (model, &iter, 0, &address, -1);
      selection = (eef_addr_t) address;
      refresh_selection ();
    }
}

static void
on_cursor_changed (GtkTreeView *tree, gpointer unused)
{
  GtkTreePath *path = NULL;
  GtkTreeViewColumn *column = NULL;

  (void) unused;
  if (updating_cursor)
    return;

  gtk_tree_view_get_cursor (tree, &path, &column);
  if (!path)
    return;

  selection = (eef_addr_t) CLAMP (gtk_tree_path_get_indices (path)[0], 0, EEF_ADDR_T_MAX);
  gtk_tree_path_free (path);
  refresh_selection ();
}

static void
apply_row_colors (GtkCellRenderer *renderer, guint address, gboolean editable_col)
{
  GtkStyleContext *style = gtk_widget_get_style_context (GTK_WIDGET (view));
  GtkTreeSelection *tree_sel = gtk_tree_view_get_selection (view);
  GtkTreePath *path = gtk_tree_path_new_from_indices (address, -1);
  const gboolean row_selected = gtk_tree_selection_path_is_selected (tree_sel, path);
  gtk_tree_path_free (path);

  const eef_data_t value = sys.mem[address];
  const gboolean written = gui_debugger_memory_written (address);
  const gboolean populated = value != 0;
  GdkRGBA foreground, background;
  gboolean colored = FALSE;

  if (!row_selected)
    {
      if (written)
        colored = gtk_style_context_lookup_color (style, "az47_change", &background) &&
                  gtk_style_context_lookup_color (style, "az47_changed_text", &foreground);
      else if (populated)
        colored = gtk_style_context_lookup_color (style, "zt47_memory_used_bg", &background) &&
                  gtk_style_context_lookup_color (style, "zt47_memory_used_fg", &foreground);
    }

  g_object_set (renderer,
                "editable", editable_col && (b_get_state () != B_STATE_RUNNING),
                "weight", (written || populated) ? PANGO_WEIGHT_BOLD : PANGO_WEIGHT_NORMAL,
                NULL);
  if (colored)
    g_object_set (renderer, "cell-background-rgba", &background,
                  "foreground-rgba", &foreground, NULL);
  else
    g_object_set (renderer, "cell-background-set", FALSE,
                  "foreground-set", FALSE, NULL);
}

static void
draw_memory_cell (GtkTreeViewColumn *column, GtkCellRenderer *renderer,
                  GtkTreeModel *model, GtkTreeIter *iter, gpointer col_data)
{
  const guint col_id = GPOINTER_TO_UINT (col_data);
  guint address = 0;
  gchar text[12];

  (void) column;
  gtk_tree_model_get (model, iter, 0, &address, -1);
  const eef_data_t value = sys.mem[address];

  switch (col_id)
    {
    case MEM_COL_ADDR_HEX:
      g_snprintf (text, sizeof text, "%04X", address);
      break;
    case MEM_COL_ADDR_DEC:
      g_snprintf (text, sizeof text, "%u", address);
      break;
    case MEM_COL_DATA_HEX:
      g_snprintf (text, sizeof text, "%02X", value);
      break;
    case MEM_COL_DATA_DEC:
    default:
      g_snprintf (text, sizeof text, "%u", (guint) value);
      break;
    }

  g_object_set (renderer, "text", text, NULL);
  apply_row_colors (renderer, address,
                    col_id == MEM_COL_DATA_HEX || col_id == MEM_COL_DATA_DEC);
}

static void
on_data_hex_edited (GtkCellRendererText *renderer, gchar *path_text,
                    gchar *new_text, gpointer unused)
{
  GtkTreeModel *model = gtk_tree_view_get_model (view);
  GtkTreeIter iter;
  guint address = 0, value = 0;

  (void) renderer;
  (void) unused;
  if (b_get_state () == B_STATE_RUNNING ||
      !gtk_tree_model_get_iter_from_string (model, &iter, path_text))
    return;

  if (!parse_hex (new_text, EEF_DATA_T_MAX, &value))
    {
      gui_app_show_msg (GTK_MESSAGE_INFO, _("Enter a hexadecimal byte from 00 through FF."));
      return;
    }

  gtk_tree_model_get (model, &iter, 0, &address, -1);
  selection = (eef_addr_t) address;
  eef_mem_put ((eef_addr_t) address, (eef_data_t) value);
  gui_list_memory_update_single ((eef_addr_t) address);
  gui_view_update_io_mem ();
}

static void
on_data_dec_edited (GtkCellRendererText *renderer, gchar *path_text,
                    gchar *new_text, gpointer unused)
{
  GtkTreeModel *model = gtk_tree_view_get_model (view);
  GtkTreeIter iter;
  guint address = 0, value = 0;

  (void) renderer;
  (void) unused;
  if (b_get_state () == B_STATE_RUNNING ||
      !gtk_tree_model_get_iter_from_string (model, &iter, path_text))
    return;

  if (!parse_dec_byte (new_text, &value))
    {
      gui_app_show_msg (GTK_MESSAGE_INFO, _("Enter a byte value from 0 through 255."));
      return;
    }

  gtk_tree_model_get (model, &iter, 0, &address, -1);
  selection = (eef_addr_t) address;
  eef_mem_put ((eef_addr_t) address, (eef_data_t) value);
  gui_list_memory_update_single ((eef_addr_t) address);
  gui_view_update_io_mem ();
}

static gboolean
apply_pending_edit_char (gpointer data)
{
  GtkEntry *entry = GTK_ENTRY (data);
  if (pending_edit_char && gtk_widget_get_mapped (GTK_WIDGET (entry)))
    {
      gchar text[2] = { pending_edit_char, '\0' };
      pending_edit_char = '\0';
      gtk_entry_set_text (entry, text);
      gtk_editable_set_position (GTK_EDITABLE (entry), -1);
    }
  pending_edit_char = '\0';
  return G_SOURCE_REMOVE;
}

static void
on_cell_editing_started (GtkCellRenderer *renderer, GtkCellEditable *editable,
                         const gchar *path_text, gpointer unused)
{
  (void) renderer;
  (void) path_text;
  (void) unused;
  if (pending_edit_char && GTK_IS_ENTRY (editable))
    g_idle_add_full (G_PRIORITY_HIGH_IDLE, apply_pending_edit_char,
                     g_object_ref (editable), g_object_unref);
  else
    pending_edit_char = '\0';
}

static gint
measure_glyph_width (void)
{
  GtkWidget *target = view ? GTK_WIDGET (view) : app->window_main;
  PangoContext *context = gtk_widget_get_pango_context (target);
  const PangoFontDescription *base = pango_context_get_font_description (context);
  PangoFontDescription *font = base ? pango_font_description_copy (base) :
                                      pango_font_description_new ();
  PangoLayout *sample = gtk_widget_create_pango_layout (target, "0000000000000000");
  gint sample_width = 0;

  pango_font_description_set_family (font, "monospace");
  pango_layout_set_font_description (sample, font);
  pango_layout_get_pixel_size (sample, &sample_width, NULL);
  pango_font_description_free (font);
  g_object_unref (sample);

  return MAX (7, (sample_width + 15) / 16);
}

void
gui_list_memory_preferred_widths (gint *narrow_width, gint *wide_width)
{
  const gint glyph = measure_glyph_width ();
  const gint col_addr_hex = MAX (106, 13 * glyph + 12);
  const gint col_addr_dec = MAX (76, 8 * glyph + 12);
  const gint col_data_hex = MAX (92, 11 * glyph + 12);
  const gint col_data_dec = MAX (68, 7 * glyph + 12);
  const gint scrollbar = 22;
  const gint base = col_addr_hex + col_addr_dec + col_data_hex + col_data_dec + scrollbar;

  if (narrow_width)
    *narrow_width = base;
  if (wide_width)
    *wide_width = base + 36;
}

static void
layout_columns (gint available)
{
  const gint glyph = measure_glyph_width ();
  const gint w_addr_hex = MAX (102, 13 * glyph + 10);
  const gint w_addr_dec = MAX (72, 8 * glyph + 10);
  const gint w_data_hex = MAX (88, 11 * glyph + 10);
  const gint min_data_dec = MAX (62, 6 * glyph + 10);
  const gint usable = MAX (w_addr_hex + w_addr_dec + w_data_hex + min_data_dec,
                           available - 20);
  const gint extra = MAX (0, usable - (w_addr_hex + w_addr_dec + w_data_hex + min_data_dec));

  gtk_tree_view_column_set_fixed_width (columns[MEM_COL_ADDR_HEX], w_addr_hex + extra / 4);
  gtk_tree_view_column_set_fixed_width (columns[MEM_COL_ADDR_DEC], w_addr_dec + extra / 4);
  gtk_tree_view_column_set_fixed_width (columns[MEM_COL_DATA_HEX], w_data_hex + extra / 4);
  gtk_tree_view_column_set_fixed_width (columns[MEM_COL_DATA_DEC],
                                        min_data_dec + (extra - 3 * (extra / 4)));
}

static void
on_scroller_size (GtkWidget *widget, GtkAllocation *allocation, gpointer unused)
{
  (void) widget;
  (void) unused;
  layout_columns (allocation->width);
}

static guint
visible_rows (void)
{
  GtkTreePath *first = NULL, *last = NULL;
  guint count = 16;

  if (gtk_tree_view_get_visible_range (view, &first, &last))
    {
      count = MAX (1, gtk_tree_path_get_indices (last)[0] -
                      gtk_tree_path_get_indices (first)[0]);
      gtk_tree_path_free (first);
      gtk_tree_path_free (last);
    }
  return count;
}

static guint
active_edit_column (void)
{
  GtkTreePath *path = NULL;
  GtkTreeViewColumn *col = NULL;
  guint target = MEM_COL_DATA_HEX;

  gtk_tree_view_get_cursor (view, &path, &col);
  if (path)
    gtk_tree_path_free (path);
  if (col == columns[MEM_COL_DATA_DEC])
    target = MEM_COL_DATA_DEC;
  return target;
}

static gchar
keyval_to_hex_char (guint keyval)
{
  if (keyval >= GDK_KEY_0 && keyval <= GDK_KEY_9)
    return (gchar) ('0' + (keyval - GDK_KEY_0));
  if (keyval >= GDK_KEY_KP_0 && keyval <= GDK_KEY_KP_9)
    return (gchar) ('0' + (keyval - GDK_KEY_KP_0));
  if (keyval >= GDK_KEY_a && keyval <= GDK_KEY_f)
    return (gchar) ('A' + (keyval - GDK_KEY_a));
  if (keyval >= GDK_KEY_A && keyval <= GDK_KEY_F)
    return (gchar) ('A' + (keyval - GDK_KEY_A));
  return '\0';
}

static gboolean
on_table_key (GtkWidget *widget, GdkEventKey *event, gpointer unused)
{
  gint address = selection;
  const gboolean control = (event->state & GDK_CONTROL_MASK) != 0;
  const gboolean shift = (event->state & GDK_SHIFT_MASK) != 0;
  const guint edit_col = active_edit_column ();

  (void) unused;
  if (event->state & (GDK_MOD1_MASK | GDK_SUPER_MASK))
    return FALSE;

  if (!control)
    {
      const gchar ch = keyval_to_hex_char (event->keyval);
      if (ch && b_get_state () != B_STATE_RUNNING)
        {
          const guint target_col =
            (edit_col == MEM_COL_DATA_DEC && g_ascii_isdigit (ch)) ?
              MEM_COL_DATA_DEC : MEM_COL_DATA_HEX;
          pending_edit_char = ch;
          move_to (selection, target_col, TRUE, TRUE);
          return TRUE;
        }
    }

  switch (event->keyval)
    {
    case GDK_KEY_Tab:
    case GDK_KEY_KP_Tab:
    case GDK_KEY_ISO_Left_Tab:
      {
        GtkWidget *toplevel = gtk_widget_get_toplevel (widget);
        const gboolean backward = shift || event->keyval == GDK_KEY_ISO_Left_Tab;
        if (GTK_IS_WINDOW (toplevel))
          gtk_widget_child_focus (toplevel,
            backward ? GTK_DIR_TAB_BACKWARD : GTK_DIR_TAB_FORWARD);
        return TRUE;
      }
    case GDK_KEY_Left:
    case GDK_KEY_KP_Left:
      move_to (selection, MEM_COL_DATA_HEX, FALSE, FALSE);
      return TRUE;
    case GDK_KEY_Right:
    case GDK_KEY_KP_Right:
      move_to (selection, MEM_COL_DATA_DEC, FALSE, FALSE);
      return TRUE;
    case GDK_KEY_Up:
    case GDK_KEY_KP_Up:
      --address;
      break;
    case GDK_KEY_Down:
    case GDK_KEY_KP_Down:
      ++address;
      break;
    case GDK_KEY_Page_Up:
    case GDK_KEY_KP_Page_Up:
      address -= (gint) visible_rows ();
      break;
    case GDK_KEY_Page_Down:
    case GDK_KEY_KP_Page_Down:
      address += (gint) visible_rows ();
      break;
    case GDK_KEY_Home:
    case GDK_KEY_KP_Home:
      address = 0;
      break;
    case GDK_KEY_End:
    case GDK_KEY_KP_End:
      address = EEF_ADDR_T_MAX;
      break;
    case GDK_KEY_Return:
    case GDK_KEY_KP_Enter:
    case GDK_KEY_F2:
      if (b_get_state () != B_STATE_RUNNING)
        move_to (selection, edit_col, TRUE, TRUE);
      return TRUE;
    default:
      return FALSE;
    }

  move_to ((eef_addr_t) CLAMP (address, 0, EEF_ADDR_T_MAX), edit_col, TRUE, FALSE);
  return TRUE;
}

static void
on_go_to_address (GtkWidget *widget, gpointer unused)
{
  guint address = 0;
  const gchar *text = gtk_entry_get_text (address_entry);

  (void) widget;
  (void) unused;
  if (!parse_hex (text, EEF_ADDR_T_MAX, &address))
    {
      gtk_entry_set_icon_from_icon_name (address_entry, GTK_ENTRY_ICON_SECONDARY,
                                        "dialog-error-symbolic");
      gtk_entry_set_icon_tooltip_text (address_entry, GTK_ENTRY_ICON_SECONDARY,
                                       _("Enter a hexadecimal address from 0000h through FFFFh."));
      gtk_widget_grab_focus (GTK_WIDGET (address_entry));
      return;
    }

  gui_list_memory_focus_address ((eef_addr_t) address);
}

static void
on_address_changed (GtkEditable *editable, gpointer unused)
{
  (void) unused;
  gtk_entry_set_icon_from_icon_name (GTK_ENTRY (editable), GTK_ENTRY_ICON_SECONDARY, NULL);
}

typedef struct
{
  GtkWidget *dialog;
  GtkEntry *address;
  GtkComboBox *format;
  GtkTextBuffer *input;
  GtkLabel *hint;
  GtkLabel *preview;
  GByteArray *bytes;
  guint start;
} MemoryWriteDialog;

static void
update_write_preview (GObject *changed, gpointer user_data)
{
  MemoryWriteDialog *write = user_data;
  GtkTextIter first, last;
  const gint format = gtk_combo_box_get_active (write->format);
  const gchar *hints[] = {
    _("Example: 2A FF 10"),
    _("Example: 42, 255, 16"),
    _("Text is written as UTF-8 bytes.")
  };
  gchar *message = NULL;
  gboolean invalid = FALSE;

  (void) changed;
  g_clear_pointer (&write->bytes, g_byte_array_unref);
  if (format < MEMORY_INPUT_HEX || format > MEMORY_INPUT_TEXT)
    return;
  gtk_label_set_text (write->hint, hints[format]);
  gtk_text_buffer_get_bounds (write->input, &first, &last);
  gchar *text = gtk_text_buffer_get_text (write->input, &first, &last, FALSE);

  if (!parse_hex (gtk_entry_get_text (write->address), EEF_ADDR_T_MAX, &write->start))
    {
      message = g_strdup (_("Enter an address from 0000h through FFFFh."));
      invalid = TRUE;
    }
  else if (*text)
    {
      GError *error = NULL;
      write->bytes = memory_input_parse (text, format, EEF_ADDR_T_MAX + 1u - write->start, &error);
      if (write->bytes)
        {
          const guint count = write->bytes->len;
          message = g_strdup_printf (ngettext ("%u byte · %04Xh–%04Xh", "%u bytes · %04Xh–%04Xh", count),
                                      count, write->start, write->start + count - 1);
        }
      else
        {
          message = g_strdup (error->message);
          g_clear_error (&error);
          invalid = TRUE;
        }
    }

  GtkStyleContext *style = gtk_widget_get_style_context (GTK_WIDGET (write->preview));
  if (invalid)
    gtk_style_context_add_class (style, "error");
  else
    gtk_style_context_remove_class (style, "error");
  gtk_label_set_text (write->preview, message ? message : "");
  gtk_dialog_set_response_sensitive (GTK_DIALOG (write->dialog), GTK_RESPONSE_ACCEPT,
                                     write->bytes != NULL);
  g_free (message);
  g_free (text);
}

static gboolean
submit_write_shortcut (GtkWidget *widget, GdkEventKey *event, gpointer user_data)
{
  MemoryWriteDialog *write = user_data;
  (void) widget;

  if ((event->state & GDK_CONTROL_MASK) &&
      (event->keyval == GDK_KEY_Return || event->keyval == GDK_KEY_KP_Enter))
    {
      if (write->bytes)
        gtk_dialog_response (GTK_DIALOG (write->dialog), GTK_RESPONSE_ACCEPT);
      return TRUE;
    }
  return FALSE;
}

static GtkWidget *
write_field_label (const gchar *text, GtkWidget *field)
{
  GtkWidget *label = gtk_label_new_with_mnemonic (text);
  gtk_label_set_mnemonic_widget (GTK_LABEL (label), field);
  gtk_label_set_xalign (GTK_LABEL (label), 0);
  return label;
}

static void
on_write_data (GtkButton *button, gpointer unused)
{
  static MemoryInputFormat last_format = MEMORY_INPUT_HEX;
  MemoryWriteDialog write = { 0 };
  gchar address[6];

  (void) button;
  (void) unused;
  if (b_get_state () == B_STATE_RUNNING)
    {
      gui_app_show_msg (GTK_MESSAGE_INFO, _("Pause execution before writing data to Memory."));
      return;
    }

  write.dialog = gtk_dialog_new_with_buttons (_("Write Data to Memory"),
    GTK_WINDOW (app->window_main), GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT,
    _("_Cancel"), GTK_RESPONSE_CANCEL, _("_Write"), GTK_RESPONSE_ACCEPT, NULL);
  gtk_window_set_default_size (GTK_WINDOW (write.dialog), 420, -1);
  gtk_style_context_add_class (gtk_widget_get_style_context (write.dialog), "zt47-write-dialog");
  GtkWidget *confirm = gtk_dialog_get_widget_for_response (GTK_DIALOG (write.dialog), GTK_RESPONSE_ACCEPT);
  gtk_style_context_add_class (gtk_widget_get_style_context (confirm), "suggested-action");
  gtk_widget_set_tooltip_text (confirm, _("Write these bytes to memory (Ctrl+Enter)."));
  gtk_dialog_set_default_response (GTK_DIALOG (write.dialog), GTK_RESPONSE_ACCEPT);

  GtkWidget *content = gtk_dialog_get_content_area (GTK_DIALOG (write.dialog));
  GtkWidget *fields = gtk_grid_new ();
  GtkWidget *input = gtk_text_view_new ();
  GtkWidget *scroller = gtk_scrolled_window_new (NULL, NULL);

  write.address = GTK_ENTRY (gtk_entry_new ());
  gtk_entry_set_width_chars (write.address, 10);
  gtk_entry_set_max_length (write.address, 16);
  g_snprintf (address, sizeof address, "%04Xh", selection);
  gtk_entry_set_text (write.address, address);
  gtk_entry_set_activates_default (write.address, TRUE);

  write.format = GTK_COMBO_BOX (gtk_combo_box_text_new ());
  gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (write.format), _("Hex"));
  gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (write.format), _("Decimal"));
  gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (write.format), _("Text"));
  gtk_combo_box_set_active (write.format, last_format);
  gtk_widget_set_hexpand (GTK_WIDGET (write.format), TRUE);

  gtk_grid_set_column_spacing (GTK_GRID (fields), 12);
  gtk_grid_set_row_spacing (GTK_GRID (fields), 4);
  gtk_grid_attach (GTK_GRID (fields), write_field_label (_("_Start address"), GTK_WIDGET (write.address)), 0, 0, 1, 1);
  gtk_grid_attach (GTK_GRID (fields), write_field_label (_("_Format"), GTK_WIDGET (write.format)), 1, 0, 1, 1);
  gtk_grid_attach (GTK_GRID (fields), GTK_WIDGET (write.address), 0, 1, 1, 1);
  gtk_grid_attach (GTK_GRID (fields), GTK_WIDGET (write.format), 1, 1, 1, 1);

  write.input = gtk_text_view_get_buffer (GTK_TEXT_VIEW (input));
  gtk_text_view_set_accepts_tab (GTK_TEXT_VIEW (input), FALSE);
  gtk_text_view_set_wrap_mode (GTK_TEXT_VIEW (input), GTK_WRAP_WORD_CHAR);
  gtk_text_view_set_left_margin (GTK_TEXT_VIEW (input), 8);
  gtk_text_view_set_right_margin (GTK_TEXT_VIEW (input), 8);
  gtk_text_view_set_top_margin (GTK_TEXT_VIEW (input), 6);
  gtk_text_view_set_bottom_margin (GTK_TEXT_VIEW (input), 6);
  gtk_style_context_add_class (gtk_widget_get_style_context (input), "zt47-write-data");
  gtk_scrolled_window_set_min_content_height (GTK_SCROLLED_WINDOW (scroller), 92);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (scroller), GTK_SHADOW_NONE);
  gtk_container_add (GTK_CONTAINER (scroller), input);

  write.hint = GTK_LABEL (gtk_label_new (NULL));
  write.preview = GTK_LABEL (gtk_label_new (NULL));
  gtk_label_set_xalign (write.hint, 0);
  gtk_label_set_xalign (write.preview, 0);
  gtk_label_set_line_wrap (write.preview, TRUE);
  gtk_label_set_line_wrap_mode (write.preview, PANGO_WRAP_WORD_CHAR);
  gtk_label_set_max_width_chars (write.preview, 45);
  gtk_widget_set_size_request (GTK_WIDGET (write.preview), -1, 22);
  gtk_style_context_add_class (gtk_widget_get_style_context (GTK_WIDGET (write.hint)), "dim-label");

  gtk_box_set_spacing (GTK_BOX (content), 7);
  gtk_container_set_border_width (GTK_CONTAINER (content), 14);
  gtk_box_pack_start (GTK_BOX (content), fields, FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (content), write_field_label (_("_Data"), input), FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (content), scroller, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (content), GTK_WIDGET (write.hint), FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (content), GTK_WIDGET (write.preview), FALSE, TRUE, 0);
  g_signal_connect (write.address, "changed", G_CALLBACK (update_write_preview), &write);
  g_signal_connect (write.format, "changed", G_CALLBACK (update_write_preview), &write);
  g_signal_connect (write.input, "changed", G_CALLBACK (update_write_preview), &write);
  g_signal_connect (input, "key-press-event", G_CALLBACK (submit_write_shortcut), &write);
  update_write_preview (NULL, &write);
  gtk_widget_show_all (content);
  gtk_widget_grab_focus (input);

  const gint response = gtk_dialog_run (GTK_DIALOG (write.dialog));
  last_format = gtk_combo_box_get_active (write.format);
  gtk_widget_destroy (write.dialog);

  if (response == GTK_RESPONSE_ACCEPT && write.bytes && b_get_state () != B_STATE_RUNNING)
    {
      for (guint offset = 0; offset < write.bytes->len; ++offset)
        eef_mem_put (write.start + offset, write.bytes->data[offset]);
      gui_list_memory_focus_address (write.start);
      gui_list_memory_update_single (write.start);
      gui_view_update_io_mem ();
    }
  g_clear_pointer (&write.bytes, g_byte_array_unref);
}

static void
on_table_destroy (GtkWidget *widget, gpointer unused)
{
  (void) widget;
  (void) unused;
  view = NULL;
  write_data_button = NULL;
  g_clear_object (&store);
}

static GtkTreeViewColumn *
append_memory_column (const gchar *title, guint col_id, gboolean monospace)
{
  GtkCellRenderer *renderer = gtk_cell_renderer_text_new ();
  if (monospace)
    g_object_set (renderer, "family", "monospace", NULL);
  g_object_set (renderer, "xpad", 6, "ypad", 2, NULL);

  if (col_id == MEM_COL_DATA_HEX)
    {
      g_signal_connect (renderer, "editing-started", G_CALLBACK (on_cell_editing_started), NULL);
      g_signal_connect (renderer, "edited", G_CALLBACK (on_data_hex_edited), NULL);
    }
  else if (col_id == MEM_COL_DATA_DEC)
    {
      g_signal_connect (renderer, "editing-started", G_CALLBACK (on_cell_editing_started), NULL);
      g_signal_connect (renderer, "edited", G_CALLBACK (on_data_dec_edited), NULL);
    }

  GtkTreeViewColumn *column = gtk_tree_view_column_new ();
  gtk_tree_view_column_set_title (column, title);
  gtk_tree_view_column_set_sizing (column, GTK_TREE_VIEW_COLUMN_FIXED);
  gtk_tree_view_column_set_resizable (column, TRUE);
  gtk_tree_view_column_pack_start (column, renderer, TRUE);
  gtk_tree_view_column_set_cell_data_func (column, renderer, draw_memory_cell,
                                           GUINT_TO_POINTER (col_id), NULL);
  gtk_tree_view_append_column (view, column);
  renderers[col_id] = renderer;
  return column;
}

void
gui_list_memory_attach_me (void)
{
  GtkWidget *window = app->window_main;
  GtkWidget *scroller = lookup_widget (window, "main_memory_scroll");
  GtkWidget *page = lookup_widget (window, "vbox19");
  GtkWidget *button = lookup_widget (window, "mem_go");
  GtkWidget *write_button = lookup_widget (window, "mem_write");
  gchar *addr_hex_title = g_strconcat (_("Address"), " (", _("Hex"), ")", NULL);
  gchar *data_hex_title = g_strconcat (_("Data"), " (", _("Hex"), ")", NULL);

  write_data_button = write_button;
  address_entry = GTK_ENTRY (lookup_widget (window, "mem_list_start"));
  selection_label = GTK_LABEL (gtk_label_new (""));
  view = GTK_TREE_VIEW (gtk_tree_view_new_with_model (ensure_memory_store ()));

  gtk_style_context_add_class (gtk_widget_get_style_context (GTK_WIDGET (view)), "zt47-memory");
  gtk_style_context_add_class (gtk_widget_get_style_context (GTK_WIDGET (selection_label)),
                               "zt47-memory-selection");
  atk_object_set_name (gtk_widget_get_accessible (GTK_WIDGET (view)), _("Memory addresses and data"));
  atk_object_set_name (gtk_widget_get_accessible (GTK_WIDGET (address_entry)),
                       _("Memory address in hexadecimal"));
  gtk_label_set_xalign (selection_label, 0);
  gtk_tree_view_set_fixed_height_mode (view, TRUE);
  gtk_tree_view_set_enable_search (view, FALSE);
  gtk_tree_selection_set_mode (gtk_tree_view_get_selection (view), GTK_SELECTION_BROWSE);
  gtk_widget_set_tooltip_text (GTK_WIDGET (view),
    _("Double-click or press Enter on Data (Hex) or Data to edit a byte directly."));

  columns[MEM_COL_ADDR_HEX] = append_memory_column (addr_hex_title, MEM_COL_ADDR_HEX, TRUE);
  columns[MEM_COL_ADDR_DEC] = append_memory_column (_("Address"), MEM_COL_ADDR_DEC, FALSE);
  columns[MEM_COL_DATA_HEX] = append_memory_column (data_hex_title, MEM_COL_DATA_HEX, TRUE);
  columns[MEM_COL_DATA_DEC] = append_memory_column (_("Data"), MEM_COL_DATA_DEC, FALSE);
  g_free (addr_hex_title);
  g_free (data_hex_title);

  gtk_container_add (GTK_CONTAINER (scroller), GTK_WIDGET (view));
  gtk_box_pack_start (GTK_BOX (page), GTK_WIDGET (selection_label), FALSE, FALSE, 0);
  layout_columns (gtk_widget_get_allocated_width (scroller));
  move_to (0, MEM_COL_DATA_HEX, FALSE, FALSE);

  g_signal_connect (scroller, "size-allocate", G_CALLBACK (on_scroller_size), NULL);
  g_signal_connect (gtk_tree_view_get_selection (view), "changed",
                    G_CALLBACK (on_selection_changed), NULL);
  g_signal_connect (view, "cursor-changed", G_CALLBACK (on_cursor_changed), NULL);
  g_signal_connect (view, "key-press-event", G_CALLBACK (on_table_key), NULL);
  g_signal_connect (view, "destroy", G_CALLBACK (on_table_destroy), NULL);
  g_signal_connect (address_entry, "activate", G_CALLBACK (on_go_to_address), NULL);
  g_signal_connect (address_entry, "changed", G_CALLBACK (on_address_changed), NULL);
  g_signal_connect (button, "clicked", G_CALLBACK (on_go_to_address), NULL);
  g_signal_connect (write_button, "clicked", G_CALLBACK (on_write_data), NULL);

  gtk_widget_show (GTK_WIDGET (selection_label));
  gtk_widget_show (GTK_WIDGET (view));
}

void
gui_list_memory_clear (void)
{
  gui_list_memory_update ();
}

void
gui_list_memory_set_start (gint st)
{
  if (st >= 0 && st <= EEF_ADDR_T_MAX)
    move_to ((eef_addr_t) st, MEM_COL_DATA_HEX, TRUE, FALSE);
}

void
gui_list_memory_initialize (void)
{
  gui_list_memory_update ();
}

void
gui_list_memory_update (void)
{
  if (view)
    {
      refresh_selection ();
      if (gtk_widget_get_mapped (GTK_WIDGET (view)))
        gtk_widget_queue_draw (GTK_WIDGET (view));
    }
}

void
gui_list_memory_update_single (eef_addr_t address)
{
  (void) address;
  gui_list_memory_update ();
  gui_debugger_refresh_disassembly ();
}

void
gui_list_memory_focus_address (eef_addr_t address)
{
  GtkNotebook *notebook = GTK_NOTEBOOK (lookup_widget (app->window_main, "notebook5"));
  GtkWidget *page = lookup_widget (app->window_main, "vbox19");
  gchar text[6];

  g_snprintf (text, sizeof text, "%04Xh", address);
  gtk_entry_set_text (address_entry, text);
  gtk_notebook_set_current_page (notebook, gtk_notebook_page_num (notebook, page));
  gtk_widget_grab_focus (GTK_WIDGET (view));
  move_to (address, MEM_COL_DATA_HEX, TRUE, FALSE);
}
