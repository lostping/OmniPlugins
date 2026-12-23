# Writes an event to a classic Windows event log with ReportEvent. Works without
# administrator rights: the source does not need to be registered (the Event Viewer then
# shows "description not found" and the raw message text).
#
#   write-event.ps1 -Source MyApp -Level error -Id 1000 -Message 'text' [-Log Application] [-Count 1]
param(
    [Parameter(Mandatory)] [string] $Source,
    [ValidateSet('error', 'warning', 'information')] [string] $Level = 'information',
    [int] $Id = 1000,
    [string] $Message = '',
    [string] $Log = 'Application',
    [int] $Count = 1
)
$ErrorActionPreference = 'Stop'
if (-not ('OmniEventWriter' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OmniEventWriter {
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr RegisterEventSourceW(string server, string source);
    [DllImport("advapi32.dll", SetLastError = true)]
    static extern bool DeregisterEventSource(IntPtr h);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool ReportEventW(IntPtr h, ushort type, ushort category, uint id, IntPtr sid,
        ushort numStrings, uint dataSize, string[] strings, IntPtr data);
    public static void Write(string source, ushort type, uint id, string message) {
        IntPtr h = RegisterEventSourceW(null, source);
        if (h == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
        try {
            if (!ReportEventW(h, type, 0, id, IntPtr.Zero, 1, 0, new[] { message }, IntPtr.Zero))
                throw new System.ComponentModel.Win32Exception();
        } finally { DeregisterEventSource(h); }
    }
}
'@
}
$type = @{ error = 1; warning = 2; information = 4 }[$Level]
if ($Log -ne 'Application') { throw 'only the Application log is writable without registration' }
for ($i = 0; $i -lt $Count; $i++) {
    [OmniEventWriter]::Write($Source, [uint16]$type, [uint32]$Id, $Message)
}
