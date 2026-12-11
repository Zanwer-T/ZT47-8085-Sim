/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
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

/*
 * This is module acts like a bridge between user interface funtionality
 * and other core modules
 * In most of the cases, gui callbacks will make use of this module for
 * their job to get done
 *
 * R. Sridhar
 * AZ47 8085 Sim changes, 2026-12-09: expose the running state.
 */

#ifndef __BRIDGE_H__
#define __BRIDGE_H__

#include <gtk/gtk.h>
#include "8085.h"
#include "asm-source.h"

#define SIM_CONTEXT "Simulator"

G_BEGIN_DECLS

/* the state of the application */
typedef enum
{
  B_STATE_IDLE,
  B_STATE_DEBUG,
  B_STATE_RUNNING
}BState;
BState b_get_state(void);

typedef enum
  {
	B_TRACE_IN,
	B_TRACE_OVER,
	B_TRACE_OUT
  }BTraceMode;

void b_init(void);

gboolean b_assemble(char *text, gint start_addr);
gboolean b_execute(void);
gboolean b_assemble_to_cursor (const gchar *text, gint start_addr, gint line);
gboolean b_run_to_cursor (gint line);
void b_pause_execution (void);
gboolean b_continue_execution (void);

typedef enum
{
  B_WATCHPOINT_NONE,
  B_WATCHPOINT_DISABLED,
  B_WATCHPOINT_ENABLED
} BWatchpoint;

void b_set_memory_watchpoint (eef_addr_t address, BWatchpoint watchpoint);
BWatchpoint b_get_memory_watchpoint (eef_addr_t address);

/* after this mode is set, execution is traced 
 * after program halt of stop it will automatically switch back
 * to normal mode */
void b_enter_debug_mode (void);

/* stop the current debugging */
void b_debug_stop(void);

/* toggles at current line number */
void b_toggle_breakpoint (void);

gboolean
b_resume_execution (BTraceMode tmode);

/* on 4 stuffs */
gboolean
b_resume_execution(BTraceMode tmode);

/* get src */
AsmSource *
b_get_src(void);

extern GtkWidget *appbar ;

G_END_DECLS

#endif /* __BRIDGE_H__*/
