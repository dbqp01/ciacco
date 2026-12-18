using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

// QA-only: create a separate desktop but never switch to it. No input injection
// and no interaction with windows in the user's current desktop.
public sealed class PrivateQaDesktop : IDisposable
{
    private IntPtr desktop;
    private readonly string name = "CiaccoQa_" + Guid.NewGuid().ToString("N");

    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    private struct StartupInfo
    {
        public int cb;
        public string reserved, desktop, title;
        public uint x, y, width, height, columns, rows, fill, flags;
        public ushort showWindow, reservedCount;
        public IntPtr reservedData, stdin, stdout, stderr;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ProcessInfo
    {
        public IntPtr process, thread;
        public uint processId, threadId;
    }

    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr devMode,
                                                uint flags, uint access, IntPtr security);
    [DllImport("user32.dll", SetLastError=true)]
    private static extern bool CloseDesktop(IntPtr handle);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern bool CreateProcess(string program, StringBuilder command,
        IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags,
        IntPtr environment, string directory, ref StartupInfo startup, out ProcessInfo process);
    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("kernel32.dll")]
    private static extern IntPtr OpenThread(uint access, bool inherit, uint id);
    [DllImport("kernel32.dll")]
    private static extern int GetThreadDescription(IntPtr thread, out IntPtr name);
    [DllImport("kernel32.dll")]
    private static extern IntPtr LocalFree(IntPtr memory);

    public static string DescribeThread(int id)
    {
        IntPtr thread = OpenThread(0x0800, false, checked((uint)id));
        if (thread == IntPtr.Zero) return "";
        try
        {
            IntPtr description;
            if (GetThreadDescription(thread, out description) < 0 || description == IntPtr.Zero) return "";
            try { return Marshal.PtrToStringUni(description) ?? ""; }
            finally { LocalFree(description); }
        }
        finally { CloseHandle(thread); }
    }

    public PrivateQaDesktop()
    {
        // No desktop-switch or keyboard-hook permission requested.
        desktop = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0xC7, IntPtr.Zero);
        if (desktop == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    // The harness supplies and quotes its own args; no cmd/sh parsing.
    public Process Start(string executable, string arguments, string directory)
    {
        if (desktop == IntPtr.Zero) throw new ObjectDisposedException(nameof(PrivateQaDesktop));
        var startup = new StartupInfo { cb = Marshal.SizeOf<StartupInfo>(), desktop = name };
        var command = new StringBuilder("\"" + executable + "\" " + arguments);
        ProcessInfo child;
        if (!CreateProcess(executable, command, IntPtr.Zero, IntPtr.Zero, false, 0,
                           IntPtr.Zero, directory, ref startup, out child))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        try { return Process.GetProcessById(checked((int)child.processId)); }
        finally { CloseHandle(child.process); CloseHandle(child.thread); }
    }

    public void Dispose()
    {
        if (desktop != IntPtr.Zero) { CloseDesktop(desktop); desktop = IntPtr.Zero; }
    }
}
