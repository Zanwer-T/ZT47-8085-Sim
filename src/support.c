/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
        
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09 to locate icons in the Windows build.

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
#include "support.h"
#include "zt47-paths.h"

GtkWidget*
lookup_widget                          (GtkWidget       *widget,
                                        const gchar     *widget_name)
{
  GtkWidget *parent, *found_widget;

  for (;;)
    {
      if (GTK_IS_MENU (widget))
        parent = gtk_menu_get_attach_widget (GTK_MENU (widget));
      else
        parent = gtk_widget_get_parent (GTK_WIDGET (widget));
      if (!parent)
        parent = (GtkWidget*) g_object_get_data (G_OBJECT (widget), "GladeParentKey");
      if (parent == NULL)
        break;
      widget = parent;
    }

  found_widget = (GtkWidget*) g_object_get_data (G_OBJECT (widget),
                                                 widget_name);
  if (!found_widget)
    g_warning ("Widget not found: %s", widget_name);
  return found_widget;
}

GtkAction*
lookup_action_widget                          (GtkWidget       *widget,
											   const gchar     *widget_name)
{
  GtkWidget *parent;
  GtkAction *found_widget;

  for (;;)
    {
      if (GTK_IS_MENU (widget))
        parent = gtk_menu_get_attach_widget (GTK_MENU (widget));
      else
        parent = gtk_widget_get_parent (GTK_WIDGET (widget));
      if (!parent)
        parent = (GtkWidget*) g_object_get_data (G_OBJECT (widget), "GladeParentKey");
      if (parent == NULL)
        break;
      widget = parent;
    }

  found_widget = (GtkAction*) g_object_get_data (G_OBJECT (widget),
                                                 widget_name);
  if (!found_widget)
    g_warning ("Widget not found: %s", widget_name);
  return found_widget;
}

GdkPixbuf*
create_pixbuf_sized                    (const gchar     *filename,
                                        gint             width,
                                        gint             height)
{
  gchar *pathname;
  GdkPixbuf *pixbuf;
  GError *error = NULL;

  if (!filename || !filename[0])
    return NULL;

  {
    gchar *root = zt47_get_runtime_root ();
    if (root)
      {
        pathname = g_build_filename (root, "share", "icons", "hicolor",
                                     "scalable", "apps", filename, NULL);
        pixbuf = gdk_pixbuf_new_from_file_at_size (pathname, width, height, NULL);
        g_free (pathname);
        if (!pixbuf)
          {
            pathname = g_build_filename (root, "share", "pixmaps", PACKAGE, filename, NULL);
            pixbuf = gdk_pixbuf_new_from_file_at_size (pathname, width, height, NULL);
            g_free (pathname);
          }
        g_free (root);
        if (pixbuf)
          return pixbuf;
      }
  }
  pathname = g_build_filename (PACKAGE_PIXMAPS_DIR, filename, NULL);
  pixbuf = gdk_pixbuf_new_from_file_at_size (pathname, width, height, NULL);
  g_free (pathname);
  if (!pixbuf)
    {
      pathname = g_build_filename ("pixmaps", filename, NULL);
      pixbuf = gdk_pixbuf_new_from_file_at_size (pathname, width, height, NULL);
      g_free (pathname);
    }
#ifdef SOURCE_DATA_DIR
  if (!pixbuf)
    {
      pathname = g_build_filename (SOURCE_DATA_DIR, "..", "pixmaps", filename, NULL);
      pixbuf = gdk_pixbuf_new_from_file_at_size (pathname, width, height, &error);
      g_free (pathname);
    }
#endif
  if (!pixbuf && error)
    {
      fprintf (stderr, "Failed to load pixbuf file: %s: %s\n",
               filename, error->message);
      g_error_free (error);
    }
  return pixbuf;
}

/* This is an internally used function to create pixmaps. */
GdkPixbuf*
create_pixbuf                          (const gchar     *filename)
{
  return create_pixbuf_sized (filename, 64, 64);
}

static gchar *
read_bundled_doc_file (const gchar *filename, const gchar *fallback_relpath)
{
  gchar *contents = NULL;
  gchar *pathname = NULL;

  {
    gchar *root = zt47_get_runtime_root ();
    if (root)
      {
        pathname = g_build_filename (root, "share", "doc", PACKAGE, filename, NULL);
        if (!g_file_get_contents (pathname, &contents, NULL, NULL))
          {
            g_free (pathname);
            pathname = g_build_filename (root, "SharedSupport", filename, NULL);
            if (!g_file_get_contents (pathname, &contents, NULL, NULL))
              {
                g_free (pathname);
                pathname = g_build_filename (root, filename, NULL);
                g_file_get_contents (pathname, &contents, NULL, NULL);
              }
          }
        g_free (pathname);
        g_free (root);
        if (contents)
          return contents;
      }
  }

  pathname = g_build_filename (PACKAGE_DOC_DIR, filename, NULL);
  if (!g_file_get_contents (pathname, &contents, NULL, NULL))
    {
      g_free (pathname);
      pathname = g_strdup (filename);
      if (!g_file_get_contents (pathname, &contents, NULL, NULL) && fallback_relpath)
        {
          g_free (pathname);
          pathname = g_strdup (fallback_relpath);
          g_file_get_contents (pathname, &contents, NULL, NULL);
        }
#ifdef SOURCE_DATA_DIR
      if (!contents)
        {
          g_free (pathname);
          pathname = g_build_filename (SOURCE_DATA_DIR, "..",
                                       fallback_relpath ? fallback_relpath : filename, NULL);
          g_file_get_contents (pathname, &contents, NULL, NULL);
        }
#endif
    }
  g_free (pathname);
  return contents;
}

gchar**
read_authors (void)
{
  gchar *contents = read_bundled_doc_file ("AUTHORS", NULL);
  gchar **authors;

  if (!contents)
    {
      fprintf (stderr, "Failed to load authors file: AUTHORS\n");
      return NULL;
    }

  gchar **raw_lines = g_strsplit (contents, "\n", -1);
  for (guint i = 0; raw_lines[i]; ++i)
    g_strchomp (raw_lines[i]);
  authors = raw_lines;
  g_free (contents);
  return authors;
}

GString*
read_tutorial (void)
{
  gchar *contents = read_bundled_doc_file ("asm-guide.txt", "doc/asm-guide.txt");
  GString *gstr;

  if (!contents)
    {
      fprintf (stderr, "Failed to load tutorial file: asm-guide.txt\n");
      return NULL;
    }

  gstr = g_string_new ("");
  for (const gchar *p = contents; *p; ++p)
    if (*p != '\r')
      g_string_append_c (gstr, *p);
  g_free (contents);
  return gstr;
}

/* A wrapper function to create button with stock items. */
GtkWidget*  button_from_stock (const gchar *label, const gchar *icon_name)
{
	GtkWidget* button;
	button = gtk_button_new_with_mnemonic (label);
	if (icon_name != NULL)
		gtk_button_set_image (GTK_BUTTON (button),
		gtk_image_new_from_icon_name (icon_name, GTK_ICON_SIZE_BUTTON));
	gtk_button_set_always_show_image (GTK_BUTTON (button), TRUE);
	return button;
}

/* A wrapper function to create button with stock image and custom label. */
GtkWidget*  button_from_stock_img_custom_label (const gchar *label,
                const gchar *icon_name)
{
	GtkWidget* button;
	button = gtk_button_new_with_mnemonic (label);
	if (icon_name != NULL)
		gtk_button_set_image (GTK_BUTTON (button),
		gtk_image_new_from_icon_name (icon_name, GTK_ICON_SIZE_BUTTON));
	gtk_button_set_always_show_image (GTK_BUTTON (button), TRUE);
	return button;
}
