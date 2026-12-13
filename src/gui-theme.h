/* SPDX-License-Identifier: GPL-2.0-or-later
 * Created for AZ47 8085 Sim on 2026-12-09.
 */

#ifndef GUI_THEME_H
#define GUI_THEME_H

#include <gtk/gtk.h>
#include <gtksourceview/gtksource.h>

void gui_theme_add_actions (GtkActionGroup *actions);
void gui_theme_attach_window (GtkWidget *main_window);
GtkAction *gui_theme_get_action (const gchar *action_name);
void gui_theme_watch_editor (GtkSourceView *view, GtkTextTag *execution_tag);
void gui_theme_show_settings_dialog (GtkWindow *parent);

#endif
