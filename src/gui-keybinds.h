/* SPDX-License-Identifier: GPL-2.0-or-later
 * Customizable keyboard shortcuts and persistence for ZT47-8085-Sim.
 */

#ifndef __GUI_KEYBINDS_H__
#define __GUI_KEYBINDS_H__

#include <gtk/gtk.h>

G_BEGIN_DECLS

void gui_keybinds_init (GtkWidget *window, GtkActionGroup *actions);
void gui_keybinds_register_button (GtkWidget *button, const gchar *action_name,
                                   const gchar *base_tooltip);
void gui_keybinds_get (const gchar *action_name, guint *keyval, GdkModifierType *mods);
gboolean gui_keybinds_set (const gchar *action_name, guint keyval, GdkModifierType mods);
void gui_keybinds_reset_defaults (void);
void gui_keybinds_show_dialog (GtkWindow *parent);

G_END_DECLS

#endif /* __GUI_KEYBINDS_H__ */
