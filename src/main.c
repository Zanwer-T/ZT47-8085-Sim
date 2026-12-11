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

#include <libintl.h>
#include <locale.h>
#include "config.h"
#include "interface.h"
#include "gui-app.h"
#include "gui-list-message.h"
#include "asm-ds-symtable.h"
#include "gui-list-data.h"
#include "gui-list-stack.h"
#include "gui-keypad.h"
#include "gui-list-memory.h"
#include "gui-list-io.h"
#include "bridge.h"
#include "callbacks.h"
#include "file-op.h"
#include "gui-theme.h"
#include "zt47-paths.h"
#ifdef G_OS_WIN32
#include <windows.h>
HRESULT WINAPI SetCurrentProcessExplicitAppUserModelID (PCWSTR AppID);
#endif

int
main (int argc, char *argv[])
{
  GtkWidget *statusbar;
  gchar *localedir = LOCALEDIR;
  gchar *allocated_localedir = NULL;
  gchar *root = NULL;
#ifdef G_OS_WIN32
  SetCurrentProcessExplicitAppUserModelID (L"ZT47.Simulator.Studio.v3");
#endif
  root = zt47_get_runtime_root ();
  if (root)
    {
      gchar *candidate = g_build_filename (root, "share", "locale", NULL);
#ifdef G_OS_WIN32
      allocated_localedir = candidate;
      localedir = allocated_localedir;
#else
      if (g_file_test (candidate, G_FILE_TEST_IS_DIR))
        {
          allocated_localedir = candidate;
          localedir = allocated_localedir;
        }
      else
        g_free (candidate);
#endif
      g_free (root);
    }

  setlocale (LC_ALL, "");
  bindtextdomain (PACKAGE, localedir);
  bind_textdomain_codeset (PACKAGE, "UTF-8");
  textdomain (PACKAGE);

  gtk_init (&argc, &argv);
  g_set_application_name ("ZT47-8085-Sim");
#ifndef G_OS_WIN32
  gtk_window_set_default_icon_name ("gnusim8085");
#endif
  g_type_class_unref (g_type_class_ref (GTK_TYPE_BUTTON));
  g_object_set (gtk_settings_get_default (), "gtk-button-images", TRUE, NULL);

  /* create app */
  eef_reset_all ();
  gui_app_new ();

  asm_sym_init ();

  /* add extra */
  gui_list_message_attach_me ();
  gui_list_data_attach_me ();
  gui_list_stack_attach_me ();
  gui_keypad_attach_me ();
  gui_list_memory_attach_me ();
  gui_list_memory_initialize ();
  gui_list_io_attach_me ();
  gui_list_io_initialize ();
  b_init ();

  /* Start with NEW file */
  on_new1_activate (NULL, NULL);

  /* Open directly into the editor. The welcome screen is available under Help. */
  gui_app_show ();
  gui_theme_attach_window (app->window_main);

  statusbar = lookup_widget (app->window_main, "main_statusbar");
  g_assert (statusbar);

  gtk_statusbar_push (GTK_STATUSBAR (statusbar), gtk_statusbar_get_context_id (GTK_STATUSBAR(statusbar), "Simulator"), _("Simulator: Idle"));

  /* open file specified in command line if any */
  if (argc > 1)
	ori_open (argv[1], TRUE);
  gui_editor_grab_focus (app->editor);

  gtk_main ();

  return 0;
}
