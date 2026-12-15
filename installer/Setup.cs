// SPDX-License-Identifier: GPL-2.0-or-later
// ZT47-8085-Sim Extra-Fancy Modern Glassmorphism WPF + Windows 11 DWM Acrylic Setup Wizard (x64)

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Security.Principal;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Shell;
using Microsoft.Win32;

[assembly: AssemblyTitle("ZT47-8085-Sim Setup")]
[assembly: AssemblyDescription("Modern Glass Setup Wizard for ZT47-8085-Sim - Intel 8085 Microprocessor Simulator")]
[assembly: AssemblyCompany("ZT47 / GNUSim8085 Contributors")]
[assembly: AssemblyProduct("ZT47-8085-Sim")]
[assembly: AssemblyCopyright("Copyright (C) 2003-2026 GNUSim8085 & ZT47 Contributors (GPL-2.0+)")]
[assembly: AssemblyVersion("1.5.0.0")]
[assembly: AssemblyFileVersion("1.5.0.0")]

namespace ZT47Setup
{
    internal static class NativeMethods
    {
        public const uint SPFILENOTIFY_CABINETINFO = 0x00000010;
        public const uint SPFILENOTIFY_FILEINCABINET = 0x00000011;
        public const uint SPFILENOTIFY_NEEDNEWCABINET = 0x00000012;
        public const uint SPFILENOTIFY_FILEEXTRACTED = 0x00000013;

        public const uint FILEOP_ABORT = 0;
        public const uint FILEOP_DOIT = 1;

        [StructLayout(LayoutKind.Sequential)]
        public struct MARGINS
        {
            public int cxLeftWidth;
            public int cxRightWidth;
            public int cyTopHeight;
            public int cyBottomHeight;
        }

        [UnmanagedFunctionPointer(CallingConvention.Winapi, CharSet = CharSet.Unicode)]
        public delegate uint CabinetCallback(IntPtr context, uint notification, IntPtr param1, IntPtr param2);

        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetupIterateCabinetW(
            string cabinetFile,
            uint reserved,
            CabinetCallback msgHandler,
            IntPtr context);

        [DllImport("dwmapi.dll")]
        public static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        [DllImport("dwmapi.dll")]
        public static extern int DwmExtendFrameIntoClientArea(IntPtr hwnd, ref MARGINS pMarInset);

        [DllImport("shell32.dll")]
        public static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        public static extern int SetCurrentProcessExplicitAppUserModelID(string AppID);

        [DllImport("shell32.dll")]
        public static extern int SHGetPropertyStoreForWindow(IntPtr hwnd, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore propertyStore);

        [DllImport("ole32.dll")]
        public static extern int PropVariantClear(ref PROPVARIANT pvar);

        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        public static extern IntPtr LoadImageW(IntPtr hInst, string lpszName, uint uType, int cxDesired, int cyDesired, uint fuLoad);

        [DllImport("user32.dll")]
        public static extern int GetSystemMetrics(int nIndex);

        [DllImport("user32.dll")]
        public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll", EntryPoint = "SetClassLongPtrW")]
        public static extern IntPtr SetClassLongPtr64(IntPtr hWnd, int nIndex, IntPtr dwNewLong);

        [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
        public static extern IntPtr SendMessageTimeout(
            IntPtr hWnd, uint Msg, IntPtr wParam, string lParam,
            uint fuFlags, uint uTimeout, out IntPtr lpdwResult);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetDiskFreeSpaceExW(
            string lpDirectoryName,
            out ulong lpFreeBytesAvailable,
            out ulong lpTotalNumberOfBytes,
            out ulong lpTotalNumberOfFreeBytes);

        public static void EnableAcrylicGlass(Window window)
        {
            try
            {
                IntPtr hwnd = new WindowInteropHelper(window).Handle;
                if (hwnd == IntPtr.Zero) return;

                HwndSource src = HwndSource.FromHwnd(hwnd);
                if (src != null && src.CompositionTarget != null)
                {
                    src.CompositionTarget.BackgroundColor = Colors.Transparent;
                }

                int dark = 1;
                DwmSetWindowAttribute(hwnd, 20, ref dark, 4); // DWMWA_USE_IMMERSIVE_DARK_MODE

                int round = 2;
                DwmSetWindowAttribute(hwnd, 33, ref round, 4); // DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND

                MARGINS margins = new MARGINS();
                margins.cxLeftWidth = -1;
                margins.cxRightWidth = -1;
                margins.cyTopHeight = -1;
                margins.cyBottomHeight = -1;
                DwmExtendFrameIntoClientArea(hwnd, ref margins);

                int acrylic = 3; // DWMSBT_TRANSIENTWINDOW (Windows 11 Desktop Acrylic)
                DwmSetWindowAttribute(hwnd, 38, ref acrylic, 4); // DWMWA_SYSTEMBACKDROP_TYPE
                BindSetupTaskbarIcon(hwnd);
            }
            catch { }
        }

        public static void BindSetupTaskbarIcon(IntPtr hwnd)
        {
            try
            {
                string tempIco = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "zt47-setup-icon-v3.ico");
                using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("ZT47.AppIcon.ico"))
                {
                    if (s != null)
                    {
                        using (FileStream fs = new FileStream(tempIco, FileMode.Create, FileAccess.Write, FileShare.ReadWrite))
                            s.CopyTo(fs);
                    }
                }
                Guid iid = new Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
                IPropertyStore store;
                if (SHGetPropertyStoreForWindow(hwnd, ref iid, out store) >= 0 && store != null)
                {
                    Guid fmt = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
                    PROPERTYKEY kId = new PROPERTYKEY { fmtid = fmt, pid = 5 };
                    PROPVARIANT vId = new PROPVARIANT { vt = 31, pszVal = Marshal.StringToCoTaskMemUni("ZT47.Simulator.Setup.v3") };
                    try { store.SetValue(ref kId, ref vId); } finally { PropVariantClear(ref vId); }

                    if (File.Exists(tempIco))
                    {
                        PROPERTYKEY kIco = new PROPERTYKEY { fmtid = fmt, pid = 3 };
                        PROPVARIANT vIco = new PROPVARIANT { vt = 31, pszVal = Marshal.StringToCoTaskMemUni(tempIco + ",0") };
                        try { store.SetValue(ref kIco, ref vIco); } finally { PropVariantClear(ref vIco); }

                        IntPtr hBig = LoadImageW(IntPtr.Zero, tempIco, 1, GetSystemMetrics(11), GetSystemMetrics(12), 0x0010);
                        IntPtr hSm = LoadImageW(IntPtr.Zero, tempIco, 1, GetSystemMetrics(49), GetSystemMetrics(50), 0x0010);
                        if (hBig != IntPtr.Zero) { SendMessage(hwnd, 0x0080, (IntPtr)1, hBig); SetClassLongPtr64(hwnd, -14, hBig); }
                        if (hSm != IntPtr.Zero) { SendMessage(hwnd, 0x0080, IntPtr.Zero, hSm); SetClassLongPtr64(hwnd, -34, hSm); }
                    }
                    store.Commit();
                }
            }
            catch { }
        }
    }

    [ComImport]
    [Guid("00021401-0000-0000-C000-000000000046")]
    internal class ShellLinkCoClass
    {
    }

    [ComImport]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    [Guid("000214F9-0000-0000-C000-000000000046")]
    internal interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszFile, int cchMaxPath, IntPtr pfd, int fFlags);
        void GetIDList(out IntPtr ppidl);
        void SetIDList(IntPtr pidl);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszName, int cchMaxName);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string pszName);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszDir, int cchMaxPath);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string pszDir);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszArgs, int cchMaxPath);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string pszArgs);
        void GetHotkey(out short pwHotkey);
        void SetHotkey(short wHotkey);
        void GetShowCmd(out int piShowCmd);
        void SetShowCmd(int iShowCmd);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszIconPath, int cchIconPath, out int piIcon);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string pszIconPath, int iIcon);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string pszPathRel, int dwReserved);
        void Resolve(IntPtr hwnd, int fFlags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string pszFile);
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    internal struct PROPERTYKEY
    {
        public Guid fmtid;
        public uint pid;
    }

    [StructLayout(LayoutKind.Explicit, Size = 24)]
    internal struct PROPVARIANT
    {
        [FieldOffset(0)] public ushort vt;
        [FieldOffset(8)] public IntPtr pszVal;
    }

    [ComImport]
    [Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    internal interface IPropertyStore
    {
        int GetCount(out uint cProps);
        int GetAt(uint iProp, out PROPERTYKEY pkey);
        int GetValue(ref PROPERTYKEY key, out PROPVARIANT pv);
        int SetValue(ref PROPERTYKEY key, ref PROPVARIANT propvar);
        int Commit();
    }

    internal sealed class InstallOptions
    {
        public string InstallDir;
        public bool AllUsers;
        public bool CreateStartMenu = true;
        public bool CreateDesktop = true;
        public bool AssociateAsm = false;
        public bool AddToPath = false;
        public bool Silent = false;
        public bool ForceClose = false;
        public bool NoRegistry = false;
        public bool AutoStartElevated = false;
        public bool ExistingInstallDetected = false;
        public int TotalFilesHint = 17;
        public long RequiredBytes = 6800000L;

        public static string DefaultUserDir()
        {
            string localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            return System.IO.Path.Combine(localAppData, @"Programs\ZT47-8085-Sim");
        }

        public static string DefaultAllUsersDir()
        {
            string pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            return System.IO.Path.Combine(pf, "ZT47-8085-Sim");
        }
    }

    internal static class InstallerEngine
    {
        public const string AppName = "ZT47-8085-Sim";
        public const string AppVersion = "1.5.0";
        public const string AppUserModelId = "ZT47.Simulator.PureRust.v15";
        public const string Publisher = "ZT47 / GNUSim8085 Contributors";
        public const string UninstallKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\ZT47-8085-Sim";
        public const string ProgId = "ZT47-8085-Sim.asm";

        public static void DetectExistingInstall(InstallOptions opts)
        {
            try
            {
                using (RegistryKey cu = Registry.CurrentUser.OpenSubKey(UninstallKeyPath, false))
                {
                    if (cu != null)
                    {
                        string loc = cu.GetValue("InstallLocation") as string;
                        if (!string.IsNullOrEmpty(loc) && Directory.Exists(loc))
                        {
                            opts.InstallDir = loc;
                            opts.AllUsers = false;
                            opts.ExistingInstallDetected = true;
                            return;
                        }
                    }
                }
                using (RegistryKey lm = Registry.LocalMachine.OpenSubKey(UninstallKeyPath, false))
                {
                    if (lm != null)
                    {
                        string loc = lm.GetValue("InstallLocation") as string;
                        if (!string.IsNullOrEmpty(loc) && Directory.Exists(loc))
                        {
                            opts.InstallDir = loc;
                            opts.AllUsers = true;
                            opts.ExistingInstallDetected = true;
                        }
                    }
                }
            }
            catch { }
        }

        public static bool IsAdministrator()
        {
            try
            {
                WindowsIdentity id = WindowsIdentity.GetCurrent();
                WindowsPrincipal principal = new WindowsPrincipal(id);
                return principal.IsInRole(WindowsBuiltInRole.Administrator);
            }
            catch
            {
                return false;
            }
        }

        public static bool CanWriteDirectory(string targetDir)
        {
            try
            {
                string probeDir = targetDir;
                while (!string.IsNullOrEmpty(probeDir) && !Directory.Exists(probeDir))
                {
                    probeDir = System.IO.Path.GetDirectoryName(probeDir);
                }
                if (string.IsNullOrEmpty(probeDir))
                    return false;

                string probeFile = System.IO.Path.Combine(probeDir, ".zt47-write-test-" + Guid.NewGuid().ToString("N") + ".tmp");
                File.WriteAllText(probeFile, "ok");
                File.Delete(probeFile);
                return true;
            }
            catch
            {
                return false;
            }
        }

        public static List<Process> FindRunningInstances(string installDir)
        {
            List<Process> list = new List<Process>();
            string normDir = System.IO.Path.GetFullPath(installDir).TrimEnd('\\') + "\\";
            string[] names = new string[] { "ZT47-8085-Sim", "ZT47-Simulator" };
            for (int n = 0; n < names.Length; n++)
            {
                Process[] procs = Process.GetProcessesByName(names[n]);
                for (int i = 0; i < procs.Length; i++)
                {
                    Process p = procs[i];
                    try
                    {
                        string exePath = p.MainModule.FileName;
                        if (!string.IsNullOrEmpty(exePath) &&
                            exePath.StartsWith(normDir, StringComparison.OrdinalIgnoreCase))
                        {
                            list.Add(p);
                        }
                    }
                    catch
                    {
                        list.Add(p);
                    }
                }
            }
            return list;
        }

        public static string FormatBytes(long bytes)
        {
            if (bytes < 0) bytes = 0;
            return FormatBytesU((ulong)bytes);
        }

        public static string FormatBytesU(ulong bytes)
        {
            const double KiB = 1024.0;
            const double MiB = 1024.0 * 1024.0;
            const double GiB = 1024.0 * 1024.0 * 1024.0;
            const double TiB = 1024.0 * 1024.0 * 1024.0 * 1024.0;

            if (bytes >= (ulong)TiB)
                return string.Format("{0:F2} TB", bytes / TiB);
            if (bytes >= (ulong)GiB)
                return string.Format("{0:F1} GB", bytes / GiB);
            if (bytes >= (ulong)MiB)
                return string.Format("{0:F1} MB", bytes / MiB);
            return string.Format("{0:F0} KB", bytes / KiB);
        }

        public static bool TryQueryDiskSpace(string targetPath, out ulong freeBytes, out ulong totalBytes, out string volumeDisplay)
        {
            freeBytes = 0;
            totalBytes = 0;
            volumeDisplay = "";

            if (string.IsNullOrEmpty(targetPath))
                return false;

            try
            {
                string trimmed = targetPath.Trim().Trim('"');
                if (trimmed.Length < 2)
                    return false;

                string full = System.IO.Path.GetFullPath(trimmed);
                if (!System.IO.Path.IsPathRooted(full))
                    return false;

                string root = System.IO.Path.GetPathRoot(full);
                volumeDisplay = string.IsNullOrEmpty(root) ? "" : root.TrimEnd('\\');

                string probe = full;
                while (!string.IsNullOrEmpty(probe) && !Directory.Exists(probe))
                {
                    string parent = System.IO.Path.GetDirectoryName(probe);
                    if (string.Equals(parent, probe, StringComparison.OrdinalIgnoreCase))
                        break;
                    probe = parent;
                }

                if (string.IsNullOrEmpty(probe) || !Directory.Exists(probe))
                    return false;

                ulong totalFree;
                if (!NativeMethods.GetDiskFreeSpaceExW(probe, out freeBytes, out totalBytes, out totalFree))
                    return false;

                return totalBytes > 0;
            }
            catch
            {
                return false;
            }
        }

        public static void LoadPayloadMetadata(InstallOptions opts)
        {
            try
            {
                string meta = ReadEmbeddedText("ZT47.PayloadMeta.txt").Trim();
                if (!string.IsNullOrEmpty(meta))
                {
                    string[] parts = meta.Split('|');
                    int count;
                    long bytes;
                    if (parts.Length >= 2 &&
                        int.TryParse(parts[0].Trim(), out count) &&
                        long.TryParse(parts[1].Trim(), out bytes))
                    {
                        if (count > 0) opts.TotalFilesHint = count;
                        if (bytes > 0) opts.RequiredBytes = bytes;
                    }
                }
            }
            catch { }
        }

        public static string ReadEmbeddedText(string resourceName)
        {
            Assembly asm = Assembly.GetExecutingAssembly();
            using (Stream s = asm.GetManifestResourceStream(resourceName))
            {
                if (s == null) return "";
                using (StreamReader sr = new StreamReader(s, Encoding.UTF8))
                {
                    return sr.ReadToEnd();
                }
            }
        }

        public static BitmapImage LoadEmbeddedBitmap(string resourceName)
        {
            try
            {
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream s = asm.GetManifestResourceStream(resourceName))
                {
                    if (s == null) return null;
                    BitmapImage bmp = new BitmapImage();
                    bmp.BeginInit();
                    bmp.CacheOption = BitmapCacheOption.OnLoad;
                    bmp.StreamSource = s;
                    bmp.EndInit();
                    bmp.Freeze();
                    return bmp;
                }
            }
            catch
            {
                return null;
            }
        }

        public static void ExtractResourceToFile(string resourceName, string targetFile)
        {
            Assembly asm = Assembly.GetExecutingAssembly();
            using (Stream src = asm.GetManifestResourceStream(resourceName))
            {
                if (src == null)
                    throw new InvalidOperationException("Missing embedded installer payload: " + resourceName);
                string dir = System.IO.Path.GetDirectoryName(targetFile);
                if (!string.IsNullOrEmpty(dir) && !Directory.Exists(dir))
                    Directory.CreateDirectory(dir);
                if (File.Exists(targetFile))
                {
                    FileAttributes attr = File.GetAttributes(targetFile);
                    if ((attr & FileAttributes.ReadOnly) != 0)
                        File.SetAttributes(targetFile, attr & ~FileAttributes.ReadOnly);
                }
                using (FileStream dst = new FileStream(targetFile, FileMode.Create, FileAccess.Write, FileShare.None))
                {
                    src.CopyTo(dst);
                }
            }
        }

        public static void CreateShortcut(string lnkPath, string targetPath, string workingDir, string description, string iconPath, int iconIndex, string appUserModelId)
        {
            string dir = System.IO.Path.GetDirectoryName(lnkPath);
            if (!string.IsNullOrEmpty(dir) && !Directory.Exists(dir))
                Directory.CreateDirectory(dir);

            IShellLinkW link = (IShellLinkW)(new ShellLinkCoClass());
            link.SetPath(targetPath);
            if (!string.IsNullOrEmpty(workingDir))
                link.SetWorkingDirectory(workingDir);
            if (!string.IsNullOrEmpty(description))
                link.SetDescription(description);
            if (!string.IsNullOrEmpty(iconPath))
                link.SetIconLocation(iconPath, iconIndex);

            if (!string.IsNullOrEmpty(appUserModelId))
            {
                try
                {
                    IPropertyStore store = link as IPropertyStore;
                    if (store != null)
                    {
                        PROPERTYKEY pkey = new PROPERTYKEY();
                        pkey.fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
                        pkey.pid = 5;
                        PROPVARIANT pv = new PROPVARIANT();
                        pv.vt = 31; // VT_LPWSTR
                        pv.pszVal = Marshal.StringToCoTaskMemUni(appUserModelId);
                        try
                        {
                            store.SetValue(ref pkey, ref pv);
                            store.Commit();
                        }
                        finally
                        {
                            NativeMethods.PropVariantClear(ref pv);
                        }
                    }
                }
                catch { }
            }

            IPersistFile persist = (IPersistFile)link;
            persist.Save(lnkPath, false);
        }

        private static void UpdatePinnedTaskbarShortcuts(string appExePath, string freshIconPath)
        {
            try
            {
                string appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
                string pinnedDir = System.IO.Path.Combine(appData, @"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
                if (!Directory.Exists(pinnedDir)) return;

                string[] lnks = Directory.GetFiles(pinnedDir, "*.lnk");
                for (int i = 0; i < lnks.Length; i++)
                {
                    try
                    {
                        IShellLinkW link = (IShellLinkW)(new ShellLinkCoClass());
                        IPersistFile pf = (IPersistFile)link;
                        pf.Load(lnks[i], 0);
                        StringBuilder sb = new StringBuilder(520);
                        link.GetPath(sb, sb.Capacity, IntPtr.Zero, 0);
                        string target = sb.ToString();
                        if (!string.IsNullOrEmpty(target) &&
                            (string.Equals(target, appExePath, StringComparison.OrdinalIgnoreCase) ||
                             target.EndsWith(@"\ZT47-8085-Sim.exe", StringComparison.OrdinalIgnoreCase) ||
                             target.EndsWith(@"\ZT47-Simulator.exe", StringComparison.OrdinalIgnoreCase)))
                        {
                            link.SetPath(appExePath);
                            link.SetIconLocation(freshIconPath, 0);
                            IPropertyStore store = link as IPropertyStore;
                            if (store != null)
                            {
                                PROPERTYKEY pkey = new PROPERTYKEY();
                                pkey.fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
                                pkey.pid = 5;
                                PROPVARIANT pv = new PROPVARIANT();
                                pv.vt = 31;
                                pv.pszVal = Marshal.StringToCoTaskMemUni(AppUserModelId);
                                try { store.SetValue(ref pkey, ref pv); store.Commit(); }
                                finally { NativeMethods.PropVariantClear(ref pv); }
                            }
                            pf.Save(lnks[i], false);
                        }
                    }
                    catch { }
                }
            }
            catch { }
        }

        private static void RefreshShellIconCache(string appExePath, string legacyExePath, string freshIconPath, string startMenuFolder, string startMenuLnk, string desktopLnk)
        {
            try
            {
                string[] filePaths = new string[] { appExePath, legacyExePath, freshIconPath, startMenuLnk, desktopLnk };
                for (int i = 0; i < filePaths.Length; i++)
                {
                    if (!string.IsNullOrEmpty(filePaths[i]) && File.Exists(filePaths[i]))
                    {
                        IntPtr p = Marshal.StringToHGlobalUni(filePaths[i]);
                        try
                        {
                            NativeMethods.SHChangeNotify(0x00002000 /* SHCNE_UPDATEITEM */, 0x0005 /* SHCNF_PATHW | SHCNF_FLUSH */, p, IntPtr.Zero);
                        }
                        finally
                        {
                            Marshal.FreeHGlobal(p);
                        }
                    }
                }
                if (!string.IsNullOrEmpty(startMenuFolder) && Directory.Exists(startMenuFolder))
                {
                    IntPtr pDir = Marshal.StringToHGlobalUni(startMenuFolder);
                    try { NativeMethods.SHChangeNotify(0x00001000 /* SHCNE_UPDATEDIR */, 0x0005, pDir, IntPtr.Zero); }
                    finally { Marshal.FreeHGlobal(pDir); }
                }
                NativeMethods.SHChangeNotify(0x08000000 /* SHCNE_ASSOCCHANGED */, 0x0005 /* SHCNF_IDLIST | SHCNF_FLUSH */, IntPtr.Zero, IntPtr.Zero);

                string sysDir = Environment.SystemDirectory;
                string ie4u = System.IO.Path.Combine(sysDir, "ie4uinit.exe");
                if (File.Exists(ie4u))
                {
                    string[] args = new string[] { "-ClearIconCache", "-show" };
                    for (int a = 0; a < args.Length; a++)
                    {
                        try
                        {
                            ProcessStartInfo psi = new ProcessStartInfo(ie4u, args[a]);
                            psi.CreateNoWindow = true;
                            psi.UseShellExecute = false;
                            psi.WindowStyle = ProcessWindowStyle.Hidden;
                            Process proc = Process.Start(psi);
                            if (proc != null) proc.WaitForExit(2500);
                        }
                        catch { }
                    }
                }
            }
            catch { }
        }

        public static void Install(InstallOptions opts, Func<bool> isCancelled, Action<int, int, int, string> progress)
        {
            string installDir = System.IO.Path.GetFullPath(opts.InstallDir.TrimEnd('\\', '/'));
            string installDirWithSlash = installDir + "\\";

            if (progress != null) progress(1, 0, opts.TotalFilesHint, "Preparing destination folder...");
            List<Process> running = FindRunningInstances(installDir);
            if (running.Count > 0)
            {
                if (opts.ForceClose)
                {
                    for (int i = 0; i < running.Count; i++)
                    {
                        try { running[i].Kill(); running[i].WaitForExit(3000); } catch { }
                    }
                }
                else
                {
                    throw new InvalidOperationException("ZT47-8085-Sim is currently running in " + installDir + ". Close it before installing.");
                }
            }

            if (!Directory.Exists(installDir))
                Directory.CreateDirectory(installDir);

            string tempCab = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "zt47-payload-" + Guid.NewGuid().ToString("N") + ".cab");
            List<string> installedFiles = new List<string>();
            long totalExtractedBytes = 0;

            try
            {
                if (progress != null) progress(4, 0, opts.TotalFilesHint, "Unpacking solid LZX:21 crystal archive...");
                ExtractResourceToFile("ZT47.Payload.cab", tempCab);

                int extractedCount = 0;
                int expectedTotal = opts.TotalFilesHint > 0 ? opts.TotalFilesHint : 2292;
                Exception callbackError = null;

                NativeMethods.CabinetCallback cb = delegate(IntPtr ctx, uint notification, IntPtr param1, IntPtr param2)
                {
                    try
                    {
                        if (notification == NativeMethods.SPFILENOTIFY_CABINETINFO ||
                            notification == NativeMethods.SPFILENOTIFY_NEEDNEWCABINET)
                        {
                            return 0;
                        }
                        if (notification == NativeMethods.SPFILENOTIFY_FILEINCABINET)
                        {
                            if (isCancelled != null && isCancelled())
                                return NativeMethods.FILEOP_ABORT;

                            IntPtr namePtr = Marshal.ReadIntPtr(param1, 0);
                            uint fileSize = (uint)Marshal.ReadInt32(param1, 8);
                            string rel = Marshal.PtrToStringUni(namePtr);
                            if (string.IsNullOrEmpty(rel))
                                return NativeMethods.FILEOP_ABORT;

                            rel = rel.Replace('/', '\\').TrimStart('\\');
                            if (rel.Contains(".."))
                                throw new InvalidOperationException("Unsafe path in cabinet: " + rel);

                            string fullTarget = System.IO.Path.GetFullPath(System.IO.Path.Combine(installDir, rel));
                            if (!fullTarget.StartsWith(installDirWithSlash, StringComparison.OrdinalIgnoreCase))
                                throw new InvalidOperationException("Path outside install directory: " + rel);
                            if (fullTarget.Length >= 259)
                                throw new PathTooLongException("Destination path exceeds MAX_PATH (260 chars): " + fullTarget);

                            string parentDir = System.IO.Path.GetDirectoryName(fullTarget);
                            if (!string.IsNullOrEmpty(parentDir) && !Directory.Exists(parentDir))
                                Directory.CreateDirectory(parentDir);

                            if (File.Exists(fullTarget))
                            {
                                FileAttributes attr = File.GetAttributes(fullTarget);
                                if ((attr & FileAttributes.ReadOnly) != 0)
                                    File.SetAttributes(fullTarget, attr & ~FileAttributes.ReadOnly);
                            }

                            char[] targetChars = (fullTarget + "\0").ToCharArray();
                            Marshal.Copy(targetChars, 0, IntPtr.Add(param1, 22), targetChars.Length);

                            installedFiles.Add(rel);
                            totalExtractedBytes += fileSize;
                            extractedCount++;

                            int stepMod = expectedTotal <= 80 ? 1 : 20;
                            if (progress != null && (extractedCount % stepMod == 0 || extractedCount == 1 || extractedCount == expectedTotal))
                            {
                                int pct = 7 + (int)Math.Min(82.0, (extractedCount * 82.0) / Math.Max(1, expectedTotal));
                                progress(pct, extractedCount, expectedTotal, rel);
                            }
                            return NativeMethods.FILEOP_DOIT;
                        }
                        if (notification == NativeMethods.SPFILENOTIFY_FILEEXTRACTED)
                        {
                            uint winErr = (uint)Marshal.ReadInt32(param1, 16);
                            return winErr;
                        }
                        return 0;
                    }
                    catch (Exception ex)
                    {
                        callbackError = ex;
                        return NativeMethods.FILEOP_ABORT;
                    }
                };

                bool ok = NativeMethods.SetupIterateCabinetW(tempCab, 0, cb, IntPtr.Zero);
                GC.KeepAlive(cb);

                if (isCancelled != null && isCancelled())
                {
                    RollbackPartialInstall(installDir, installedFiles);
                    throw new OperationCanceledException("Installation was cancelled by the user.");
                }
                if (callbackError != null)
                {
                    RollbackPartialInstall(installDir, installedFiles);
                    throw callbackError;
                }
                if (!ok)
                {
                    int err = Marshal.GetLastWin32Error();
                    RollbackPartialInstall(installDir, installedFiles);
                    throw new InvalidOperationException("Cabinet extraction failed (Win32 error " + err + ").");
                }
            }
            finally
            {
                try { if (File.Exists(tempCab)) File.Delete(tempCab); } catch { }
            }

            if (progress != null) progress(91, installedFiles.Count, installedFiles.Count, "Installing Uninstaller...");
            string legacyUninst = System.IO.Path.Combine(installDir, "Uninstall.exe");
            try { if (File.Exists(legacyUninst)) File.Delete(legacyUninst); } catch { }
            string uninstallerPath = System.IO.Path.Combine(installDir, "Uninstall-ZT47.exe");
            ExtractResourceToFile("ZT47.Uninstall.exe", uninstallerPath);
            try { File.SetLastWriteTimeUtc(uninstallerPath, DateTime.UtcNow); } catch { }
            installedFiles.Add("Uninstall-ZT47.exe");

            string legacyExePath = System.IO.Path.Combine(installDir, @"bin\ZT47-8085-Sim.exe");
            string appExePath = System.IO.Path.Combine(installDir, @"bin\ZT47-Simulator.exe");
            string userGuidePath = System.IO.Path.Combine(installDir, @"share\doc\gnusim8085\help\userguide.htm");

            // Ensure primary pure-Rust binary bin\ZT47-Simulator.exe is active and timestamp-refreshed
            try
            {
                if (File.Exists(appExePath))
                {
                    File.SetLastWriteTimeUtc(appExePath, DateTime.UtcNow);
                }
                else if (File.Exists(legacyExePath))
                {
                    File.SetLastWriteTimeUtc(legacyExePath, DateTime.UtcNow);
                    File.Copy(legacyExePath, appExePath, true);
                    File.SetLastWriteTimeUtc(appExePath, DateTime.UtcNow);
                    installedFiles.Add(@"bin\ZT47-Simulator.exe");
                }
                string oldJsonManifest = System.IO.Path.Combine(installDir, "install-manifest.json");
                if (File.Exists(oldJsonManifest))
                {
                    try { File.Delete(oldJsonManifest); } catch { }
                }
            }
            catch { }
            try
            {
                string iconsDir = System.IO.Path.Combine(installDir, @"share\icons");
                if (Directory.Exists(iconsDir))
                {
                    string[] oldIcons = Directory.GetFiles(iconsDir, "zt47-logo-*.ico");
                    for (int i = 0; i < oldIcons.Length; i++)
                    {
                        try { File.Delete(oldIcons[i]); } catch { }
                    }
                }
            }
            catch { }

            string freshIconRel = @"share\icons\zt47-logo-" + DateTime.UtcNow.Ticks.ToString("x") + ".ico";
            string freshIconPath = System.IO.Path.Combine(installDir, freshIconRel);
            ExtractResourceToFile("ZT47.AppIcon.ico", freshIconPath);
            installedFiles.Add(freshIconRel);

            string startMenuFolder = "";
            string startMenuAppLnk = "";
            string desktopLnk = "";

            if (opts.CreateStartMenu)
            {
                if (progress != null) progress(94, installedFiles.Count, installedFiles.Count, "Creating Start Menu shortcuts...");
                string programsBase = opts.AllUsers
                    ? Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms)
                    : Environment.GetFolderPath(Environment.SpecialFolder.Programs);
                startMenuFolder = System.IO.Path.Combine(programsBase, AppName);
                startMenuAppLnk = System.IO.Path.Combine(startMenuFolder, "ZT47-8085-Sim.lnk");
                CreateShortcut(
                    startMenuAppLnk,
                    appExePath,
                    installDir,
                    "ZT47-8085-Sim - Intel 8085 Microprocessor Simulator",
                    freshIconPath,
                    0,
                    AppUserModelId);
                if (File.Exists(userGuidePath))
                {
                    CreateShortcut(
                        System.IO.Path.Combine(startMenuFolder, "ZT47-8085-Sim User Guide.lnk"),
                        userGuidePath,
                        System.IO.Path.GetDirectoryName(userGuidePath),
                        "ZT47-8085-Sim Offline HTML User Guide",
                        freshIconPath,
                        0,
                        null);
                }
                CreateShortcut(
                    System.IO.Path.Combine(startMenuFolder, "Uninstall ZT47-8085-Sim.lnk"),
                    uninstallerPath,
                    installDir,
                    "Uninstall ZT47-8085-Sim",
                    freshIconPath,
                    0,
                    null);
            }

            if (opts.CreateDesktop)
            {
                if (progress != null) progress(96, installedFiles.Count, installedFiles.Count, "Creating Desktop shortcut...");
                string desktopBase = opts.AllUsers
                    ? Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory)
                    : Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                desktopLnk = System.IO.Path.Combine(desktopBase, "ZT47-8085-Sim.lnk");
                CreateShortcut(
                    desktopLnk,
                    appExePath,
                    installDir,
                    "ZT47-8085-Sim - Intel 8085 Microprocessor Simulator",
                    freshIconPath,
                    0,
                    AppUserModelId);
            }

            UpdatePinnedTaskbarShortcuts(appExePath, freshIconPath);

            if (!opts.NoRegistry)
            {
                if (progress != null) progress(98, installedFiles.Count, installedFiles.Count, "Registering with Windows Installed Apps...");
                RegistryKey rootKey = opts.AllUsers ? Registry.LocalMachine : Registry.CurrentUser;
                using (RegistryKey uk = rootKey.CreateSubKey(UninstallKeyPath))
                {
                    if (uk != null)
                    {
                        uk.SetValue("DisplayName", AppName, RegistryValueKind.String);
                        uk.SetValue("DisplayVersion", AppVersion, RegistryValueKind.String);
                        uk.SetValue("Publisher", Publisher, RegistryValueKind.String);
                        uk.SetValue("DisplayIcon", freshIconPath + ",0", RegistryValueKind.String);
                        uk.SetValue("InstallLocation", installDir, RegistryValueKind.String);
                        uk.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"), RegistryValueKind.String);
                        uk.SetValue("UninstallString", "\"" + uninstallerPath + "\"", RegistryValueKind.String);
                        uk.SetValue("QuietUninstallString", "\"" + uninstallerPath + "\" /S", RegistryValueKind.String);
                        uk.SetValue("URLInfoAbout", "https://www.gnusim8085.org/", RegistryValueKind.String);
                        uk.SetValue("NoModify", 1, RegistryValueKind.DWord);
                        uk.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                        int sizeKb = (int)Math.Max(1024L, totalExtractedBytes / 1024L);
                        uk.SetValue("EstimatedSize", sizeKb, RegistryValueKind.DWord);
                    }
                }

                try
                {
                    using (RegistryKey gpuKey = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\DirectX\UserGpuPreferences"))
                    {
                        if (gpuKey != null)
                            gpuKey.SetValue(appExePath, "GpuPreference=1;", RegistryValueKind.String);
                    }
                }
                catch { }

                if (opts.AssociateAsm)
                    RegisterFileAssociation(rootKey, appExePath, freshIconPath);
                if (opts.AddToPath)
                    AddToPathEnv(opts.AllUsers, System.IO.Path.Combine(installDir, "bin"));
            }

            RefreshShellIconCache(appExePath, legacyExePath, freshIconPath, startMenuFolder, startMenuAppLnk, desktopLnk);

            if (progress != null) progress(99, installedFiles.Count, installedFiles.Count, "Writing installation manifest...");
            WriteManifest(installDir, opts, startMenuFolder, desktopLnk, installedFiles);

            if (progress != null) progress(100, installedFiles.Count, installedFiles.Count, "Complete");
        }

        private static void WriteManifest(string installDir, InstallOptions opts, string startMenuDir, string desktopLnk, List<string> files)
        {
            StringBuilder sb = new StringBuilder();
            sb.AppendLine("; ZT47-8085-Sim Installation Manifest");
            sb.AppendLine("[Install]");
            sb.AppendLine("Version=" + AppVersion);
            sb.AppendLine("Scope=" + (opts.AllUsers ? "AllUsers" : "CurrentUser"));
            sb.AppendLine("StartMenuDir=" + (startMenuDir ?? ""));
            sb.AppendLine("DesktopShortcut=" + (desktopLnk ?? ""));
            sb.AppendLine("FileAssoc=" + (!opts.NoRegistry && opts.AssociateAsm ? "1" : "0"));
            sb.AppendLine("AddedPath=" + (!opts.NoRegistry && opts.AddToPath ? "1" : "0"));
            sb.AppendLine();
            sb.AppendLine("[Files]");
            for (int i = 0; i < files.Count; i++)
                sb.AppendLine(files[i]);
            File.WriteAllText(System.IO.Path.Combine(installDir, "install-manifest.ini"), sb.ToString(), Encoding.UTF8);
        }

        private static void RegisterFileAssociation(RegistryKey rootKey, string appExePath, string iconPath)
        {
            try
            {
                string classesPrefix = @"Software\Classes\";
                using (RegistryKey progKey = rootKey.CreateSubKey(classesPrefix + ProgId))
                {
                    if (progKey != null)
                    {
                        progKey.SetValue("", "Intel 8085 Assembly Source File", RegistryValueKind.String);
                        using (RegistryKey iconKey = progKey.CreateSubKey("DefaultIcon"))
                        {
                            if (iconKey != null) iconKey.SetValue("", "\"" + iconPath + "\",0", RegistryValueKind.String);
                        }
                        using (RegistryKey cmdKey = progKey.CreateSubKey(@"shell\open\command"))
                        {
                            if (cmdKey != null) cmdKey.SetValue("", "\"" + appExePath + "\" \"%1\"", RegistryValueKind.String);
                        }
                    }
                }
                using (RegistryKey extKey = rootKey.CreateSubKey(classesPrefix + ".asm"))
                {
                    if (extKey != null)
                    {
                        string existing = extKey.GetValue("") as string;
                        if (string.IsNullOrEmpty(existing))
                            extKey.SetValue("", ProgId, RegistryValueKind.String);
                        using (RegistryKey ow = extKey.CreateSubKey("OpenWithProgids"))
                        {
                            if (ow != null) ow.SetValue(ProgId, "", RegistryValueKind.String);
                        }
                    }
                }
                NativeMethods.SHChangeNotify(0x08000000, 0x0000, IntPtr.Zero, IntPtr.Zero);
            }
            catch { }
        }

        private static void AddToPathEnv(bool allUsers, string binDir)
        {
            try
            {
                string subKey = allUsers
                    ? @"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"
                    : @"Environment";
                RegistryKey root = allUsers ? Registry.LocalMachine : Registry.CurrentUser;
                using (RegistryKey envKey = root.OpenSubKey(subKey, true))
                {
                    if (envKey == null) return;
                    string raw = envKey.GetValue("Path", "", RegistryValueOptions.DoNotExpandEnvironmentNames) as string;
                    if (raw == null) raw = "";
                    string[] parts = raw.Split(new char[] { ';' }, StringSplitOptions.RemoveEmptyEntries);
                    string normBin = binDir.TrimEnd('\\');
                    for (int i = 0; i < parts.Length; i++)
                    {
                        if (string.Equals(parts[i].Trim().Trim('"').TrimEnd('\\'), normBin, StringComparison.OrdinalIgnoreCase))
                            return;
                    }
                    string updated = raw.Length == 0 ? binDir : (raw.TrimEnd(';') + ";" + binDir);
                    envKey.SetValue("Path", updated, RegistryValueKind.ExpandString);
                    IntPtr res;
                    NativeMethods.SendMessageTimeout(new IntPtr(0xffff), 0x001A, IntPtr.Zero, "Environment", 0x0002, 2000, out res);
                }
            }
            catch { }
        }

        private static void RollbackPartialInstall(string installDir, List<string> files)
        {
            string baseWithSlash = installDir.TrimEnd('\\') + "\\";
            for (int i = files.Count - 1; i >= 0; i--)
            {
                try
                {
                    string f = System.IO.Path.GetFullPath(System.IO.Path.Combine(installDir, files[i]));
                    if (f.StartsWith(baseWithSlash, StringComparison.OrdinalIgnoreCase) && File.Exists(f))
                        File.Delete(f);
                }
                catch { }
            }
        }
    }

    // Reusable Animated Glass Toggle Card Component
    internal sealed class GlassToggleCard : Border
    {
        private bool _isChecked;
        private readonly Border _switchTrack;
        private readonly Ellipse _switchKnob;
        private readonly TranslateTransform _knobShift;
        public event EventHandler CheckedChanged;

        public bool IsChecked
        {
            get { return _isChecked; }
            set
            {
                if (_isChecked != value)
                {
                    _isChecked = value;
                    AnimateVisualState(true);
                    if (CheckedChanged != null) CheckedChanged(this, EventArgs.Empty);
                }
            }
        }

        public GlassToggleCard(string title, string subtitle, bool initialChecked, bool compact)
        {
            _isChecked = initialChecked;
            CornerRadius = new CornerRadius(12);
            Padding = compact ? new Thickness(13, 10, 13, 10) : new Thickness(15, 11, 15, 11);
            BorderThickness = new Thickness(1);
            Cursor = Cursors.Hand;

            Grid g = new Grid();
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            StackPanel sp = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 10, 0) };
            sp.Children.Add(new TextBlock
            {
                Text = title,
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = compact ? 12.0 : 12.5,
                FontWeight = FontWeights.SemiBold
            });
            if (!string.IsNullOrEmpty(subtitle))
            {
                sp.Children.Add(new TextBlock
                {
                    Text = subtitle,
                    Foreground = new SolidColorBrush(Color.FromArgb(165, 209, 250, 229)),
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 10.8,
                    Margin = new Thickness(0, 2, 0, 0),
                    TextTrimming = TextTrimming.CharacterEllipsis
                });
            }
            g.Children.Add(sp);

            _switchTrack = new Border
            {
                Width = 40,
                Height = 22,
                CornerRadius = new CornerRadius(11),
                BorderThickness = new Thickness(1),
                VerticalAlignment = VerticalAlignment.Center,
                Padding = new Thickness(2)
            };
            _knobShift = new TranslateTransform(_isChecked ? 18 : 0, 0);
            _switchKnob = new Ellipse
            {
                Width = 16,
                Height = 16,
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Center,
                Fill = Brushes.White,
                RenderTransform = _knobShift,
                Effect = new DropShadowEffect { Color = Colors.Black, BlurRadius = 5, ShadowDepth = 1, Opacity = 0.35 }
            };
            _switchTrack.Child = _switchKnob;
            Grid.SetColumn(_switchTrack, 1);
            g.Children.Add(_switchTrack);

            Child = g;
            AnimateVisualState(false);

            MouseLeftButtonUp += delegate { IsChecked = !IsChecked; };
            MouseEnter += delegate { Opacity = 0.94; };
            MouseLeave += delegate { Opacity = 1.0; };
        }

        private void AnimateVisualState(bool animate)
        {
            if (_isChecked)
            {
                LinearGradientBrush fill = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
                fill.GradientStops.Add(new GradientStop(Color.FromArgb(44, 16, 185, 129), 0.0));
                fill.GradientStops.Add(new GradientStop(Color.FromArgb(22, 52, 211, 153), 1.0));
                Background = fill;
                BorderBrush = new SolidColorBrush(Color.FromArgb(130, 52, 211, 153));

                _switchTrack.Background = new LinearGradientBrush(
                    Color.FromRgb(16, 185, 129),
                    Color.FromRgb(52, 211, 153),
                    new Point(0, 0), new Point(1, 0));
                _switchTrack.BorderBrush = new SolidColorBrush(Color.FromArgb(160, 167, 243, 208));
            }
            else
            {
                Background = new SolidColorBrush(Color.FromArgb(16, 255, 255, 255));
                BorderBrush = new SolidColorBrush(Color.FromArgb(42, 255, 255, 255));

                _switchTrack.Background = new SolidColorBrush(Color.FromArgb(35, 255, 255, 255));
                _switchTrack.BorderBrush = new SolidColorBrush(Color.FromArgb(55, 255, 255, 255));
            }

            double targetX = _isChecked ? 18.0 : 0.0;
            if (animate)
            {
                DoubleAnimation anim = new DoubleAnimation(targetX, TimeSpan.FromMilliseconds(160));
                anim.EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut };
                _knobShift.BeginAnimation(TranslateTransform.XProperty, anim);
            }
            else
            {
                _knobShift.X = targetX;
            }
        }
    }

    internal sealed class GlassSetupWindow : Window
    {
        private readonly InstallOptions _opts;
        private readonly string _exePath;
        private readonly BitmapImage _logo;

        // Sidebar Stepper visuals (4 crisp installer steps; interactive tour runs inside the app on first launch)
        private readonly Border[] _stepBadges = new Border[4];
        private readonly TextBlock[] _stepBadgeTexts = new TextBlock[4];
        private readonly TextBlock[] _stepTitles = new TextBlock[4];
        private readonly Border[] _stepRows = new Border[4];

        // Pages & stage transition container
        private Grid _stageContainer;
        private FrameworkElement _pageWelcome;
        private FrameworkElement _pageLocation;
        private FrameworkElement _pageProgress;
        private FrameworkElement _pageFinish;

        // Page 1 controls
        private GlassToggleCard _tglAcceptLicense;

        // Page 2 controls
        private Border _cardScopeUser;
        private Border _cardScopeAll;
        private TextBox _txtPath;
        private TextBlock _txtSpaceInfo;
        private Border _spaceMeterFill;
        private GlassToggleCard _tglStartMenu;
        private GlassToggleCard _tglDesktop;
        private GlassToggleCard _tglAssoc;
        private GlassToggleCard _tglPath;

        // Page 3 controls
        private TextBlock _txtPctLarge;
        private TextBlock _txtFileCounter;
        private TextBlock _txtCurrentFile;
        private Grid _progTrackGrid;
        private Border _progFillBar;
        private TranslateTransform _shimmerShift;

        // Page 4 (Interactive Glassy App Options Tour) controls
        private int _tourIndex = 0;
        private readonly Border[] _tourTabPills = new Border[6];
        private readonly TextBlock[] _tourTabTexts = new TextBlock[6];
        private Border _tourProgFill;
        private Grid _tourProgTrack;
        private Border _tourStageCard;
        private TextBlock _tourMenuBadgeText;
        private TextBlock _tourCounterText;
        private TextBlock _tourHeadlineText;
        private TextBlock _tourDescText;
        private TextBlock _tourMockHeaderLeft;
        private TextBlock _tourMockHeaderRight;
        private TextBlock _tourMockCodeLine;
        private TextBlock _tourBullet1;
        private TextBlock _tourBullet2;
        private TextBlock _tourBullet3;

        // Page 5 (Finish) controls
        private TextBlock _txtInstalledPathSummary;
        private GlassToggleCard _tglLaunchNow;
        private GlassToggleCard _tglOpenGuide;

        // Footer controls
        private Border _btnBack;
        private TextBlock _btnBackText;
        private Border _btnCancel;
        private TextBlock _btnCancelText;
        private Border _btnPrimary;
        private TextBlock _btnPrimaryText;

        // In-Window Frosted Glass Modal Overlay
        private Grid _modalOverlay;
        private TextBlock _modalTitle;
        private TextBlock _modalBody;
        private Border _modalBtnPrimary;
        private TextBlock _modalBtnPrimaryText;
        private Border _modalBtnSecondary;
        private TextBlock _modalBtnSecondaryText;
        private Action<bool> _modalCallback;

        private int _currentStep = -1;
        private bool _isAllUsersSelected;
        private bool _updatingScopePath;
        private bool _installing;
        private volatile bool _cancelRequested;

        public GlassSetupWindow(InstallOptions opts, string exePath)
        {
            _opts = opts;
            _exePath = exePath;
            _isAllUsersSelected = opts.AllUsers;
            _logo = InstallerEngine.LoadEmbeddedBitmap("ZT47.Logo.png");

            Title = "ZT47-8085-Sim Setup";
            Width = 880;
            Height = 585;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            WindowStyle = WindowStyle.None;
            ResizeMode = ResizeMode.CanMinimize;
            Background = Brushes.Transparent;
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;

            PreviewKeyDown += OnWindowPreviewKeyDown;

            WindowChrome chrome = new WindowChrome();
            chrome.CaptionHeight = 0;
            chrome.CornerRadius = new CornerRadius(0);
            chrome.GlassFrameThickness = new Thickness(-1);
            chrome.ResizeBorderThickness = new Thickness(0);
            chrome.UseAeroCaptionButtons = false;
            WindowChrome.SetWindowChrome(this, chrome);

            if (_logo != null) Icon = _logo;

            Resources = LoadSlimGlassResources();
            SourceInitialized += delegate { NativeMethods.EnableAcrylicGlass(this); };

            Content = BuildWindowVisualTree();

            if (_opts.AutoStartElevated)
            {
                NavigateToStep(2, false);
                Loaded += delegate { BeginInstallWorker(); };
            }
            else
            {
                NavigateToStep(0, false);
            }
        }

        private static ResourceDictionary LoadSlimGlassResources()
        {
            const string xaml = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                    xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
  <Style x:Key='GlassScrollThumb' TargetType='{x:Type Thumb}'>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='{x:Type Thumb}'>
          <Border CornerRadius='3' Background='#486EE7B7' Margin='1,0,1,0'/>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='{x:Type ScrollBar}'>
    <Setter Property='Width' Value='8'/>
    <Setter Property='Background' Value='Transparent'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='{x:Type ScrollBar}'>
          <Grid Background='#10FFFFFF' Width='8'>
            <Track x:Name='PART_Track' IsDirectionReversed='true'>
              <Track.Thumb>
                <Thumb Style='{StaticResource GlassScrollThumb}'/>
              </Track.Thumb>
            </Track>
          </Grid>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
</ResourceDictionary>";
            return (ResourceDictionary)XamlReader.Parse(xaml);
        }

        private UIElement BuildWindowVisualTree()
        {
            Border outerFrame = new Border();
            outerFrame.CornerRadius = new CornerRadius(12);
            outerFrame.ClipToBounds = true;

            // Deep translucent obsidian-emerald glass backdrop (lets Windows 11 DWM Acrylic shine through!)
            LinearGradientBrush glassBase = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            glassBase.GradientStops.Add(new GradientStop(Color.FromArgb(222, 6, 20, 13), 0.0));
            glassBase.GradientStops.Add(new GradientStop(Color.FromArgb(232, 4, 14, 9), 0.55));
            glassBase.GradientStops.Add(new GradientStop(Color.FromArgb(236, 5, 18, 12), 1.0));
            outerFrame.Background = glassBase;

            outerFrame.BorderThickness = new Thickness(1);
            LinearGradientBrush outerRim = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            outerRim.GradientStops.Add(new GradientStop(Color.FromArgb(105, 255, 255, 255), 0.0));
            outerRim.GradientStops.Add(new GradientStop(Color.FromArgb(28, 52, 211, 153), 0.48));
            outerRim.GradientStops.Add(new GradientStop(Color.FromArgb(72, 110, 231, 183), 1.0));
            outerFrame.BorderBrush = outerRim;

            Grid root = new Grid();
            outerFrame.Child = root;

            // 1. Animated Ambient Aurora Glass Orbs + Subtle Silicon Grid
            root.Children.Add(BuildAmbientAuroraLayer());

            // 2. Main Chrome + 2-Column Content Grid
            Grid shell = new Grid();
            shell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(44) });
            shell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            root.Children.Add(shell);

            UIElement titleBar = BuildGlassTitleBar();
            Grid.SetRow(titleBar, 0);
            shell.Children.Add(titleBar);

            Grid columns = new Grid();
            columns.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(252) });
            columns.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            Grid.SetRow(columns, 1);
            shell.Children.Add(columns);

            UIElement sidebar = BuildFrostedSidebar();
            Grid.SetColumn(sidebar, 0);
            columns.Children.Add(sidebar);

            UIElement mainStage = BuildRightStage();
            Grid.SetColumn(mainStage, 1);
            columns.Children.Add(mainStage);

            // 3. In-Window Frosted Glass Modal Dialog Layer
            _modalOverlay = BuildGlassModalOverlay();
            root.Children.Add(_modalOverlay);

            return outerFrame;
        }

        private UIElement BuildAmbientAuroraLayer()
        {
            Canvas canvas = new Canvas { IsHitTestVisible = false, ClipToBounds = true };

            // Top-left luminous emerald aurora orb
            Ellipse orbEmerald = new Ellipse
            {
                Width = 420,
                Height = 420,
                Fill = new RadialGradientBrush(
                    Color.FromArgb(68, 52, 211, 153),
                    Color.FromArgb(0, 16, 185, 129))
            };
            Canvas.SetLeft(orbEmerald, -120);
            Canvas.SetTop(orbEmerald, -130);
            TranslateTransform shift1 = new TranslateTransform(0, 0);
            orbEmerald.RenderTransform = shift1;
            canvas.Children.Add(orbEmerald);

            DoubleAnimation drift1X = new DoubleAnimation(-10, 35, TimeSpan.FromSeconds(7.5))
            {
                AutoReverse = true,
                RepeatBehavior = RepeatBehavior.Forever,
                EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut }
            };
            DoubleAnimation drift1Y = new DoubleAnimation(-8, 28, TimeSpan.FromSeconds(9.2))
            {
                AutoReverse = true,
                RepeatBehavior = RepeatBehavior.Forever,
                EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut }
            };
            shift1.BeginAnimation(TranslateTransform.XProperty, drift1X);
            shift1.BeginAnimation(TranslateTransform.YProperty, drift1Y);

            // Center-right teal-mint glass glow
            Ellipse orbMint = new Ellipse
            {
                Width = 360,
                Height = 360,
                Fill = new RadialGradientBrush(
                    Color.FromArgb(42, 45, 212, 191),
                    Color.FromArgb(0, 20, 184, 166))
            };
            Canvas.SetLeft(orbMint, 530);
            Canvas.SetTop(orbMint, 40);
            TranslateTransform shift2 = new TranslateTransform(0, 0);
            orbMint.RenderTransform = shift2;
            canvas.Children.Add(orbMint);

            DoubleAnimation drift2Y = new DoubleAnimation(-20, 30, TimeSpan.FromSeconds(8.4))
            {
                AutoReverse = true,
                RepeatBehavior = RepeatBehavior.Forever,
                EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut }
            };
            shift2.BeginAnimation(TranslateTransform.YProperty, drift2Y);

            // Bottom-left warm gold 8085 pin-accent glow
            Ellipse orbGold = new Ellipse
            {
                Width = 300,
                Height = 300,
                Fill = new RadialGradientBrush(
                    Color.FromArgb(32, 251, 191, 36),
                    Color.FromArgb(0, 245, 158, 11))
            };
            Canvas.SetLeft(orbGold, 60);
            Canvas.SetTop(orbGold, 360);
            canvas.Children.Add(orbGold);

            return canvas;
        }

        private UIElement BuildGlassTitleBar()
        {
            Grid bar = new Grid();
            bar.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            bar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            Border dragZone = new Border { Background = Brushes.Transparent };
            dragZone.MouseLeftButtonDown += delegate(object s, MouseButtonEventArgs e)
            {
                if (e.ChangedButton == MouseButton.Left && e.ButtonState == MouseButtonState.Pressed && e.ClickCount == 1)
                {
                    try { DragMove(); } catch { }
                }
            };

            StackPanel left = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(18, 0, 0, 0)
            };
            Ellipse pulseDot = new Ellipse
            {
                Width = 8,
                Height = 8,
                Fill = new SolidColorBrush(Color.FromRgb(52, 211, 153)),
                Margin = new Thickness(0, 0, 9, 0),
                Effect = new DropShadowEffect { Color = Color.FromRgb(52, 211, 153), BlurRadius = 8, ShadowDepth = 0, Opacity = 0.9 }
            };
            left.Children.Add(pulseDot);

            left.Children.Add(new TextBlock
            {
                Text = "ZT47-8085-Sim Setup",
                Foreground = new SolidColorBrush(Color.FromArgb(230, 236, 253, 245)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                VerticalAlignment = VerticalAlignment.Center
            });

            Border verBadge = new Border
            {
                CornerRadius = new CornerRadius(6),
                Background = new SolidColorBrush(Color.FromArgb(26, 52, 211, 153)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(70, 52, 211, 153)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(7, 1.5, 7, 1.5),
                Margin = new Thickness(10, 0, 0, 0),
                VerticalAlignment = VerticalAlignment.Center
            };
            verBadge.Child = new TextBlock
            {
                Text = "v1.5.0 • x64",
                Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 10.5,
                FontWeight = FontWeights.SemiBold
            };
            left.Children.Add(verBadge);
            dragZone.Child = left;
            Grid.SetColumn(dragZone, 0);
            bar.Children.Add(dragZone);

            StackPanel right = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 12, 0)
            };

            Button btnMin = CreateWindowControlButton("—", false);
            btnMin.Margin = new Thickness(0, 0, 6, 0);
            btnMin.Click += delegate { WindowState = WindowState.Minimized; };
            right.Children.Add(btnMin);

            Button btnClose = CreateWindowControlButton("✕", true);
            btnClose.Click += delegate { RequestCancelOrClose(); };
            right.Children.Add(btnClose);

            Grid.SetColumn(right, 1);
            bar.Children.Add(right);
            return bar;
        }

        private static Button CreateWindowControlButton(string glyph, bool isClose)
        {
            Button btn = new Button
            {
                Width = 34,
                Height = 28,
                Focusable = false,
                Cursor = Cursors.Hand,
                Background = Brushes.Transparent,
                BorderThickness = new Thickness(0)
            };
            WindowChrome.SetIsHitTestVisibleInChrome(btn, true);

            ControlTemplate tpl = new ControlTemplate(typeof(Button));
            FrameworkElementFactory bd = new FrameworkElementFactory(typeof(Border), "bd");
            bd.SetValue(Border.CornerRadiusProperty, new CornerRadius(8));
            bd.SetValue(Border.BackgroundProperty, new SolidColorBrush(Color.FromArgb(18, 255, 255, 255)));
            bd.SetValue(Border.BorderBrushProperty, new SolidColorBrush(Color.FromArgb(30, 255, 255, 255)));
            bd.SetValue(Border.BorderThicknessProperty, new Thickness(1));

            FrameworkElementFactory txt = new FrameworkElementFactory(typeof(TextBlock), "txt");
            txt.SetValue(TextBlock.TextProperty, glyph);
            txt.SetValue(TextBlock.ForegroundProperty, new SolidColorBrush(Color.FromArgb(215, 255, 255, 255)));
            txt.SetValue(TextBlock.FontSizeProperty, 11.5);
            txt.SetValue(TextBlock.HorizontalAlignmentProperty, HorizontalAlignment.Center);
            txt.SetValue(TextBlock.VerticalAlignmentProperty, VerticalAlignment.Center);
            bd.AppendChild(txt);
            tpl.VisualTree = bd;

            Trigger hover = new Trigger { Property = UIElement.IsMouseOverProperty, Value = true };
            hover.Setters.Add(new Setter(Border.BackgroundProperty,
                isClose
                    ? new SolidColorBrush(Color.FromArgb(220, 220, 38, 38))
                    : new SolidColorBrush(Color.FromArgb(46, 255, 255, 255)),
                "bd"));
            hover.Setters.Add(new Setter(TextBlock.ForegroundProperty, Brushes.White, "txt"));
            tpl.Triggers.Add(hover);

            Trigger pressed = new Trigger { Property = Button.IsPressedProperty, Value = true };
            pressed.Setters.Add(new Setter(Border.BackgroundProperty,
                isClose
                    ? new SolidColorBrush(Color.FromArgb(245, 185, 28, 28))
                    : new SolidColorBrush(Color.FromArgb(70, 255, 255, 255)),
                "bd"));
            tpl.Triggers.Add(pressed);

            btn.Template = tpl;
            return btn;
        }

        private UIElement BuildFrostedSidebar()
        {
            Border rail = new Border
            {
                Margin = new Thickness(16, 4, 8, 16),
                CornerRadius = new CornerRadius(18),
                Padding = new Thickness(18, 20, 18, 16),
                BorderThickness = new Thickness(1)
            };
            LinearGradientBrush railBg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            railBg.GradientStops.Add(new GradientStop(Color.FromArgb(28, 255, 255, 255), 0.0));
            railBg.GradientStops.Add(new GradientStop(Color.FromArgb(12, 255, 255, 255), 0.5));
            railBg.GradientStops.Add(new GradientStop(Color.FromArgb(24, 16, 185, 129), 1.0));
            rail.Background = railBg;

            LinearGradientBrush railRim = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            railRim.GradientStops.Add(new GradientStop(Color.FromArgb(80, 255, 255, 255), 0.0));
            railRim.GradientStops.Add(new GradientStop(Color.FromArgb(20, 255, 255, 255), 0.55));
            railRim.GradientStops.Add(new GradientStop(Color.FromArgb(50, 110, 231, 183), 1.0));
            rail.BorderBrush = railRim;

            Grid g = new Grid();
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            g.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            rail.Child = g;

            // Hero Logo Pedestal + Title
            StackPanel brand = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center };
            Border logoPedestal = new Border
            {
                Width = 92,
                Height = 92,
                CornerRadius = new CornerRadius(22),
                Padding = new Thickness(8),
                HorizontalAlignment = HorizontalAlignment.Center,
                BorderThickness = new Thickness(1)
            };
            LinearGradientBrush pedBg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            pedBg.GradientStops.Add(new GradientStop(Color.FromArgb(46, 255, 255, 255), 0.0));
            pedBg.GradientStops.Add(new GradientStop(Color.FromArgb(18, 52, 211, 153), 1.0));
            logoPedestal.Background = pedBg;
            logoPedestal.BorderBrush = new SolidColorBrush(Color.FromArgb(95, 167, 243, 208));
            logoPedestal.Effect = new DropShadowEffect
            {
                Color = Color.FromRgb(16, 185, 129),
                BlurRadius = 26,
                ShadowDepth = 0,
                Opacity = 0.42
            };

            if (_logo != null)
            {
                Image img = new Image { Source = _logo, Stretch = Stretch.Uniform };
                RenderOptions.SetBitmapScalingMode(img, BitmapScalingMode.HighQuality);
                logoPedestal.Child = img;
            }
            brand.Children.Add(logoPedestal);

            brand.Children.Add(new TextBlock
            {
                Text = "ZT47-8085-Sim",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 18.5,
                FontWeight = FontWeights.Bold,
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 12, 0, 3)
            });
            brand.Children.Add(new TextBlock
            {
                Text = "Intel 8085 Microprocessor\nSimulator & Live Debugger",
                Foreground = new SolidColorBrush(Color.FromArgb(175, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 11.2,
                TextAlignment = TextAlignment.Center,
                LineHeight = 15.5
            });
            Grid.SetRow(brand, 0);
            g.Children.Add(brand);

            // Stepper Timeline (4 Steps)
            StackPanel steps = new StackPanel { Margin = new Thickness(0, 22, 0, 0), VerticalAlignment = VerticalAlignment.Top };
            string[] titles = new string[] { "Welcome & License", "Location & Options", "Installing Package", "Ready to Launch" };
            string[] subs = new string[] { "GPL-2.0+ open license", "Scope, path & shortcuts", "Solid LZX:21 extraction", "Launch app & user guide" };

            for (int i = 0; i < 4; i++)
            {
                Border row = new Border
                {
                    CornerRadius = new CornerRadius(11),
                    Padding = new Thickness(10, 7, 10, 7),
                    Margin = new Thickness(0, 0, 0, 6),
                    BorderThickness = new Thickness(1),
                    BorderBrush = Brushes.Transparent,
                    Background = Brushes.Transparent
                };
                Grid rg = new Grid();
                rg.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                rg.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

                Border badge = new Border
                {
                    Width = 26,
                    Height = 26,
                    CornerRadius = new CornerRadius(13),
                    Margin = new Thickness(0, 0, 10, 0),
                    BorderThickness = new Thickness(1),
                    VerticalAlignment = VerticalAlignment.Center
                };
                TextBlock bt = new TextBlock
                {
                    Text = (i + 1).ToString(),
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 11.5,
                    FontWeight = FontWeights.Bold,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center
                };
                badge.Child = bt;
                rg.Children.Add(badge);

                StackPanel st = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
                TextBlock tt = new TextBlock
                {
                    Text = titles[i],
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 12,
                    FontWeight = FontWeights.SemiBold
                };
                TextBlock ts = new TextBlock
                {
                    Text = subs[i],
                    Foreground = new SolidColorBrush(Color.FromArgb(130, 209, 250, 229)),
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 10.2
                };
                st.Children.Add(tt);
                st.Children.Add(ts);
                Grid.SetColumn(st, 1);
                rg.Children.Add(st);

                row.Child = rg;
                steps.Children.Add(row);

                _stepRows[i] = row;
                _stepBadges[i] = badge;
                _stepBadgeTexts[i] = bt;
                _stepTitles[i] = tt;
            }
            Grid.SetRow(steps, 1);
            g.Children.Add(steps);

            return rail;
        }

        private UIElement BuildRightStage()
        {
            Grid right = new Grid { Margin = new Thickness(8, 4, 18, 16) };
            right.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            right.RowDefinitions.Add(new RowDefinition { Height = new GridLength(54) });

            _stageContainer = new Grid();
            _pageWelcome = BuildWelcomePage();
            _pageLocation = BuildLocationPage();
            _pageProgress = BuildProgressPage();
            _pageFinish = BuildFinishPage();

            _stageContainer.Children.Add(_pageWelcome);
            _stageContainer.Children.Add(_pageLocation);
            _stageContainer.Children.Add(_pageProgress);
            _stageContainer.Children.Add(_pageFinish);
            Grid.SetRow(_stageContainer, 0);
            right.Children.Add(_stageContainer);

            // Bottom Glass Navigation Action Bar
            Grid nav = new Grid { Margin = new Thickness(0, 10, 0, 0) };
            _btnBack = CreateActionPill("← Back", false, out _btnBackText);
            _btnBack.HorizontalAlignment = HorizontalAlignment.Left;
            _btnBack.MouseLeftButtonUp += delegate { OnBackOrSkipClick(); };
            nav.Children.Add(_btnBack);

            StackPanel navRight = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right
            };

            _btnCancel = CreateActionPill("Cancel", false, out _btnCancelText);
            _btnCancel.Margin = new Thickness(0, 0, 10, 0);
            _btnCancel.MouseLeftButtonUp += delegate
            {
                if (_currentStep == 3 && !_installing)
                {
                    if (_tourIndex > 0) SelectTourStop(_tourIndex - 1, true);
                    return;
                }
                RequestCancelOrClose();
            };
            navRight.Children.Add(_btnCancel);

            _btnPrimary = CreateActionPill("Continue →", true, out _btnPrimaryText);
            _btnPrimary.MouseLeftButtonUp += delegate { OnPrimaryActionClick(); };
            navRight.Children.Add(_btnPrimary);

            nav.Children.Add(navRight);
            Grid.SetRow(nav, 1);
            right.Children.Add(nav);

            return right;
        }

        private static Border CreateGlassSurfaceCard(Thickness padding)
        {
            Border card = new Border
            {
                CornerRadius = new CornerRadius(16),
                Padding = padding,
                BorderThickness = new Thickness(1)
            };
            LinearGradientBrush fill = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            fill.GradientStops.Add(new GradientStop(Color.FromArgb(26, 255, 255, 255), 0.0));
            fill.GradientStops.Add(new GradientStop(Color.FromArgb(11, 255, 255, 255), 0.55));
            fill.GradientStops.Add(new GradientStop(Color.FromArgb(20, 52, 211, 153), 1.0));
            card.Background = fill;

            LinearGradientBrush rim = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(76, 255, 255, 255), 0.0));
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(22, 255, 255, 255), 0.5));
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(46, 110, 231, 183), 1.0));
            card.BorderBrush = rim;
            return card;
        }

        private FrameworkElement BuildWelcomePage()
        {
            Border card = CreateGlassSurfaceCard(new Thickness(22, 18, 22, 18));
            Grid g = new Grid();
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            g.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            card.Child = g;

            StackPanel header = new StackPanel();
            header.Children.Add(new TextBlock
            {
                Text = "Welcome to ZT47-8085-Sim",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 21,
                FontWeight = FontWeights.Bold
            });
            header.Children.Add(new TextBlock
            {
                Text = "Install ZT47-8085-Sim v1.5.0 — Pure-Rust Intel 8085 Studio, toggleable Vim Mode, 25 themes, two-pass macro assembler & live bus debugger.",
                Foreground = new SolidColorBrush(Color.FromArgb(195, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 4, 0, 12)
            });
            Grid.SetRow(header, 0);
            g.Children.Add(header);

            // Frosted dark glass license viewer
            Border licBox = new Border
            {
                CornerRadius = new CornerRadius(12),
                Background = new SolidColorBrush(Color.FromArgb(135, 3, 10, 6)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(46, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(12, 10, 6, 10),
                Margin = new Thickness(0, 0, 0, 12)
            };
            TextBox txtLic = new TextBox
            {
                Text = InstallerEngine.ReadEmbeddedText("ZT47.COPYING"),
                IsReadOnly = true,
                TextWrapping = TextWrapping.Wrap,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Background = Brushes.Transparent,
                BorderThickness = new Thickness(0),
                Foreground = new SolidColorBrush(Color.FromArgb(205, 220, 242, 228)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.0,
                CaretBrush = Brushes.Transparent
            };
            licBox.Child = txtLic;
            Grid.SetRow(licBox, 1);
            g.Children.Add(licBox);

            _tglAcceptLicense = new GlassToggleCard(
                "I accept the GNU General Public License (GPL-2.0+)",
                "Toggle on to unlock installation settings",
                false,
                true);
            _tglAcceptLicense.CheckedChanged += delegate { UpdateNavigationVisuals(); };
            Grid.SetRow(_tglAcceptLicense, 2);
            g.Children.Add(_tglAcceptLicense);

            return card;
        }

        private FrameworkElement BuildLocationPage()
        {
            Border card = CreateGlassSurfaceCard(new Thickness(22, 16, 22, 16));
            StackPanel sp = new StackPanel();
            card.Child = sp;

            Grid locTitleRow = new Grid();
            locTitleRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            locTitleRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            locTitleRow.Children.Add(new TextBlock
            {
                Text = "Installation Scope & Destination",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 19,
                FontWeight = FontWeights.Bold
            });
            if (_opts.ExistingInstallDetected)
            {
                Border upgBadge = new Border
                {
                    CornerRadius = new CornerRadius(8),
                    Background = new SolidColorBrush(Color.FromArgb(38, 16, 185, 129)),
                    BorderBrush = new SolidColorBrush(Color.FromArgb(110, 52, 211, 153)),
                    BorderThickness = new Thickness(1),
                    Padding = new Thickness(9, 3, 9, 3),
                    VerticalAlignment = VerticalAlignment.Center
                };
                upgBadge.Child = new TextBlock
                {
                    Text = "↻ Existing Install Detected",
                    Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208)),
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 10.5,
                    FontWeight = FontWeights.SemiBold
                };
                Grid.SetColumn(upgBadge, 1);
                locTitleRow.Children.Add(upgBadge);
            }
            sp.Children.Add(locTitleRow);
            sp.Children.Add(new TextBlock
            {
                Text = "Select per-user or system-wide setup and customize shortcuts.",
                Foreground = new SolidColorBrush(Color.FromArgb(180, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 11.8,
                Margin = new Thickness(0, 2, 0, 12)
            });

            // 2 Side-by-Side Glass Scope Cards
            Grid scopeGrid = new Grid { Margin = new Thickness(0, 0, 0, 12) };
            scopeGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            scopeGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(10) });
            scopeGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            _cardScopeUser = BuildScopeOptionCard("👤  Current User", "Recommended • No Admin Prompt", false);
            _cardScopeUser.MouseLeftButtonUp += delegate { SetScopeSelection(false); };
            Grid.SetColumn(_cardScopeUser, 0);
            scopeGrid.Children.Add(_cardScopeUser);

            _cardScopeAll = BuildScopeOptionCard("🛡  All Users", "Program Files • UAC Elevation", true);
            _cardScopeAll.MouseLeftButtonUp += delegate { SetScopeSelection(true); };
            Grid.SetColumn(_cardScopeAll, 2);
            scopeGrid.Children.Add(_cardScopeAll);
            sp.Children.Add(scopeGrid);

            // Frosted Glass Folder Picker Card
            Border pathCard = new Border
            {
                CornerRadius = new CornerRadius(12),
                Background = new SolidColorBrush(Color.FromArgb(18, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(45, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(13, 10, 13, 10),
                Margin = new Thickness(0, 0, 0, 12)
            };
            StackPanel pathStack = new StackPanel();
            pathCard.Child = pathStack;

            Grid pathInputRow = new Grid();
            pathInputRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            pathInputRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            Border inputBoxBorder = new Border
            {
                CornerRadius = new CornerRadius(8),
                Background = new SolidColorBrush(Color.FromArgb(145, 3, 10, 6)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(55, 110, 231, 183)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(9, 5, 9, 5),
                Margin = new Thickness(0, 0, 8, 0)
            };
            _txtPath = new TextBox
            {
                Text = _opts.InstallDir,
                Background = Brushes.Transparent,
                BorderThickness = new Thickness(0),
                Foreground = Brushes.White,
                CaretBrush = new SolidColorBrush(Color.FromRgb(110, 231, 183)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.8,
                VerticalContentAlignment = VerticalAlignment.Center
            };
            _txtPath.TextChanged += delegate { RefreshDiskSpaceMeter(); };
            inputBoxBorder.Child = _txtPath;
            pathInputRow.Children.Add(inputBoxBorder);

            TextBlock browseLbl;
            Border btnBrowse = CreateActionPill("Browse…", false, out browseLbl);
            btnBrowse.Padding = new Thickness(14, 6, 14, 6);
            btnBrowse.MouseLeftButtonUp += delegate { OnBrowseFolder(); };
            Grid.SetColumn(btnBrowse, 1);
            pathInputRow.Children.Add(btnBrowse);
            pathStack.Children.Add(pathInputRow);

            // Visual Disk Space Meter Row
            Grid spaceRow = new Grid { Margin = new Thickness(2, 8, 2, 0) };
            spaceRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(90) });
            spaceRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            Border meterBg = new Border
            {
                Height = 6,
                CornerRadius = new CornerRadius(3),
                Background = new SolidColorBrush(Color.FromArgb(35, 255, 255, 255)),
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 10, 0),
                ClipToBounds = true
            };
            _spaceMeterFill = new Border
            {
                Height = 6,
                CornerRadius = new CornerRadius(3),
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 18,
                Background = new SolidColorBrush(Color.FromRgb(52, 211, 153))
            };
            meterBg.Child = _spaceMeterFill;
            spaceRow.Children.Add(meterBg);

            _txtSpaceInfo = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromArgb(180, 167, 243, 208)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 10.8,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetColumn(_txtSpaceInfo, 1);
            spaceRow.Children.Add(_txtSpaceInfo);
            pathStack.Children.Add(spaceRow);
            sp.Children.Add(pathCard);

            // 2x2 Grid of Glass Toggle Cards
            Grid optsGrid = new Grid();
            optsGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            optsGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(10) });
            optsGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            optsGrid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            optsGrid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(10) });
            optsGrid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

            _tglStartMenu = new GlassToggleCard("Start Menu", "App, Guide & Uninstall", _opts.CreateStartMenu, true);
            Grid.SetRow(_tglStartMenu, 0); Grid.SetColumn(_tglStartMenu, 0);
            optsGrid.Children.Add(_tglStartMenu);

            _tglDesktop = new GlassToggleCard("Desktop Icon", "Quick launch shortcut", _opts.CreateDesktop, true);
            Grid.SetRow(_tglDesktop, 0); Grid.SetColumn(_tglDesktop, 2);
            optsGrid.Children.Add(_tglDesktop);

            _tglAssoc = new GlassToggleCard(".asm Files", "Open assembly files", _opts.AssociateAsm, true);
            Grid.SetRow(_tglAssoc, 2); Grid.SetColumn(_tglAssoc, 0);
            optsGrid.Children.Add(_tglAssoc);

            _tglPath = new GlassToggleCard("Add to PATH", "CLI access in terminal", _opts.AddToPath, true);
            Grid.SetRow(_tglPath, 2); Grid.SetColumn(_tglPath, 2);
            optsGrid.Children.Add(_tglPath);

            sp.Children.Add(optsGrid);

            RefreshScopeVisuals();
            RefreshDiskSpaceMeter();
            return card;
        }

        private static Border BuildScopeOptionCard(string title, string subtitle, bool unused)
        {
            Border b = new Border
            {
                CornerRadius = new CornerRadius(12),
                Padding = new Thickness(14, 10, 14, 10),
                BorderThickness = new Thickness(1.2),
                Cursor = Cursors.Hand
            };
            StackPanel sp = new StackPanel();
            sp.Children.Add(new TextBlock
            {
                Text = title,
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.8,
                FontWeight = FontWeights.Bold
            });
            sp.Children.Add(new TextBlock
            {
                Text = subtitle,
                Foreground = new SolidColorBrush(Color.FromArgb(170, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 10.8,
                Margin = new Thickness(0, 2, 0, 0)
            });
            b.Child = sp;
            return b;
        }

        private void SetScopeSelection(bool allUsers)
        {
            _isAllUsersSelected = allUsers;
            RefreshScopeVisuals();

            if (!_updatingScopePath && _txtPath != null)
            {
                _updatingScopePath = true;
                try
                {
                    string cur = _txtPath.Text.Trim();
                    string defUser = InstallOptions.DefaultUserDir();
                    string defAll = InstallOptions.DefaultAllUsersDir();
                    if (allUsers && (string.IsNullOrEmpty(cur) || string.Equals(cur, defUser, StringComparison.OrdinalIgnoreCase)))
                        _txtPath.Text = defAll;
                    else if (!allUsers && (string.IsNullOrEmpty(cur) || string.Equals(cur, defAll, StringComparison.OrdinalIgnoreCase)))
                        _txtPath.Text = defUser;
                }
                finally
                {
                    _updatingScopePath = false;
                }
            }
        }

        private void RefreshScopeVisuals()
        {
            ApplyScopeCardStyle(_cardScopeUser, !_isAllUsersSelected);
            ApplyScopeCardStyle(_cardScopeAll, _isAllUsersSelected);
        }

        private static void ApplyScopeCardStyle(Border card, bool active)
        {
            if (card == null) return;
            if (active)
            {
                LinearGradientBrush bg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
                bg.GradientStops.Add(new GradientStop(Color.FromArgb(52, 16, 185, 129), 0.0));
                bg.GradientStops.Add(new GradientStop(Color.FromArgb(24, 52, 211, 153), 1.0));
                card.Background = bg;
                card.BorderBrush = new SolidColorBrush(Color.FromRgb(52, 211, 153));
                card.Effect = new DropShadowEffect { Color = Color.FromRgb(16, 185, 129), BlurRadius = 16, ShadowDepth = 0, Opacity = 0.28 };
            }
            else
            {
                card.Background = new SolidColorBrush(Color.FromArgb(16, 255, 255, 255));
                card.BorderBrush = new SolidColorBrush(Color.FromArgb(42, 255, 255, 255));
                card.Effect = null;
            }
        }

        private FrameworkElement BuildProgressPage()
        {
            Border card = CreateGlassSurfaceCard(new Thickness(26, 26, 26, 26));
            StackPanel sp = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            card.Child = sp;

            sp.Children.Add(new TextBlock
            {
                Text = "DEPLOYING CRYSTAL ARCHIVE",
                Foreground = new SolidColorBrush(Color.FromRgb(110, 231, 183)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 11,
                FontWeight = FontWeights.Bold,
                Margin = new Thickness(0, 0, 0, 4)
            });
            sp.Children.Add(new TextBlock
            {
                Text = "Installing ZT47-8085-Sim",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 22,
                FontWeight = FontWeights.Bold
            });

            Grid statsRow = new Grid { Margin = new Thickness(0, 24, 0, 10) };
            _txtPctLarge = new TextBlock
            {
                Text = "0%",
                Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 34,
                FontWeight = FontWeights.Bold,
                VerticalAlignment = VerticalAlignment.Bottom
            };
            _txtFileCounter = new TextBlock
            {
                Text = "Preparing archive...",
                Foreground = new SolidColorBrush(Color.FromArgb(185, 209, 250, 229)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 12,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Bottom,
                Margin = new Thickness(0, 0, 0, 6)
            };
            statsRow.Children.Add(_txtPctLarge);
            statsRow.Children.Add(_txtFileCounter);
            sp.Children.Add(statsRow);

            // Liquid-Emerald Glass Progress Bar with Animated Shimmer Streak
            _progTrackGrid = new Grid { Height = 16, ClipToBounds = true };
            Border track = new Border
            {
                CornerRadius = new CornerRadius(8),
                Background = new SolidColorBrush(Color.FromArgb(30, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(48, 255, 255, 255)),
                BorderThickness = new Thickness(1)
            };
            _progTrackGrid.Children.Add(track);

            _progFillBar = new Border
            {
                CornerRadius = new CornerRadius(8),
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 0,
                ClipToBounds = true,
                Effect = new DropShadowEffect { Color = Color.FromRgb(52, 211, 153), BlurRadius = 14, ShadowDepth = 0, Opacity = 0.55 }
            };
            LinearGradientBrush progGrad = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0) };
            progGrad.GradientStops.Add(new GradientStop(Color.FromRgb(5, 150, 105), 0.0));
            progGrad.GradientStops.Add(new GradientStop(Color.FromRgb(16, 185, 129), 0.5));
            progGrad.GradientStops.Add(new GradientStop(Color.FromRgb(110, 231, 183), 1.0));
            _progFillBar.Background = progGrad;

            // Animated glass specular shimmer gliding across the progress fill
            Rectangle shimmer = new Rectangle
            {
                Width = 110,
                Height = 20,
                HorizontalAlignment = HorizontalAlignment.Left
            };
            LinearGradientBrush shimBrush = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0) };
            shimBrush.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.0));
            shimBrush.GradientStops.Add(new GradientStop(Color.FromArgb(120, 255, 255, 255), 0.5));
            shimBrush.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 1.0));
            shimmer.Fill = shimBrush;
            _shimmerShift = new TranslateTransform(-120, 0);
            shimmer.RenderTransform = _shimmerShift;
            _progFillBar.Child = shimmer;

            DoubleAnimation shimAnim = new DoubleAnimation(-120, 520, TimeSpan.FromSeconds(1.5))
            {
                RepeatBehavior = RepeatBehavior.Forever
            };
            _shimmerShift.BeginAnimation(TranslateTransform.XProperty, shimAnim);

            _progTrackGrid.Children.Add(_progFillBar);
            sp.Children.Add(_progTrackGrid);

            // Frosted live console pill
            Border consolePill = new Border
            {
                CornerRadius = new CornerRadius(10),
                Background = new SolidColorBrush(Color.FromArgb(135, 3, 10, 6)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(40, 110, 231, 183)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(12, 9, 12, 9),
                Margin = new Thickness(0, 16, 0, 0)
            };
            _txtCurrentFile = new TextBlock
            {
                Text = "Initializing setup engine...",
                Foreground = new SolidColorBrush(Color.FromArgb(215, 167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.2,
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            consolePill.Child = _txtCurrentFile;
            sp.Children.Add(consolePill);

            return card;
        }

        private static readonly string[][] TourData = new string[][]
        {
            new string[] {
                "01 Themes",
                "View → Theme  •  25 Built-In Themes + Settings",
                "ZT47 Emerald, Top 10 Famous Themes & Settings Catalog",
                "Quick-switch ZT47, Light, Dark, and the Top 10 Famous Themes from View → Theme, or browse all 25 built-in themes in Settings.",
                "zt47 / one-dark-pro / dracula",
                "25 Live Themes",
                "MVI A, [5Ah ; Theme-Synced Selection]   ← Active Trace Line",
                "View → Theme includes ZT47, Light, Dark, One Dark Pro, Dracula, Tokyo Night, Catppuccin, GitHub, Gruvbox, Nord, Monokai Pro, Solarized, and Night Owl.",
                "Open All Themes in Settings… to search and live-preview all 25 themes (Core, Top 10 Famous, and 10 Studio presets).",
                "Selected theme syncs the native Windows titlebar and saves to %LOCALAPPDATA%\\az47-8085-sim\\preferences.ini."
            },
            new string[] {
                "02 Zoom",
                "Editor  •  Ctrl + Scroll / Ctrl + Plus / Minus",
                "Typography & Smooth Mouse-Wheel Zoom",
                "Scale assembly code effortlessly from compact 6 pt overview up to 72 pt presentation size.",
                "preferences.ini → [Editor]",
                "Range: 6 pt – 72 pt",
                "LXI H, 4200h    [Ctrl + Mouse Wheel ↑/↓]  [Ctrl + +]  [Ctrl + -]",
                "Hold Ctrl and scroll your mouse wheel or trackpad anywhere over the code editor.",
                "Font family, style, and point size persist automatically across restarts.",
                "Diagnostic error and warning markers appear inline in the editor gutter."
            },
            new string[] {
                "03 Keybinds",
                "Settings → Keybindings",
                "Customizable Keyboard Shortcuts Studio",
                "Remap any simulator or debugger action to your own shortcut chords with instant conflict-free persistence.",
                "Keybindings Studio",
                "1-Click Reset",
                "[Ctrl + X] Run   •   [Ctrl + D] Debug Pause   •   [Ctrl + R] Reset All",
                "Ctrl+X assembles and executes immediately without cutting editor text.",
                "Ctrl+D enters live debug mode paused cleanly at your program's first instruction.",
                "Ctrl+R stops execution and resets all 8085 registers, flags, and state."
            },
            new string[] {
                "04 Listing",
                "Assembler → Assemble / Show Listing",
                "Load Origin & Hardware Hex Opcode Listing",
                "Relocate program origin and generate address-by-address hexadecimal machine code for real 8085 trainer boards.",
                "Origin: 4200h",
                "Two-Pass Assembler",
                "4200: 3E 5A (MVI A,5Ah)   •   4202: 32 50 42 (STA 4250h)   •   4205: 76 (HLT)",
                "Set 'Load me at' (e.g., 4200h) in the top bar before assembling.",
                "Save-time assembly validation checks syntax without disrupting active debug sessions.",
                "Open Assembler → Show Listing to view, copy, or print full machine opcodes."
            },
            new string[] {
                "05 Debug",
                "Debug Toolbar & Right CPU Inspector",
                "Live Register Cards, Flags & Bus Trace",
                "Step instruction-by-instruction and watch modified registers, flags, and disassembly update in real time.",
                "CPU State: DEBUG PAUSED",
                "Sliced Execution",
                "PC: 4202h  |  SP: FFFFh  |  [A: 5Ah (Changed)]  |  Flags: S=0 Z=0 AC=0 P=1 CY=0",
                "Click any line in the left gutter to toggle execution breakpoints.",
                "Registers and flags mutated by the last instruction highlight in dark green.",
                "Bounded execution slices keep the UI responsive even during infinite loops."
            },
            new string[] {
                "06 Memory",
                "Memory / I/O / Stack / Keypad Tabs",
                "Bulk Memory Writer, 256 I/O Ports & Labs",
                "Inject multi-format test payloads into 64 KB RAM, probe I/O ports live, and practice with 10 built-in .asm examples.",
                "Write Data to Memory",
                "0000h – FFFFh",
                "Formats: [Hex Bytes: 2A FF 10]  •  [Decimal: 42, 255]  •  [UTF-8 Text]",
                "Use 'Write Data' in the Memory tab with automatic 16-bit FFFFh bounds checking.",
                "Edit I/O ports (00h–FFh), inspect Stack frames, or insert opcodes via the Keypad tab.",
                "File → Examples opens read-safe editable copies (N-Queens, Sorting, Binary Search, BCD)."
            }
        };

        private FrameworkElement BuildAppOptionsTourPage()
        {
            Border card = CreateGlassSurfaceCard(new Thickness(20, 15, 20, 15));
            Grid g = new Grid();
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            g.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            g.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            card.Child = g;

            // Header row
            Grid hdr = new Grid { Margin = new Thickness(0, 0, 0, 8) };
            StackPanel hdrLeft = new StackPanel();
            hdrLeft.Children.Add(new TextBlock
            {
                Text = "✦ INTERACTIVE WORKBENCH & OPTIONS TOUR",
                Foreground = new SolidColorBrush(Color.FromRgb(110, 231, 183)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 10.5,
                FontWeight = FontWeights.Bold
            });
            hdrLeft.Children.Add(new TextBlock
            {
                Text = "Explore ZT47-8085-Sim Features & Options",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 18.5,
                FontWeight = FontWeights.Bold
            });
            hdr.Children.Add(hdrLeft);

            _tourCounterText = new TextBlock
            {
                Text = "Option 1 of 6",
                Foreground = new SolidColorBrush(Color.FromArgb(190, 167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.2,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Bottom
            };
            hdr.Children.Add(_tourCounterText);
            Grid.SetRow(hdr, 0);
            g.Children.Add(hdr);

            // 6 Interactive Glass Option Tabs in a Single Balanced Row
            System.Windows.Controls.Primitives.UniformGrid tabs = new System.Windows.Controls.Primitives.UniformGrid
            {
                Rows = 1,
                Columns = 6,
                Margin = new Thickness(0, 0, 0, 10)
            };
            for (int i = 0; i < 6; i++)
            {
                int captured = i;
                Border pill = new Border
                {
                    CornerRadius = new CornerRadius(9),
                    Padding = new Thickness(6, 6, 6, 6),
                    Margin = new Thickness(i == 0 ? 0 : 3, 0, i == 5 ? 0 : 3, 0),
                    BorderThickness = new Thickness(1),
                    Cursor = Cursors.Hand
                };
                TextBlock pt = new TextBlock
                {
                    Text = TourData[i][0],
                    FontFamily = new FontFamily("Segoe UI"),
                    FontSize = 11.0,
                    FontWeight = FontWeights.SemiBold,
                    HorizontalAlignment = HorizontalAlignment.Center
                };
                pill.Child = pt;
                pill.MouseLeftButtonUp += delegate { SelectTourStop(captured, true); };
                _tourTabPills[i] = pill;
                _tourTabTexts[i] = pt;
                tabs.Children.Add(pill);
            }
            Grid.SetRow(tabs, 1);
            g.Children.Add(tabs);

            // Glowing Tour Progress Rail
            _tourProgTrack = new Grid { Height = 4, Margin = new Thickness(0, 0, 0, 10), ClipToBounds = true };
            _tourProgTrack.Children.Add(new Border
            {
                CornerRadius = new CornerRadius(2),
                Background = new SolidColorBrush(Color.FromArgb(28, 255, 255, 255))
            });
            _tourProgFill = new Border
            {
                CornerRadius = new CornerRadius(2),
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 90,
                Background = new LinearGradientBrush(Color.FromRgb(16, 185, 129), Color.FromRgb(167, 243, 208), new Point(0, 0), new Point(1, 0))
            };
            _tourProgTrack.Children.Add(_tourProgFill);
            Grid.SetRow(_tourProgTrack, 2);
            g.Children.Add(_tourProgTrack);

            // Inner Frosted Glass Showcase Card
            _tourStageCard = new Border
            {
                CornerRadius = new CornerRadius(14),
                Padding = new Thickness(16, 13, 16, 13),
                BorderThickness = new Thickness(1),
                BorderBrush = new SolidColorBrush(Color.FromArgb(65, 110, 231, 183))
            };
            LinearGradientBrush innerBg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            innerBg.GradientStops.Add(new GradientStop(Color.FromArgb(145, 4, 15, 9), 0.0));
            innerBg.GradientStops.Add(new GradientStop(Color.FromArgb(170, 9, 32, 20), 1.0));
            _tourStageCard.Background = innerBg;

            StackPanel stageStack = new StackPanel();
            _tourStageCard.Child = stageStack;

            Border menuPill = new Border
            {
                CornerRadius = new CornerRadius(7),
                Background = new SolidColorBrush(Color.FromArgb(48, 22, 91, 55)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(95, 110, 231, 183)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(9, 2.5, 9, 2.5),
                HorizontalAlignment = HorizontalAlignment.Left
            };
            _tourMenuBadgeText = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 10.8,
                FontWeight = FontWeights.SemiBold
            };
            menuPill.Child = _tourMenuBadgeText;
            stageStack.Children.Add(menuPill);

            _tourHeadlineText = new TextBlock
            {
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 15.5,
                FontWeight = FontWeights.Bold,
                Margin = new Thickness(0, 7, 0, 3)
            };
            stageStack.Children.Add(_tourHeadlineText);

            _tourDescText = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromArgb(200, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 11.6,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 10)
            };
            stageStack.Children.Add(_tourDescText);

            // Live Dark-Glass Visual Mockup Strip
            Border mockBox = new Border
            {
                CornerRadius = new CornerRadius(10),
                Background = new SolidColorBrush(Color.FromArgb(175, 2, 8, 5)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(65, 52, 211, 153)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(12, 8, 12, 8),
                Margin = new Thickness(0, 0, 0, 10)
            };
            StackPanel mockStack = new StackPanel();
            Grid mockTop = new Grid { Margin = new Thickness(0, 0, 0, 4) };
            _tourMockHeaderLeft = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromArgb(150, 167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 10.2
            };
            _tourMockHeaderRight = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromRgb(74, 222, 128)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 10.2,
                HorizontalAlignment = HorizontalAlignment.Right
            };
            mockTop.Children.Add(_tourMockHeaderLeft);
            mockTop.Children.Add(_tourMockHeaderRight);
            mockStack.Children.Add(mockTop);

            Border hlStrip = new Border
            {
                CornerRadius = new CornerRadius(6),
                Background = new SolidColorBrush(Color.FromArgb(95, 22, 91, 55)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(120, 74, 222, 128)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(9, 5, 9, 5)
            };
            _tourMockCodeLine = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromRgb(236, 253, 245)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.0,
                FontWeight = FontWeights.SemiBold,
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            hlStrip.Child = _tourMockCodeLine;
            mockStack.Children.Add(hlStrip);
            mockBox.Child = mockStack;
            stageStack.Children.Add(mockBox);

            // 3 Actionable Glass Bullet Callouts
            _tourBullet1 = CreateTourBulletRow(stageStack);
            _tourBullet2 = CreateTourBulletRow(stageStack);
            _tourBullet3 = CreateTourBulletRow(stageStack);

            Grid.SetRow(_tourStageCard, 3);
            g.Children.Add(_tourStageCard);

            SelectTourStop(0, false);
            return card;
        }

        private static TextBlock CreateTourBulletRow(StackPanel parent)
        {
            Border row = new Border
            {
                CornerRadius = new CornerRadius(8),
                Background = new SolidColorBrush(Color.FromArgb(18, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(28, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(10, 5, 10, 5),
                Margin = new Thickness(0, 0, 0, 5)
            };
            TextBlock tb = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromArgb(230, 236, 253, 245)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 11.2,
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            row.Child = tb;
            parent.Children.Add(row);
            return tb;
        }

        private void SelectTourStop(int idx, bool animate)
        {
            if (idx < 0) idx = 0;
            if (idx >= TourData.Length) idx = TourData.Length - 1;
            _tourIndex = idx;

            string[] d = TourData[idx];
            _tourCounterText.Text = string.Format("Option {0} of {1}  (←/→)", idx + 1, TourData.Length);
            _tourMenuBadgeText.Text = d[1];
            _tourHeadlineText.Text = d[2];
            _tourDescText.Text = d[3];
            _tourMockHeaderLeft.Text = d[4];
            _tourMockHeaderRight.Text = d[5];
            _tourMockCodeLine.Text = d[6];
            _tourBullet1.Text = "✦  " + d[7];
            _tourBullet2.Text = "✦  " + d[8];
            _tourBullet3.Text = "✦  " + d[9];

            for (int i = 0; i < 6; i++)
            {
                if (i == idx)
                {
                    LinearGradientBrush abg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
                    abg.GradientStops.Add(new GradientStop(Color.FromRgb(22, 91, 55), 0.0));
                    abg.GradientStops.Add(new GradientStop(Color.FromRgb(16, 185, 129), 1.0));
                    _tourTabPills[i].Background = abg;
                    _tourTabPills[i].BorderBrush = new SolidColorBrush(Color.FromRgb(167, 243, 208));
                    _tourTabTexts[i].Foreground = Brushes.White;
                }
                else
                {
                    _tourTabPills[i].Background = new SolidColorBrush(Color.FromArgb(18, 255, 255, 255));
                    _tourTabPills[i].BorderBrush = new SolidColorBrush(Color.FromArgb(40, 255, 255, 255));
                    _tourTabTexts[i].Foreground = new SolidColorBrush(Color.FromArgb(180, 209, 250, 229));
                }
            }

            double trackW = (_tourProgTrack != null && _tourProgTrack.ActualWidth > 0) ? _tourProgTrack.ActualWidth : 540.0;
            _tourProgFill.Width = Math.Max(30.0, (trackW * (idx + 1)) / TourData.Length);

            if (animate && _tourStageCard != null)
            {
                TranslateTransform tr = new TranslateTransform(14, 0);
                _tourStageCard.RenderTransform = tr;
                _tourStageCard.Opacity = 0.25;
                CubicEase ease = new CubicEase { EasingMode = EasingMode.EaseOut };
                _tourStageCard.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0.25, 1.0, TimeSpan.FromMilliseconds(190)) { EasingFunction = ease });
                tr.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(14, 0, TimeSpan.FromMilliseconds(190)) { EasingFunction = ease });
            }

            if (_currentStep == 3)
                UpdateNavigationVisuals();
        }

        private FrameworkElement BuildFinishPage()
        {
            Border card = CreateGlassSurfaceCard(new Thickness(24, 22, 24, 22));
            StackPanel sp = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            card.Child = sp;

            // Glowing Emerald Glass Success Medallion
            Border badge = new Border
            {
                Width = 64,
                Height = 64,
                CornerRadius = new CornerRadius(32),
                HorizontalAlignment = HorizontalAlignment.Left,
                Margin = new Thickness(0, 0, 0, 14),
                BorderThickness = new Thickness(1.5),
                BorderBrush = new SolidColorBrush(Color.FromRgb(110, 231, 183)),
                Effect = new DropShadowEffect { Color = Color.FromRgb(16, 185, 129), BlurRadius = 24, ShadowDepth = 0, Opacity = 0.55 }
            };
            LinearGradientBrush badgeBg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            badgeBg.GradientStops.Add(new GradientStop(Color.FromArgb(95, 52, 211, 153), 0.0));
            badgeBg.GradientStops.Add(new GradientStop(Color.FromArgb(45, 16, 185, 129), 1.0));
            badge.Background = badgeBg;
            badge.Child = new TextBlock
            {
                Text = "✓",
                Foreground = Brushes.White,
                FontSize = 28,
                FontWeight = FontWeights.Bold,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center
            };
            sp.Children.Add(badge);

            sp.Children.Add(new TextBlock
            {
                Text = "ZT47-8085-Sim is Ready!",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 23,
                FontWeight = FontWeights.Bold
            });
            sp.Children.Add(new TextBlock
            {
                Text = "All pure-Rust simulator binaries, 25 themes, 8085 example programs, and offline documentation have been installed.",
                Foreground = new SolidColorBrush(Color.FromArgb(190, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 4, 0, 14)
            });

            Border summaryCard = new Border
            {
                CornerRadius = new CornerRadius(10),
                Background = new SolidColorBrush(Color.FromArgb(135, 3, 10, 6)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(42, 110, 231, 183)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(13, 9, 13, 9),
                Margin = new Thickness(0, 0, 0, 16)
            };
            _txtInstalledPathSummary = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.5,
                TextTrimming = TextTrimming.CharacterEllipsis
            };
            summaryCard.Child = _txtInstalledPathSummary;
            sp.Children.Add(summaryCard);

            _tglLaunchNow = new GlassToggleCard(
                "Launch ZT47-8085-Sim Workbench",
                "Start the Intel 8085 simulator, assembler, and live debugger",
                true,
                false);
            _tglLaunchNow.Margin = new Thickness(0, 0, 0, 10);
            _tglLaunchNow.CheckedChanged += delegate { UpdateNavigationVisuals(); };
            sp.Children.Add(_tglLaunchNow);

            _tglOpenGuide = new GlassToggleCard(
                "Open HTML User Guide & Full Options Tour",
                "Launch the interactive documentation, guidelines, tips & tricks in your browser",
                false,
                false);
            _tglOpenGuide.CheckedChanged += delegate { UpdateNavigationVisuals(); };
            sp.Children.Add(_tglOpenGuide);

            return card;
        }

        private Grid BuildGlassModalOverlay()
        {
            Grid overlay = new Grid
            {
                Background = new SolidColorBrush(Color.FromArgb(165, 2, 8, 5)),
                Visibility = Visibility.Collapsed
            };

            Border modalCard = new Border
            {
                Width = 430,
                VerticalAlignment = VerticalAlignment.Center,
                HorizontalAlignment = HorizontalAlignment.Center,
                CornerRadius = new CornerRadius(18),
                Padding = new Thickness(24, 20, 24, 20),
                BorderThickness = new Thickness(1.2),
                Effect = new DropShadowEffect { Color = Colors.Black, BlurRadius = 36, ShadowDepth = 8, Opacity = 0.65 }
            };
            LinearGradientBrush mFill = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            mFill.GradientStops.Add(new GradientStop(Color.FromArgb(245, 11, 35, 23), 0.0));
            mFill.GradientStops.Add(new GradientStop(Color.FromArgb(248, 6, 20, 13), 1.0));
            modalCard.Background = mFill;
            modalCard.BorderBrush = new SolidColorBrush(Color.FromArgb(120, 110, 231, 183));

            StackPanel sp = new StackPanel();
            modalCard.Child = sp;

            _modalTitle = new TextBlock
            {
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 17,
                FontWeight = FontWeights.Bold
            };
            sp.Children.Add(_modalTitle);

            _modalBody = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromArgb(215, 209, 250, 229)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.2,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 8, 0, 20)
            };
            sp.Children.Add(_modalBody);

            StackPanel btnRow = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right
            };

            _modalBtnSecondary = CreateActionPill("Cancel", false, out _modalBtnSecondaryText);
            _modalBtnSecondary.Margin = new Thickness(0, 0, 10, 0);
            _modalBtnSecondary.MouseLeftButtonUp += delegate { CloseGlassModal(false); };
            btnRow.Children.Add(_modalBtnSecondary);

            _modalBtnPrimary = CreateActionPill("OK", true, out _modalBtnPrimaryText);
            _modalBtnPrimary.MouseLeftButtonUp += delegate { CloseGlassModal(true); };
            btnRow.Children.Add(_modalBtnPrimary);

            sp.Children.Add(btnRow);
            overlay.Children.Add(modalCard);
            return overlay;
        }

        private void ShowGlassModal(string title, string message, string primaryLabel, string secondaryLabel, Action<bool> callback)
        {
            _modalTitle.Text = title;
            _modalBody.Text = message;
            _modalBtnPrimaryText.Text = primaryLabel;
            if (string.IsNullOrEmpty(secondaryLabel))
            {
                _modalBtnSecondary.Visibility = Visibility.Collapsed;
            }
            else
            {
                _modalBtnSecondaryText.Text = secondaryLabel;
                _modalBtnSecondary.Visibility = Visibility.Visible;
            }
            _modalCallback = callback;
            _modalOverlay.Opacity = 0;
            _modalOverlay.Visibility = Visibility.Visible;
            DoubleAnimation fade = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(140));
            _modalOverlay.BeginAnimation(UIElement.OpacityProperty, fade);
        }

        private void CloseGlassModal(bool confirmed)
        {
            _modalOverlay.Visibility = Visibility.Collapsed;
            Action<bool> cb = _modalCallback;
            _modalCallback = null;
            if (cb != null) cb(confirmed);
        }

        private static Border CreateActionPill(string text, bool primary, out TextBlock label)
        {
            Border b = new Border
            {
                CornerRadius = new CornerRadius(11),
                Padding = new Thickness(22, 10, 22, 10),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            if (primary)
            {
                LinearGradientBrush bg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
                bg.GradientStops.Add(new GradientStop(Color.FromRgb(16, 185, 129), 0.0));
                bg.GradientStops.Add(new GradientStop(Color.FromRgb(13, 138, 86), 1.0));
                b.Background = bg;
                b.BorderBrush = new SolidColorBrush(Color.FromArgb(185, 167, 243, 208));
                b.Effect = new DropShadowEffect { Color = Color.FromRgb(16, 185, 129), BlurRadius = 18, ShadowDepth = 0, Opacity = 0.42 };
            }
            else
            {
                b.Background = new SolidColorBrush(Color.FromArgb(22, 255, 255, 255));
                b.BorderBrush = new SolidColorBrush(Color.FromArgb(55, 255, 255, 255));
            }
            label = new TextBlock
            {
                Text = text,
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.5,
                FontWeight = primary ? FontWeights.Bold : FontWeights.SemiBold,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center
            };
            b.Child = label;
            b.MouseEnter += delegate { if (b.IsEnabled) b.Opacity = 0.88; };
            b.MouseLeave += delegate { if (b.IsEnabled) b.Opacity = 1.0; };
            return b;
        }

        private void NavigateToStep(int step, bool animate)
        {
            _currentStep = step;
            FrameworkElement[] pages = new FrameworkElement[] { _pageWelcome, _pageLocation, _pageProgress, _pageFinish };
            for (int i = 0; i < pages.Length; i++)
            {
                pages[i].Visibility = (i == step) ? Visibility.Visible : Visibility.Collapsed;
            }

            if (step == 3 && _txtInstalledPathSummary != null)
            {
                _txtInstalledPathSummary.Text = "Installed Location: " + _opts.InstallDir;
            }

            if (animate)
            {
                FrameworkElement active = pages[step];
                TranslateTransform slide = new TranslateTransform(20, 0);
                active.RenderTransform = slide;
                active.Opacity = 0;

                CubicEase ease = new CubicEase { EasingMode = EasingMode.EaseOut };
                DoubleAnimation fadeAnim = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(240)) { EasingFunction = ease };
                DoubleAnimation slideAnim = new DoubleAnimation(20, 0, TimeSpan.FromMilliseconds(240)) { EasingFunction = ease };
                active.BeginAnimation(UIElement.OpacityProperty, fadeAnim);
                slide.BeginAnimation(TranslateTransform.XProperty, slideAnim);
            }

            UpdateSidebarStepperVisuals();
            UpdateNavigationVisuals();
        }

        private void UpdateSidebarStepperVisuals()
        {
            for (int i = 0; i < 4; i++)
            {
                if (i < _currentStep)
                {
                    // Completed step
                    _stepRows[i].Background = Brushes.Transparent;
                    _stepRows[i].BorderBrush = Brushes.Transparent;
                    _stepBadges[i].Background = new SolidColorBrush(Color.FromArgb(60, 16, 185, 129));
                    _stepBadges[i].BorderBrush = new SolidColorBrush(Color.FromRgb(52, 211, 153));
                    _stepBadges[i].Effect = null;
                    _stepBadgeTexts[i].Text = "✓";
                    _stepBadgeTexts[i].Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208));
                    _stepTitles[i].Foreground = new SolidColorBrush(Color.FromArgb(220, 209, 250, 229));
                }
                else if (i == _currentStep)
                {
                    // Active glowing glass step
                    _stepRows[i].Background = new SolidColorBrush(Color.FromArgb(30, 16, 185, 129));
                    _stepRows[i].BorderBrush = new SolidColorBrush(Color.FromArgb(90, 52, 211, 153));
                    _stepBadges[i].Background = new SolidColorBrush(Color.FromRgb(16, 185, 129));
                    _stepBadges[i].BorderBrush = new SolidColorBrush(Color.FromRgb(167, 243, 208));
                    _stepBadges[i].Effect = new DropShadowEffect { Color = Color.FromRgb(52, 211, 153), BlurRadius = 12, ShadowDepth = 0, Opacity = 0.6 };
                    _stepBadgeTexts[i].Text = (i + 1).ToString();
                    _stepBadgeTexts[i].Foreground = Brushes.White;
                    _stepTitles[i].Foreground = Brushes.White;
                }
                else
                {
                    // Upcoming step
                    _stepRows[i].Background = Brushes.Transparent;
                    _stepRows[i].BorderBrush = Brushes.Transparent;
                    _stepBadges[i].Background = new SolidColorBrush(Color.FromArgb(18, 255, 255, 255));
                    _stepBadges[i].BorderBrush = new SolidColorBrush(Color.FromArgb(42, 255, 255, 255));
                    _stepBadges[i].Effect = null;
                    _stepBadgeTexts[i].Text = (i + 1).ToString();
                    _stepBadgeTexts[i].Foreground = new SolidColorBrush(Color.FromArgb(140, 255, 255, 255));
                    _stepTitles[i].Foreground = new SolidColorBrush(Color.FromArgb(150, 255, 255, 255));
                }
            }
        }

        private void UpdateNavigationVisuals()
        {
            if (_currentStep == 0)
            {
                _btnBack.Visibility = Visibility.Hidden;
                _btnCancel.Visibility = Visibility.Visible;
                _btnCancel.IsEnabled = true;
                _btnCancel.Opacity = 1.0;
                _btnPrimary.Visibility = Visibility.Visible;
                _btnPrimaryText.Text = "Continue →";
                bool ok = _tglAcceptLicense != null && _tglAcceptLicense.IsChecked;
                _btnPrimary.IsEnabled = ok;
                _btnPrimary.Opacity = ok ? 1.0 : 0.42;
            }
            else if (_currentStep == 1)
            {
                _btnBack.Visibility = Visibility.Visible;
                _btnBackText.Text = "← Back";
                _btnCancel.Visibility = Visibility.Visible;
                _btnCancelText.Text = "Cancel";
                _btnCancel.IsEnabled = true;
                _btnCancel.Opacity = 1.0;
                _btnPrimary.Visibility = Visibility.Visible;
                _btnPrimaryText.Text = _opts.ExistingInstallDetected ? "Update Now ⚡" : "Install Now ⚡";
                _btnPrimary.IsEnabled = true;
                _btnPrimary.Opacity = 1.0;
            }
            else if (_currentStep == 2)
            {
                _btnBack.Visibility = Visibility.Hidden;
                _btnPrimary.Visibility = Visibility.Collapsed;
                _btnCancel.Visibility = Visibility.Visible;
                _btnCancelText.Text = "Cancel";
                _btnCancel.IsEnabled = _installing && !_cancelRequested;
                _btnCancel.Opacity = (_installing && !_cancelRequested) ? 1.0 : 0.4;
            }
            else if (_currentStep == 3)
            {
                _btnBack.Visibility = Visibility.Hidden;
                _btnCancel.Visibility = Visibility.Collapsed;
                _btnPrimary.Visibility = Visibility.Visible;
                bool willLaunchAny = (_tglLaunchNow != null && _tglLaunchNow.IsChecked) || (_tglOpenGuide != null && _tglOpenGuide.IsChecked);
                _btnPrimaryText.Text = willLaunchAny ? "Finish & Launch" : "Finish";
                _btnPrimary.IsEnabled = true;
                _btnPrimary.Opacity = 1.0;
            }
        }

        private void RefreshDiskSpaceMeter()
        {
            if (_txtSpaceInfo == null || _txtPath == null) return;
            string reqStr = InstallerEngine.FormatBytes(_opts.RequiredBytes) + " required";

            ulong freeBytes;
            ulong totalBytes;
            string vol;
            if (InstallerEngine.TryQueryDiskSpace(_txtPath.Text, out freeBytes, out totalBytes, out vol))
            {
                double usedRatio = 1.0 - ((double)freeBytes / (double)totalBytes);
                if (usedRatio < 0.0) usedRatio = 0.0;
                if (usedRatio > 1.0) usedRatio = 1.0;
                _spaceMeterFill.Width = Math.Max(6.0, Math.Min(90.0, 90.0 * usedRatio));

                bool enough = freeBytes >= (ulong)_opts.RequiredBytes;
                _spaceMeterFill.Background = enough
                    ? new SolidColorBrush(Color.FromRgb(52, 211, 153))
                    : new SolidColorBrush(Color.FromRgb(248, 113, 113));
                _txtSpaceInfo.Foreground = enough
                    ? new SolidColorBrush(Color.FromArgb(195, 167, 243, 208))
                    : new SolidColorBrush(Color.FromRgb(252, 165, 165));

                string volTag = string.IsNullOrEmpty(vol) ? "" : (" on " + vol);
                _txtSpaceInfo.Text = string.Format(
                    "{0}  •  {1} free of {2}{3}",
                    reqStr,
                    InstallerEngine.FormatBytesU(freeBytes),
                    InstallerEngine.FormatBytesU(totalBytes),
                    volTag);
                return;
            }

            _spaceMeterFill.Width = 0;
            _txtSpaceInfo.Foreground = new SolidColorBrush(Color.FromArgb(180, 253, 224, 71));
            _txtSpaceInfo.Text = reqStr + "  •  Select an existing drive";
        }

        private void OnBrowseFolder()
        {
            using (System.Windows.Forms.FolderBrowserDialog dlg = new System.Windows.Forms.FolderBrowserDialog())
            {
                dlg.Description = "Choose destination folder for ZT47-8085-Sim:";
                dlg.ShowNewFolderButton = true;
                if (!string.IsNullOrEmpty(_txtPath.Text) && Directory.Exists(_txtPath.Text))
                    dlg.SelectedPath = _txtPath.Text;
                if (dlg.ShowDialog() == System.Windows.Forms.DialogResult.OK && !string.IsNullOrEmpty(dlg.SelectedPath))
                {
                    string picked = dlg.SelectedPath;
                    if (!picked.EndsWith("ZT47-8085-Sim", StringComparison.OrdinalIgnoreCase))
                        picked = System.IO.Path.Combine(picked, "ZT47-8085-Sim");
                    _txtPath.Text = picked;
                }
            }
        }

        private void OnBackOrSkipClick()
        {
            if (_currentStep == 1)
                NavigateToStep(0, true);
        }

        private void OnWindowPreviewKeyDown(object sender, KeyEventArgs e)
        {
            if (_modalOverlay != null && _modalOverlay.Visibility == Visibility.Visible)
            {
                if (e.Key == Key.Escape) { CloseGlassModal(false); e.Handled = true; }
                else if (e.Key == Key.Enter) { CloseGlassModal(true); e.Handled = true; }
                return;
            }

            if (e.Key == Key.Escape && _currentStep < 3)
            {
                RequestCancelOrClose();
                e.Handled = true;
            }
            else if (e.Key == Key.Enter && !(_txtPath != null && _txtPath.IsKeyboardFocused))
            {
                if (_btnPrimary != null && _btnPrimary.Visibility == Visibility.Visible && _btnPrimary.IsEnabled)
                {
                    OnPrimaryActionClick();
                    e.Handled = true;
                }
            }
        }

        private void OnPrimaryActionClick()
        {
            if (!_btnPrimary.IsEnabled) return;

            if (_currentStep == 0)
            {
                NavigateToStep(1, true);
                return;
            }

            if (_currentStep == 1)
            {
                ValidateAndStartInstall();
                return;
            }

            if (_currentStep == 3)
            {
                if (_tglOpenGuide != null && _tglOpenGuide.IsChecked)
                {
                    string guide = System.IO.Path.Combine(_opts.InstallDir, @"share\doc\gnusim8085\help\userguide.htm");
                    if (File.Exists(guide))
                    {
                        try { Process.Start(new ProcessStartInfo(guide) { UseShellExecute = true }); } catch { }
                    }
                }
                if (_tglLaunchNow != null && _tglLaunchNow.IsChecked)
                {
                    string appExe = System.IO.Path.Combine(_opts.InstallDir, @"bin\ZT47-Simulator.exe");
                    if (!File.Exists(appExe))
                        appExe = System.IO.Path.Combine(_opts.InstallDir, @"bin\ZT47-8085-Sim.exe");
                    if (File.Exists(appExe))
                    {
                        try
                        {
                            ProcessStartInfo psi = new ProcessStartInfo(appExe);
                            psi.WorkingDirectory = _opts.InstallDir;
                            psi.UseShellExecute = true;
                            Process.Start(psi);
                        }
                        catch { }
                    }
                }
                Close();
            }
        }

        private void ValidateAndStartInstall()
        {
            string rawDir = _txtPath.Text.Trim();
            string fullDir;
            try
            {
                if (string.IsNullOrEmpty(rawDir)) throw new ArgumentException();
                fullDir = System.IO.Path.GetFullPath(rawDir);
                if (!System.IO.Path.IsPathRooted(fullDir)) throw new ArgumentException();
            }
            catch
            {
                ShowGlassModal("Invalid Folder Path", "Please enter a valid full destination folder path.", "OK", null, null);
                return;
            }

            if (fullDir.Length > 155)
            {
                ShowGlassModal("Folder Path Too Long", "Please choose a shorter destination folder path (155 characters or fewer) so nested GTK3 assets fit within Windows MAX_PATH.", "OK", null, null);
                return;
            }

            ulong freeBytesCheck;
            ulong totalBytesCheck;
            string volCheck;
            if (!InstallerEngine.TryQueryDiskSpace(fullDir, out freeBytesCheck, out totalBytesCheck, out volCheck))
            {
                ShowGlassModal("Drive Not Accessible", "The selected destination drive does not exist or is not ready.", "OK", null, null);
                return;
            }
            if (freeBytesCheck < (ulong)_opts.RequiredBytes)
            {
                ShowGlassModal(
                    "Insufficient Disk Space",
                    string.Format("Drive {0} has {1} free, but {2} is required.",
                        volCheck,
                        InstallerEngine.FormatBytesU(freeBytesCheck),
                        InstallerEngine.FormatBytes(_opts.RequiredBytes)),
                    "OK", null, null);
                return;
            }

            _opts.InstallDir = fullDir;
            _opts.AllUsers = _isAllUsersSelected;
            _opts.CreateStartMenu = _tglStartMenu.IsChecked;
            _opts.CreateDesktop = _tglDesktop.IsChecked;
            _opts.AssociateAsm = _tglAssoc.IsChecked;
            _opts.AddToPath = _tglPath.IsChecked;

            List<Process> running = InstallerEngine.FindRunningInstances(_opts.InstallDir);
            if (running.Count > 0)
            {
                ShowGlassModal(
                    "Simulator Currently Running",
                    "ZT47-8085-Sim is currently open in the target folder. Close it and click Retry to continue.",
                    "Retry",
                    "Cancel",
                    delegate(bool retry) { if (retry) ValidateAndStartInstall(); });
                return;
            }

            bool needsElevation = (_opts.AllUsers || !InstallerEngine.CanWriteDirectory(_opts.InstallDir)) && !InstallerEngine.IsAdministrator();
            if (needsElevation)
            {
                StringBuilder argSb = new StringBuilder();
                argSb.Append("--elevated-install");
                argSb.Append(" \"/DIR=" + _opts.InstallDir + "\"");
                argSb.Append(_opts.AllUsers ? " /ALLUSERS" : " /CURRENTUSER");
                if (!_opts.CreateStartMenu) argSb.Append(" /NOSTARTMENU");
                if (!_opts.CreateDesktop) argSb.Append(" /NODESKTOP");
                if (_opts.AssociateAsm) argSb.Append(" /ASSOC");
                if (_opts.AddToPath) argSb.Append(" /ADDPATH");

                try
                {
                    ProcessStartInfo psi = new ProcessStartInfo(_exePath, argSb.ToString());
                    psi.Verb = "runas";
                    psi.UseShellExecute = true;
                    Process.Start(psi);
                    Close();
                    return;
                }
                catch
                {
                    ShowGlassModal(
                        "Administrator Elevation Declined",
                        "All-Users installation in Program Files requires Administrator rights. Switch to 'Current User' to install without admin approval.",
                        "OK",
                        null,
                        null);
                    return;
                }
            }

            NavigateToStep(2, true);
            BeginInstallWorker();
        }

        private void BeginInstallWorker()
        {
            _installing = true;
            _cancelRequested = false;
            UpdateNavigationVisuals();

            Thread worker = new Thread(delegate()
            {
                Exception err = null;
                try
                {
                    InstallerEngine.Install(
                        _opts,
                        delegate { return _cancelRequested; },
                        delegate(int pct, int doneFiles, int totalFiles, string currentItem)
                        {
                            Dispatcher.BeginInvoke((Action)delegate
                            {
                                double trackW = _progTrackGrid.ActualWidth > 0 ? _progTrackGrid.ActualWidth : 490.0;
                                _progFillBar.Width = Math.Max(0, Math.Min(trackW, (trackW * pct) / 100.0));
                                _txtPctLarge.Text = pct + "%";
                                _txtFileCounter.Text = string.Format("{0:N0} / {1:N0} files", doneFiles, totalFiles);
                                _txtCurrentFile.Text = "▸ " + currentItem;
                            });
                        });
                }
                catch (Exception ex)
                {
                    err = ex;
                }

                Dispatcher.BeginInvoke((Action)delegate
                {
                    _installing = false;
                    if (err is OperationCanceledException)
                    {
                        NavigateToStep(1, true);
                        ShowGlassModal("Installation Cancelled", "Setup rolled back any partially extracted files.", "OK", null, null);
                    }
                    else if (err != null)
                    {
                        NavigateToStep(1, true);
                        ShowGlassModal("Installation Error", err.Message, "OK", null, null);
                    }
                    else
                    {
                        NavigateToStep(3, true);
                    }
                });
            });
            worker.IsBackground = true;
            worker.Start();
        }

        private void RequestCancelOrClose()
        {
            if (_installing)
            {
                ShowGlassModal(
                    "Cancel Installation?",
                    "Stop extracting files and roll back the partial installation?",
                    "Yes, Cancel",
                    "Continue Installing",
                    delegate(bool yes)
                    {
                        if (yes)
                        {
                            _cancelRequested = true;
                            _txtCurrentFile.Text = "▸ Cancelling and rolling back files...";
                            UpdateNavigationVisuals();
                        }
                    });
                return;
            }
            Close();
        }

        protected override void OnClosing(System.ComponentModel.CancelEventArgs e)
        {
            if (_installing)
            {
                e.Cancel = true;
                RequestCancelOrClose();
                return;
            }
            base.OnClosing(e);
        }
    }

    internal static class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            string exePath = Assembly.GetExecutingAssembly().Location;
            InstallOptions opts = new InstallOptions();
            InstallerEngine.LoadPayloadMetadata(opts);
            opts.InstallDir = InstallOptions.DefaultUserDir();
            InstallerEngine.DetectExistingInstall(opts);
            bool explicitDir = false;
            bool showHelp = false;

            if (args != null)
            {
                for (int i = 0; i < args.Length; i++)
                {
                    string a = args[i];
                    if (string.Equals(a, "/?", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(a, "/HELP", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(a, "--help", StringComparison.OrdinalIgnoreCase))
                    {
                        showHelp = true;
                    }
                    else if (string.Equals(a, "/S", StringComparison.OrdinalIgnoreCase) ||
                             string.Equals(a, "/SILENT", StringComparison.OrdinalIgnoreCase) ||
                             string.Equals(a, "/VERYSILENT", StringComparison.OrdinalIgnoreCase) ||
                             string.Equals(a, "/QUIET", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.Silent = true;
                    }
                    else if (string.Equals(a, "/ALLUSERS", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.AllUsers = true;
                        if (!explicitDir) opts.InstallDir = InstallOptions.DefaultAllUsersDir();
                    }
                    else if (string.Equals(a, "/CURRENTUSER", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.AllUsers = false;
                        if (!explicitDir) opts.InstallDir = InstallOptions.DefaultUserDir();
                    }
                    else if (string.Equals(a, "/NOSTARTMENU", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.CreateStartMenu = false;
                    }
                    else if (string.Equals(a, "/NODESKTOP", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.CreateDesktop = false;
                    }
                    else if (string.Equals(a, "/ASSOC", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.AssociateAsm = true;
                    }
                    else if (string.Equals(a, "/ADDPATH", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.AddToPath = true;
                    }
                    else if (string.Equals(a, "/FORCECLOSE", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.ForceClose = true;
                    }
                    else if (string.Equals(a, "/NOREGISTRY", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.NoRegistry = true;
                    }
                    else if (string.Equals(a, "--elevated-install", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.AutoStartElevated = true;
                    }
                    else if (a.StartsWith("/DIR=", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.InstallDir = a.Substring(5).Trim('"');
                        explicitDir = true;
                    }
                    else if (a.StartsWith("/D=", StringComparison.OrdinalIgnoreCase))
                    {
                        opts.InstallDir = a.Substring(3).Trim('"');
                        explicitDir = true;
                    }
                }
            }

            if (showHelp)
            {
                MessageBox.Show(
                    "ZT47-8085-Sim Glass Setup (v1.5.0)\n\n" +
                    "CLI Switches:\n" +
                    "  /S, /SILENT, /QUIET   Unattended silent installation\n" +
                    "  /DIR=\"<path>\"         Custom destination folder\n" +
                    "  /CURRENTUSER          Install for current user (default)\n" +
                    "  /ALLUSERS             Install for all users (requires admin)\n" +
                    "  /NOSTARTMENU          Skip Start Menu shortcuts\n" +
                    "  /NODESKTOP            Skip Desktop shortcut\n" +
                    "  /ASSOC                Register .asm file association\n" +
                    "  /ADDPATH              Add ZT47-8085-Sim\\bin to PATH\n" +
                    "  /FORCECLOSE           Close running ZT47-8085-Sim instances",
                    "ZT47-8085-Sim Setup Options",
                    MessageBoxButton.OK,
                    MessageBoxImage.Information);
                return 0;
            }

            if (opts.Silent)
            {
                try
                {
                    InstallerEngine.Install(opts, null, null);
                    return 0;
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("ZT47-8085-Sim silent installation failed: " + ex.Message);
                    return 1;
                }
            }

            try { NativeMethods.SetCurrentProcessExplicitAppUserModelID("ZT47.Simulator.Setup.v3"); } catch { }
            Application app = new Application();
            app.Run(new GlassSetupWindow(opts, exePath));
            return 0;
        }
    }
}
