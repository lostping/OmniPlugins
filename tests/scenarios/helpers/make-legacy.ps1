# Builds the test program legacy.exe (a small Windows Forms program) into the given folder.
#
#   legacy.exe main TITLE          main window with a label "Status: connected"
#   legacy.exe dialog TITLE TEXT   standard message box (class #32770) with the text
#   legacy.exe hidden TITLE        invisible window
param([Parameter(Mandatory)] [string] $OutDir)
$ErrorActionPreference = 'Stop'
$source = @'
using System;
using System.Windows.Forms;
public static class Legacy {
    [STAThread]
    public static void Main(string[] args) {
        string mode = args.Length > 0 ? args[0] : "main";
        string title = args.Length > 1 ? args[1] : "Legacy App";
        switch (mode) {
            case "dialog":
                MessageBox.Show(args.Length > 2 ? args[2] : "", title, MessageBoxButtons.OK, MessageBoxIcon.Error);
                break;
            case "hidden":
                var w = new NativeWindow();
                w.CreateHandle(new CreateParams { Caption = title });
                Application.Run();
                break;
            default:
                var f = new Form { Text = title, Width = 400, Height = 150 };
                f.Controls.Add(new Label { Text = "Status: connected", AutoSize = true, Left = 10, Top = 10 });
                Application.Run(f);
                break;
        }
    }
}
'@
Add-Type -TypeDefinition $source -ReferencedAssemblies System.Windows.Forms `
    -OutputAssembly (Join-Path $OutDir 'legacy.exe') -OutputType WindowsApplication
