# One shell process per scan. Desktop icon paths arrive as JSON, never as script.
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
$WarningPreference = 'SilentlyContinue'
$ProgressPreference = 'SilentlyContinue'
$icons = @{}
$packages = @()
$paths = [Console]::In.ReadToEnd() | ConvertFrom-Json
try {
    Add-Type -AssemblyName System.Drawing
    foreach ($file in $paths) {
        if ($icons.ContainsKey($file) -or ![IO.File]::Exists($file)) { continue }
        try {
            $icon = [Drawing.Icon]::ExtractAssociatedIcon($file)
            $image = $icon.ToBitmap()
            $stream = [IO.MemoryStream]::new()
            $image.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
            $icons[$file] = 'data:image/png;base64,' + [Convert]::ToBase64String($stream.ToArray())
            $stream.Dispose()
            $image.Dispose()
            $icon.Dispose()
        } catch { continue }
    }
} catch {}
try {
    $names = @{}
    foreach ($entry in Get-StartApps) { $names[$entry.AppID.Split('!')[0]] = $entry.Name }
    $packages = @(foreach ($app in Get-AppxPackage -PackageTypeFilter Main) {
        $family = $app.PackageFamilyName
        if ($app.IsFramework -or !$names.ContainsKey($family)) { continue }
        @{
            name = $names[$family]
            family = $family
            full = $app.PackageFullName
            folder = [string]$app.InstallLocation
            locked = ($app.NonRemovable -or $app.Name -eq 'Microsoft.WindowsStore')
        }
    })
} catch {}
@{ icons = $icons; packages = $packages } | ConvertTo-Json -Compress -Depth 4
