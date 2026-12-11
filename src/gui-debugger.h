/* SPDX-License-Identifier: GPL-2.0-or-later
 * Created for AZ47 8085 Sim, 2026-12-09.
 */
#ifndef AZ47_GUI_DEBUGGER_H
#define AZ47_GUI_DEBUGGER_H

#include <gtk/gtk.h>
#include "8085.h"

void gui_debugger_attach (GtkWidget *panel, GtkNotebook *notebook);
void gui_debugger_observe (const EefInstructionTrace *instruction);
void gui_debugger_clear (void);
void gui_debugger_publish (const gchar *status, gboolean has_next,
                           eef_addr_t next_address, gboolean pulse);
void gui_debugger_refresh_registers (gboolean reset);
void gui_debugger_refresh_disassembly (void);
gboolean gui_debugger_memory_written (eef_addr_t address);

#endif
