/* SPDX-License-Identifier: GPL-2.0-or-later
 * Cross-platform relocatable runtime prefix resolver (Windows, Linux, macOS .app)
 */

#ifndef ZT47_PATHS_H
#define ZT47_PATHS_H

#include <glib.h>

#if defined(__APPLE__)
#include <mach-o/dyld.h>
#include <limits.h>
#include <stdlib.h>
#endif

static inline gchar *
zt47_get_runtime_root (void)
{
#ifdef G_OS_WIN32
  return g_win32_get_package_installation_directory_of_module (NULL);
#elif defined(__APPLE__)
  char raw_buf[4096];
  char real_buf[PATH_MAX];
  uint32_t sz = sizeof (raw_buf);
  gchar *exe_dir = NULL;
  gchar *base = NULL;
  gchar *parent = NULL;

  if (_NSGetExecutablePath (raw_buf, &sz) != 0)
    return NULL;

  if (realpath (raw_buf, real_buf) != NULL)
    exe_dir = g_path_get_dirname (real_buf);
  else
    exe_dir = g_path_get_dirname (raw_buf);

  if (!exe_dir)
    return NULL;

  base = g_path_get_basename (exe_dir);
  parent = g_path_get_dirname (exe_dir);

  /* Inside ZT47-8085-Sim.app/Contents/MacOS -> return Contents/Resources */
  if (g_strcmp0 (base, "MacOS") == 0 && parent)
    {
      gchar *res = g_build_filename (parent, "Resources", NULL);
      g_free (base);
      g_free (parent);
      g_free (exe_dir);
      return res;
    }

  if (g_strcmp0 (base, "bin") == 0 && parent)
    {
      g_free (base);
      g_free (exe_dir);
      return parent;
    }

  g_free (base);
  g_free (parent);
  return exe_dir;
#else
  gchar *exe = g_file_read_link ("/proc/self/exe", NULL);
  gchar *exe_dir;
  gchar *base;
  gchar *parent;

  if (!exe)
    return NULL;

  exe_dir = g_path_get_dirname (exe);
  g_free (exe);
  if (!exe_dir)
    return NULL;

  base = g_path_get_basename (exe_dir);
  parent = g_path_get_dirname (exe_dir);
  if (g_strcmp0 (base, "bin") == 0 && parent)
    {
      g_free (base);
      g_free (exe_dir);
      return parent;
    }

  g_free (base);
  g_free (parent);
  return exe_dir;
#endif
}

#endif /* ZT47_PATHS_H */
