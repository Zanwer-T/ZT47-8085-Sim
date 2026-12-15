// SPDX-License-Identifier: GPL-2.0-or-later
// ZT47-8085-Sim Modern Glassy WPF + DWM Acrylic Uninstaller (GUI + Silent CLI)

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Shell;
using Microsoft.Win32;

[assembly: AssemblyTitle("ZT47-8085-Sim Uninstaller")]
[assembly: AssemblyDescription("Uninstaller for ZT47-8085-Sim Intel 8085 Microprocessor Simulator")]
[assembly: AssemblyCompany("ZT47 / GNUSim8085 Contributors")]
[assembly: AssemblyProduct("ZT47-8085-Sim")]
[assembly: AssemblyCopyright("Copyright (C) 2003-2026 GNUSim8085 & ZT47 Contributors (GPL-2.0+)")]
[assembly: AssemblyVersion("1.5.0.0")]
[assembly: AssemblyFileVersion("1.5.0.0")]

namespace ZT47Uninstaller
{
    internal static class NativeMethods
    {
        [StructLayout(LayoutKind.Sequential)]
        public struct MARGINS
        {
            public int cxLeftWidth;
            public int cxRightWidth;
            public int cyTopHeight;
            public int cyBottomHeight;
        }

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

        [StructLayout(LayoutKind.Sequential, Pack = 4)]
        public struct PROPERTYKEY { public Guid fmtid; public uint pid; }

        [StructLayout(LayoutKind.Explicit, Size = 24)]
        public struct PROPVARIANT { [FieldOffset(0)] public ushort vt; [FieldOffset(8)] public IntPtr pszVal; }

        [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        public interface IPropertyStore
        {
            int GetCount(out uint cProps);
            int GetAt(uint iProp, out PROPERTYKEY pkey);
            int GetValue(ref PROPERTYKEY key, out PROPVARIANT pv);
            int SetValue(ref PROPERTYKEY key, ref PROPVARIANT propvar);
            int Commit();
        }

        public static void BindTaskbarIconForWindow(IntPtr hwnd)
        {
            try
            {
                string tempIco = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "zt47-uninst-icon-v3.ico");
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
                    PROPVARIANT vId = new PROPVARIANT { vt = 31, pszVal = Marshal.StringToCoTaskMemUni("ZT47.Simulator.Uninstall.v3") };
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

        [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
        public static extern IntPtr SendMessageTimeout(
            IntPtr hWnd, uint Msg, IntPtr wParam, string lParam,
            uint fuFlags, uint uTimeout, out IntPtr lpdwResult);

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

                int acrylic = 3; // DWMSBT_TRANSIENTWINDOW (Desktop Acrylic)
                DwmSetWindowAttribute(hwnd, 38, ref acrylic, 4); // DWMWA_SYSTEMBACKDROP_TYPE
                BindTaskbarIconForWindow(hwnd);
            }
            catch { }
        }
    }

    internal sealed class UninstallConfig
    {
        public string InstallDir;
        public bool AllUsers;
        public string StartMenuDir;
        public string DesktopShortcut;
        public bool FileAssoc;
        public bool AddedPath;
        public bool Silent;
        public bool ForceClose;
        public bool NoSelfDelete;
        public List<string> InstalledFiles = new List<string>();
    }

    internal static class UninstallEngine
    {
        public const string UninstallKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\ZT47-8085-Sim";
        public const string ProgId = "ZT47-8085-Sim.asm";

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

        public static BitmapImage LoadEmbeddedLogo()
        {
            try
            {
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream s = asm.GetManifestResourceStream("ZT47.Logo.png"))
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

        public static UninstallConfig LoadManifest(string installDir)
        {
            UninstallConfig cfg = new UninstallConfig();
            cfg.InstallDir = System.IO.Path.GetFullPath(installDir.TrimEnd('\\', '/'));

            string manifestPath = System.IO.Path.Combine(cfg.InstallDir, "install-manifest.ini");
            if (File.Exists(manifestPath))
            {
                bool inFiles = false;
                string[] lines = File.ReadAllLines(manifestPath, Encoding.UTF8);
                for (int i = 0; i < lines.Length; i++)
                {
                    string line = lines[i].Trim();
                    if (line.Length == 0 || line.StartsWith(";"))
                        continue;
                    if (string.Equals(line, "[Files]", StringComparison.OrdinalIgnoreCase))
                    {
                        inFiles = true;
                        continue;
                    }
                    if (line.StartsWith("["))
                    {
                        inFiles = false;
                        continue;
                    }
                    if (inFiles)
                    {
                        cfg.InstalledFiles.Add(line);
                    }
                    else
                    {
                        int eq = line.IndexOf('=');
                        if (eq > 0)
                        {
                            string key = line.Substring(0, eq).Trim();
                            string val = line.Substring(eq + 1).Trim();
                            if (string.Equals(key, "Scope", StringComparison.OrdinalIgnoreCase))
                                cfg.AllUsers = string.Equals(val, "AllUsers", StringComparison.OrdinalIgnoreCase);
                            else if (string.Equals(key, "StartMenuDir", StringComparison.OrdinalIgnoreCase))
                                cfg.StartMenuDir = val;
                            else if (string.Equals(key, "DesktopShortcut", StringComparison.OrdinalIgnoreCase))
                                cfg.DesktopShortcut = val;
                            else if (string.Equals(key, "FileAssoc", StringComparison.OrdinalIgnoreCase))
                                cfg.FileAssoc = string.Equals(val, "1", StringComparison.OrdinalIgnoreCase) || string.Equals(val, "true", StringComparison.OrdinalIgnoreCase);
                            else if (string.Equals(key, "AddedPath", StringComparison.OrdinalIgnoreCase))
                                cfg.AddedPath = string.Equals(val, "1", StringComparison.OrdinalIgnoreCase) || string.Equals(val, "true", StringComparison.OrdinalIgnoreCase);
                        }
                    }
                }
            }
            else
            {
                string pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
                if (!string.IsNullOrEmpty(pf) && cfg.InstallDir.StartsWith(pf, StringComparison.OrdinalIgnoreCase))
                    cfg.AllUsers = true;
            }
            return cfg;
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

        public static void PerformUninstall(UninstallConfig cfg, Action<int, string> progress)
        {
            if (progress != null) progress(5, "Checking running simulator processes...");
            List<Process> running = FindRunningInstances(cfg.InstallDir);
            if (running.Count > 0 && cfg.ForceClose)
            {
                for (int i = 0; i < running.Count; i++)
                {
                    try { running[i].Kill(); running[i].WaitForExit(3000); } catch { }
                }
            }

            if (progress != null) progress(12, "Removing Start Menu & Desktop shortcuts...");
            if (!string.IsNullOrEmpty(cfg.DesktopShortcut) && File.Exists(cfg.DesktopShortcut))
            {
                try { File.Delete(cfg.DesktopShortcut); } catch { }
            }
            if (!string.IsNullOrEmpty(cfg.StartMenuDir) && Directory.Exists(cfg.StartMenuDir))
            {
                try { Directory.Delete(cfg.StartMenuDir, true); } catch { }
            }

            if (progress != null) progress(20, "Cleaning Windows registry entries...");
            RegistryKey rootKey = cfg.AllUsers ? Registry.LocalMachine : Registry.CurrentUser;
            try { rootKey.DeleteSubKeyTree(UninstallKeyPath, false); } catch { }
            try
            {
                using (RegistryKey gpuKey = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\DirectX\UserGpuPreferences", true))
                {
                    if (gpuKey != null)
                        gpuKey.DeleteValue(System.IO.Path.Combine(cfg.InstallDir, @"bin\ZT47-Simulator.exe"), false);
                }
            }
            catch { }

            if (cfg.FileAssoc)
                RemoveFileAssociation(rootKey);
            if (cfg.AddedPath)
                RemoveFromPath(cfg.AllUsers, System.IO.Path.Combine(cfg.InstallDir, "bin"));

            string baseWithSlash = cfg.InstallDir.TrimEnd('\\') + "\\";
            HashSet<string> dirsToClean = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            if (cfg.InstalledFiles.Count > 0)
            {
                int total = cfg.InstalledFiles.Count;
                for (int i = 0; i < total; i++)
                {
                    string rel = cfg.InstalledFiles[i].Replace('/', '\\').TrimStart('\\');
                    if (rel.Length == 0 || rel.Contains(".."))
                        continue;
                    if (string.Equals(rel, "Uninstall.exe", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(rel, "Uninstall-ZT47.exe", StringComparison.OrdinalIgnoreCase))
                        continue;

                    string full = System.IO.Path.GetFullPath(System.IO.Path.Combine(cfg.InstallDir, rel));
                    if (!full.StartsWith(baseWithSlash, StringComparison.OrdinalIgnoreCase))
                        continue;

                    int stepMod = Math.Max(1, total / 25);
                    if (i % stepMod == 0 && progress != null)
                    {
                        int pct = 25 + (int)((i * 67.0) / Math.Max(1, total));
                        progress(pct, "Removing " + rel);
                    }

                    try
                    {
                        if (File.Exists(full))
                        {
                            FileAttributes attr = File.GetAttributes(full);
                            if ((attr & FileAttributes.ReadOnly) != 0)
                                File.SetAttributes(full, attr & ~FileAttributes.ReadOnly);
                            File.Delete(full);
                        }
                    }
                    catch { }

                    string parent = System.IO.Path.GetDirectoryName(full);
                    while (!string.IsNullOrEmpty(parent) &&
                           parent.Length > cfg.InstallDir.Length &&
                           parent.StartsWith(baseWithSlash, StringComparison.OrdinalIgnoreCase))
                    {
                        dirsToClean.Add(parent);
                        parent = System.IO.Path.GetDirectoryName(parent);
                    }
                }
            }

            string manifestPath = System.IO.Path.Combine(cfg.InstallDir, "install-manifest.ini");
            try { if (File.Exists(manifestPath)) File.Delete(manifestPath); } catch { }
            string jsonManifestPath = System.IO.Path.Combine(cfg.InstallDir, "install-manifest.json");
            try { if (File.Exists(jsonManifestPath)) File.Delete(jsonManifestPath); } catch { }
            string legacyIco = System.IO.Path.Combine(cfg.InstallDir, @"share\icons\zt47-logo.ico");
            try { if (File.Exists(legacyIco)) File.Delete(legacyIco); } catch { }

            if (progress != null) progress(94, "Removing empty application folders...");
            List<string> sortedDirs = new List<string>(dirsToClean);
            sortedDirs.Sort(delegate(string a, string b) { return b.Length.CompareTo(a.Length); });
            for (int i = 0; i < sortedDirs.Count; i++)
            {
                try
                {
                    if (Directory.Exists(sortedDirs[i]) &&
                        Directory.GetFileSystemEntries(sortedDirs[i]).Length == 0)
                    {
                        Directory.Delete(sortedDirs[i], false);
                    }
                }
                catch { }
            }

            if (progress != null) progress(100, "ZT47-8085-Sim has been cleanly removed.");
        }

        private static void RemoveFileAssociation(RegistryKey rootKey)
        {
            try
            {
                string classesPrefix = @"Software\Classes\";
                rootKey.DeleteSubKeyTree(classesPrefix + ProgId, false);
                using (RegistryKey asmKey = rootKey.OpenSubKey(classesPrefix + ".asm", true))
                {
                    if (asmKey != null)
                    {
                        string cur = asmKey.GetValue("") as string;
                        if (string.Equals(cur, ProgId, StringComparison.OrdinalIgnoreCase))
                            asmKey.SetValue("", "");
                        using (RegistryKey ow = asmKey.OpenSubKey("OpenWithProgids", true))
                        {
                            if (ow != null) ow.DeleteValue(ProgId, false);
                        }
                    }
                }
                NativeMethods.SHChangeNotify(0x08000000, 0x0000, IntPtr.Zero, IntPtr.Zero);
            }
            catch { }
        }

        private static void RemoveFromPath(bool allUsers, string binDir)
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
                    if (string.IsNullOrEmpty(raw)) return;
                    string[] parts = raw.Split(new char[] { ';' }, StringSplitOptions.RemoveEmptyEntries);
                    List<string> kept = new List<string>();
                    string normBin = binDir.TrimEnd('\\');
                    bool changed = false;
                    for (int i = 0; i < parts.Length; i++)
                    {
                        string p = parts[i].Trim().Trim('"').TrimEnd('\\');
                        if (string.Equals(p, normBin, StringComparison.OrdinalIgnoreCase))
                            changed = true;
                        else
                            kept.Add(parts[i]);
                    }
                    if (changed)
                    {
                        envKey.SetValue("Path", string.Join(";", kept.ToArray()), RegistryValueKind.ExpandString);
                        IntPtr res;
                        NativeMethods.SendMessageTimeout(new IntPtr(0xffff), 0x001A, IntPtr.Zero, "Environment", 0x0002, 2000, out res);
                    }
                }
            }
            catch { }
        }

        public static void ScheduleSelfDelete(string exePath, string installDir)
        {
            try
            {
                string cmdArgs = string.Format(
                    "/C ping 127.0.0.1 -n 2 > nul & del /f /q \"{0}\" > nul 2>&1 & rmdir \"{1}\" > nul 2>&1",
                    exePath, installDir);
                ProcessStartInfo psi = new ProcessStartInfo("cmd.exe", cmdArgs);
                psi.WindowStyle = ProcessWindowStyle.Hidden;
                psi.CreateNoWindow = true;
                psi.UseShellExecute = false;
                psi.WorkingDirectory = System.IO.Path.GetTempPath();
                Process.Start(psi);
            }
            catch { }
        }
    }

    internal sealed class GlassUninstallWindow : Window
    {
        private readonly UninstallConfig _cfg;
        private readonly string _exePath;
        private TextBlock _txtStatus;
        private TextBlock _txtPct;
        private Border _barFill;
        private Grid _barTrack;
        private Border _btnAction;
        private TextBlock _btnActionLabel;
        private Border _btnCancel;
        private TextBlock _btnCancelLabel;
        private bool _running;
        private bool _finished;

        public GlassUninstallWindow(UninstallConfig cfg, string exePath, bool autoStart)
        {
            _cfg = cfg;
            _exePath = exePath;

            Title = "Uninstall ZT47-8085-Sim";
            Width = 560;
            Height = 340;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            WindowStyle = WindowStyle.None;
            ResizeMode = ResizeMode.CanMinimize;
            Background = Brushes.Transparent;
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;

            WindowChrome chrome = new WindowChrome();
            chrome.CaptionHeight = 0;
            chrome.CornerRadius = new CornerRadius(0);
            chrome.GlassFrameThickness = new Thickness(-1);
            chrome.ResizeBorderThickness = new Thickness(0);
            chrome.UseAeroCaptionButtons = false;
            WindowChrome.SetWindowChrome(this, chrome);

            BitmapImage logo = UninstallEngine.LoadEmbeddedLogo();
            if (logo != null) Icon = logo;

            SourceInitialized += delegate { NativeMethods.EnableAcrylicGlass(this); };

            Content = BuildRootVisual(logo);

            if (autoStart)
            {
                Loaded += delegate { BeginUninstall(); };
            }
        }

        private UIElement BuildRootVisual(BitmapImage logo)
        {
            Border outer = new Border();
            outer.CornerRadius = new CornerRadius(12);
            outer.ClipToBounds = true;
            outer.Background = new LinearGradientBrush(
                Color.FromArgb(228, 6, 18, 12),
                Color.FromArgb(238, 4, 12, 8),
                new Point(0, 0), new Point(1, 1));
            outer.BorderThickness = new Thickness(1);
            LinearGradientBrush rim = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(95, 255, 255, 255), 0.0));
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(30, 52, 211, 153), 0.5));
            rim.GradientStops.Add(new GradientStop(Color.FromArgb(65, 110, 231, 183), 1.0));
            outer.BorderBrush = rim;

            Grid root = new Grid();
            outer.Child = root;

            // Ambient glowing aurora orb
            Canvas aurora = new Canvas();
            aurora.IsHitTestVisible = false;
            Ellipse orb1 = new Ellipse();
            orb1.Width = 260;
            orb1.Height = 260;
            orb1.Fill = new RadialGradientBrush(Color.FromArgb(62, 52, 211, 153), Color.FromArgb(0, 16, 185, 129));
            Canvas.SetLeft(orb1, -70);
            Canvas.SetTop(orb1, -80);
            aurora.Children.Add(orb1);

            Ellipse orb2 = new Ellipse();
            orb2.Width = 220;
            orb2.Height = 220;
            orb2.Fill = new RadialGradientBrush(Color.FromArgb(38, 245, 158, 11), Color.FromArgb(0, 245, 158, 11));
            Canvas.SetLeft(orb2, 390);
            Canvas.SetTop(orb2, 180);
            aurora.Children.Add(orb2);
            root.Children.Add(aurora);

            Grid layout = new Grid();
            layout.RowDefinitions.Add(new RowDefinition { Height = new GridLength(44) });
            layout.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            layout.RowDefinitions.Add(new RowDefinition { Height = new GridLength(68) });
            root.Children.Add(layout);

            // Titlebar: separate draggable zone (col 0) from window control buttons (col 1)
            Grid titleBar = new Grid();
            titleBar.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            titleBar.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            Border dragZone = new Border { Background = Brushes.Transparent };
            dragZone.MouseLeftButtonDown += delegate(object s, MouseButtonEventArgs e)
            {
                if (e.ChangedButton == MouseButton.Left && e.ButtonState == MouseButtonState.Pressed)
                {
                    try { DragMove(); } catch { }
                }
            };
            StackPanel tbLeft = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(18, 0, 0, 0) };
            Ellipse dot = new Ellipse { Width = 8, Height = 8, Fill = new SolidColorBrush(Color.FromRgb(52, 211, 153)), Margin = new Thickness(0, 0, 9, 0) };
            tbLeft.Children.Add(dot);
            tbLeft.Children.Add(new TextBlock
            {
                Text = "ZT47-8085-Sim Uninstaller",
                Foreground = new SolidColorBrush(Color.FromArgb(220, 236, 253, 245)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold
            });
            dragZone.Child = tbLeft;
            Grid.SetColumn(dragZone, 0);
            titleBar.Children.Add(dragZone);

            StackPanel tbButtons = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 12, 0)
            };
            Button minBtn = CreateChromeButton("—", false);
            minBtn.Margin = new Thickness(0, 0, 6, 0);
            minBtn.Click += delegate { WindowState = WindowState.Minimized; };
            tbButtons.Children.Add(minBtn);

            Button closeBtn = CreateChromeButton("✕", true);
            closeBtn.Click += delegate { if (!_running) Close(); };
            tbButtons.Children.Add(closeBtn);

            Grid.SetColumn(tbButtons, 1);
            titleBar.Children.Add(tbButtons);
            Grid.SetRow(titleBar, 0);
            layout.Children.Add(titleBar);

            // Center frosted glass card
            Border card = new Border();
            card.Margin = new Thickness(22, 6, 22, 8);
            card.Padding = new Thickness(22, 18, 22, 18);
            card.CornerRadius = new CornerRadius(16);
            LinearGradientBrush cardFill = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            cardFill.GradientStops.Add(new GradientStop(Color.FromArgb(26, 255, 255, 255), 0.0));
            cardFill.GradientStops.Add(new GradientStop(Color.FromArgb(11, 255, 255, 255), 0.55));
            cardFill.GradientStops.Add(new GradientStop(Color.FromArgb(20, 52, 211, 153), 1.0));
            card.Background = cardFill;
            card.BorderThickness = new Thickness(1);
            LinearGradientBrush cardRim = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
            cardRim.GradientStops.Add(new GradientStop(Color.FromArgb(72, 255, 255, 255), 0.0));
            cardRim.GradientStops.Add(new GradientStop(Color.FromArgb(22, 255, 255, 255), 0.5));
            cardRim.GradientStops.Add(new GradientStop(Color.FromArgb(46, 110, 231, 183), 1.0));
            card.BorderBrush = cardRim;

            StackPanel body = new StackPanel();
            card.Child = body;

            Grid hero = new Grid();
            hero.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            hero.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            if (logo != null)
            {
                Border iconFrame = new Border
                {
                    Width = 58,
                    Height = 58,
                    CornerRadius = new CornerRadius(14),
                    Background = new SolidColorBrush(Color.FromArgb(25, 255, 255, 255)),
                    BorderBrush = new SolidColorBrush(Color.FromArgb(65, 255, 255, 255)),
                    BorderThickness = new Thickness(1),
                    Margin = new Thickness(0, 0, 16, 0),
                    Padding = new Thickness(5)
                };
                Image img = new Image { Source = logo, Stretch = Stretch.Uniform };
                RenderOptions.SetBitmapScalingMode(img, BitmapScalingMode.HighQuality);
                iconFrame.Child = img;
                hero.Children.Add(iconFrame);
            }

            StackPanel heroText = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            heroText.Children.Add(new TextBlock
            {
                Text = "Remove ZT47-8085-Sim",
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 18,
                FontWeight = FontWeights.Bold
            });
            heroText.Children.Add(new TextBlock
            {
                Text = _cfg.InstallDir,
                Foreground = new SolidColorBrush(Color.FromArgb(180, 167, 243, 208)),
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11.5,
                TextTrimming = TextTrimming.CharacterEllipsis,
                Margin = new Thickness(0, 4, 0, 0)
            });
            Grid.SetColumn(heroText, 1);
            hero.Children.Add(heroText);
            body.Children.Add(hero);

            Grid statusRow = new Grid { Margin = new Thickness(0, 22, 0, 8) };
            _txtStatus = new TextBlock
            {
                Text = "Ready to remove installed simulator files, shortcuts, and registry entries.",
                Foreground = new SolidColorBrush(Color.FromArgb(215, 226, 242, 233)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12,
                TextTrimming = TextTrimming.CharacterEllipsis,
                Margin = new Thickness(0, 0, 50, 0)
            };
            _txtPct = new TextBlock
            {
                Text = "0%",
                Foreground = new SolidColorBrush(Color.FromRgb(110, 231, 183)),
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12,
                FontWeight = FontWeights.Bold,
                HorizontalAlignment = HorizontalAlignment.Right
            };
            statusRow.Children.Add(_txtStatus);
            statusRow.Children.Add(_txtPct);
            body.Children.Add(statusRow);

            _barTrack = new Grid { Height = 12, ClipToBounds = true };
            Border trackBg = new Border
            {
                CornerRadius = new CornerRadius(6),
                Background = new SolidColorBrush(Color.FromArgb(35, 255, 255, 255)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(40, 255, 255, 255)),
                BorderThickness = new Thickness(1)
            };
            _barTrack.Children.Add(trackBg);

            _barFill = new Border
            {
                CornerRadius = new CornerRadius(6),
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 0
            };
            LinearGradientBrush barGrad = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0) };
            barGrad.GradientStops.Add(new GradientStop(Color.FromRgb(16, 185, 129), 0.0));
            barGrad.GradientStops.Add(new GradientStop(Color.FromRgb(52, 211, 153), 0.6));
            barGrad.GradientStops.Add(new GradientStop(Color.FromRgb(167, 243, 208), 1.0));
            _barFill.Background = barGrad;
            _barTrack.Children.Add(_barFill);
            body.Children.Add(_barTrack);

            Grid.SetRow(card, 1);
            layout.Children.Add(card);

            // Footer buttons
            StackPanel footer = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(22, 0, 22, 6)
            };

            _btnCancel = CreateGlassButton("Cancel", false, out _btnCancelLabel);
            _btnCancel.Margin = new Thickness(0, 0, 10, 0);
            _btnCancel.MouseLeftButtonUp += delegate
            {
                if (!_running) Close();
            };
            footer.Children.Add(_btnCancel);

            _btnAction = CreateGlassButton("Uninstall Now", true, out _btnActionLabel);
            _btnAction.MouseLeftButtonUp += delegate { OnActionClick(); };
            footer.Children.Add(_btnAction);

            Grid.SetRow(footer, 2);
            layout.Children.Add(footer);

            return outer;
        }

        private static Button CreateChromeButton(string glyph, bool isClose)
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

        private Border CreateGlassButton(string text, bool primary, out TextBlock label)
        {
            Border b = new Border
            {
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(22, 9, 22, 9),
                Cursor = Cursors.Hand,
                BorderThickness = new Thickness(1)
            };
            if (primary)
            {
                LinearGradientBrush bg = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
                bg.GradientStops.Add(new GradientStop(Color.FromArgb(235, 22, 163, 74), 0.0));
                bg.GradientStops.Add(new GradientStop(Color.FromArgb(235, 16, 122, 67), 1.0));
                b.Background = bg;
                b.BorderBrush = new SolidColorBrush(Color.FromArgb(150, 167, 243, 208));
                b.Effect = new DropShadowEffect { Color = Color.FromRgb(16, 185, 129), BlurRadius = 16, ShadowDepth = 0, Opacity = 0.35 };
            }
            else
            {
                b.Background = new SolidColorBrush(Color.FromArgb(24, 255, 255, 255));
                b.BorderBrush = new SolidColorBrush(Color.FromArgb(55, 255, 255, 255));
            }
            label = new TextBlock
            {
                Text = text,
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI"),
                FontSize = 12.5,
                FontWeight = primary ? FontWeights.SemiBold : FontWeights.Normal,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center
            };
            b.Child = label;
            b.MouseEnter += delegate { b.Opacity = 0.90; };
            b.MouseLeave += delegate { b.Opacity = 1.0; };
            return b;
        }

        private void OnActionClick()
        {
            if (_running) return;
            if (_finished)
            {
                if (!_cfg.NoSelfDelete)
                    UninstallEngine.ScheduleSelfDelete(_exePath, _cfg.InstallDir);
                Close();
                return;
            }

            List<Process> running = UninstallEngine.FindRunningInstances(_cfg.InstallDir);
            if (running.Count > 0)
            {
                _txtStatus.Text = "Please close running ZT47-8085-Sim window first, then click Uninstall Now.";
                _txtStatus.Foreground = new SolidColorBrush(Color.FromRgb(253, 224, 71));
                return;
            }

            if (_cfg.AllUsers && !UninstallEngine.IsAdministrator())
            {
                try
                {
                    ProcessStartInfo psi = new ProcessStartInfo(_exePath, "--elevated");
                    psi.Verb = "runas";
                    psi.UseShellExecute = true;
                    Process.Start(psi);
                    Close();
                    return;
                }
                catch
                {
                    _txtStatus.Text = "Administrator permission is required to uninstall an All-Users installation.";
                    _txtStatus.Foreground = new SolidColorBrush(Color.FromRgb(252, 165, 165));
                    return;
                }
            }

            BeginUninstall();
        }

        private void BeginUninstall()
        {
            _running = true;
            _btnAction.IsEnabled = false;
            _btnAction.Opacity = 0.5;
            _btnCancel.IsEnabled = false;
            _btnCancel.Opacity = 0.4;
            _txtStatus.Foreground = new SolidColorBrush(Color.FromArgb(225, 226, 242, 233));

            Thread worker = new Thread(delegate()
            {
                Exception err = null;
                try
                {
                    UninstallEngine.PerformUninstall(_cfg, delegate(int pct, string msg)
                    {
                        Dispatcher.BeginInvoke((Action)delegate
                        {
                            double trackW = _barTrack.ActualWidth > 0 ? _barTrack.ActualWidth : 470.0;
                            _barFill.Width = Math.Max(0, Math.Min(trackW, (trackW * pct) / 100.0));
                            _txtPct.Text = pct + "%";
                            _txtStatus.Text = msg;
                        });
                    });
                }
                catch (Exception ex)
                {
                    err = ex;
                }

                Dispatcher.BeginInvoke((Action)delegate
                {
                    _running = false;
                    if (err != null)
                    {
                        _txtStatus.Text = "Error: " + err.Message;
                        _txtStatus.Foreground = new SolidColorBrush(Color.FromRgb(252, 165, 165));
                        _btnCancel.IsEnabled = true;
                        _btnCancel.Opacity = 1.0;
                        _btnCancelLabel.Text = "Close";
                    }
                    else
                    {
                        _finished = true;
                        _barFill.Width = _barTrack.ActualWidth;
                        _txtPct.Text = "100%";
                        _txtStatus.Text = "ZT47-8085-Sim was completely removed. Click Finish to close.";
                        _txtStatus.Foreground = new SolidColorBrush(Color.FromRgb(167, 243, 208));
                        _btnCancel.Visibility = Visibility.Collapsed;
                        _btnAction.IsEnabled = true;
                        _btnAction.Opacity = 1.0;
                        _btnActionLabel.Text = "Finish";
                    }
                });
            });
            worker.IsBackground = true;
            worker.Start();
        }
    }

    internal static class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            string exePath = Assembly.GetExecutingAssembly().Location;
            string installDir = System.IO.Path.GetDirectoryName(exePath);
            bool silent = false;
            bool forceClose = false;
            bool noSelfDelete = false;
            bool autoStart = false;

            if (args != null)
            {
                for (int i = 0; i < args.Length; i++)
                {
                    string a = args[i];
                    if (string.Equals(a, "/S", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(a, "/SILENT", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(a, "/VERYSILENT", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(a, "/QUIET", StringComparison.OrdinalIgnoreCase))
                    {
                        silent = true;
                    }
                    else if (string.Equals(a, "/FORCECLOSE", StringComparison.OrdinalIgnoreCase))
                    {
                        forceClose = true;
                    }
                    else if (string.Equals(a, "/NOSELFDELETE", StringComparison.OrdinalIgnoreCase))
                    {
                        noSelfDelete = true;
                    }
                    else if (string.Equals(a, "--elevated", StringComparison.OrdinalIgnoreCase))
                    {
                        autoStart = true;
                    }
                    else if (a.StartsWith("/DIR=", StringComparison.OrdinalIgnoreCase))
                    {
                        installDir = a.Substring(5).Trim('"');
                    }
                }
            }

            UninstallConfig cfg = UninstallEngine.LoadManifest(installDir);
            cfg.Silent = silent;
            cfg.ForceClose = forceClose;
            cfg.NoSelfDelete = noSelfDelete;

            if (silent)
            {
                try
                {
                    UninstallEngine.PerformUninstall(cfg, null);
                    if (!cfg.NoSelfDelete)
                        UninstallEngine.ScheduleSelfDelete(exePath, cfg.InstallDir);
                    return 0;
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Uninstall failed: " + ex.Message);
                    return 1;
                }
            }

            try { NativeMethods.SetCurrentProcessExplicitAppUserModelID("ZT47.Simulator.Uninstall.v3"); } catch { }
            Application app = new Application();
            app.Run(new GlassUninstallWindow(cfg, exePath, autoStart));
            return 0;
        }
    }
}
