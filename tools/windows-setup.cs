// Small, offline per-user setup. Windows Installer owns upgrades and removal.
using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;

[assembly: AssemblyTitle("PointCat Setup")]
[assembly: AssemblyCompany("R4V3N")]
[assembly: AssemblyProduct("PointCat")]

internal static class Setup
{
    const string Title = "PointCat Setup";
    const int Cancelled = 1602;

    [DllImport("user32.dll")]
    static extern bool SetProcessDPIAware();

    static int Install()
    {
        string folder = Path.Combine(Path.GetTempPath(), "PointCat-" + Guid.NewGuid().ToString("N"));
        string package = Path.Combine(folder, "PointCat.msi");
        Directory.CreateDirectory(folder);
        try
        {
            using (Stream data = Assembly.GetExecutingAssembly().GetManifestResourceStream("PointCat.msi"))
            using (var file = new FileStream(package, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                data.CopyTo(file);

            var start = new ProcessStartInfo {
                FileName = Path.Combine(Environment.SystemDirectory, "msiexec.exe"),
                Arguments = "/i \"" + package + "\" /passive /norestart",
                WorkingDirectory = folder,
                UseShellExecute = false
            };
            using (Process installer = Process.Start(start))
            {
                installer.WaitForExit();
                return installer.ExitCode;
            }
        }
        finally
        {
            try { File.Delete(package); Directory.Delete(folder); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }

    [STAThread]
    static int Main(string[] args)
    {
        bool passive = args.Length == 1 && args[0] == "/passive";
        if (!passive && args.Length != 0) return 87;
        SetProcessDPIAware();
        string version = Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
        if (!passive && MessageBox.Show(
            "Install PointCat " + version + " for your Windows account?\n\n" +
            "Quit any running copy of PointCat first. Setup adds PointCat to your Start menu.",
            Title, MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK)
            return Cancelled;
        int code;
        try { code = Install(); }
        catch (Exception ex)
        {
            if (!passive) MessageBox.Show(ex.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1603;
        }
        if (passive || code == Cancelled) return code;
        if (code == 0)
        {
            MessageBox.Show("PointCat is installed. Open PointCat from the Start menu.",
                Title, MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
        else if (code == 3010)
        {
            MessageBox.Show("Restart Windows to finish installing PointCat.", Title);
        }
        else
        {
            MessageBox.Show("Windows Installer returned error " + code +
                ". Quit PointCat and try the MSI from the release page.",
                Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
        return code;
    }
}
