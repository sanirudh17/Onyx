param([string]$ArchivePath)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$version = '1.4.363.0'
$archiveHash = 'a25a927aa8b9f0371048f1861cf88ac3b9bc9b1fb332c42d897c8ab32695769a'
$dllHash = 'e1fcfc9489beefa6a6d9d11d6c7517f6a2b7f16e0d3fb8f4103bee0210f314a3'
$directory = Join-Path $repo 'src-tauri/binaries/vulkan'
New-Item -ItemType Directory -Path $directory -Force | Out-Null
if (-not $ArchivePath) {
    $ArchivePath = Join-Path $directory "VulkanRT-X64-$version-Components.zip"
    if (-not (Test-Path -LiteralPath $ArchivePath)) {
        Invoke-WebRequest -UseBasicParsing -Uri "https://sdk.lunarg.com/sdk/download/$version/windows/VulkanRT-X64-$version-Components.zip" -OutFile $ArchivePath
    }
}
if ((Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $archiveHash) {
    throw 'Vulkan runtime archive SHA-256 mismatch'
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $ArchivePath).Path)
try {
    # Extract only these two exact entries, never arbitrary archive paths.
    $prefix = "VulkanRT-X64-$version-Components/"
    $dll = $zip.GetEntry($prefix + 'x64/vulkan-1.dll')
    $license = $zip.GetEntry($prefix + 'VulkanRT-License.txt')
    if (-not $dll -or -not $license) { throw 'Vulkan runtime archive is incomplete' }
    $output = Join-Path $directory 'vulkan-1.dll'
    [IO.Compression.ZipFileExtensions]::ExtractToFile($dll, $output, $true)
    if ((Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant() -ne $dllHash) {
        throw 'Vulkan loader SHA-256 mismatch'
    }
    [IO.Compression.ZipFileExtensions]::ExtractToFile($license, (Join-Path $repo 'src-tauri/assets/VULKAN_LOADER_LICENSE.txt'), $true)
} finally { $zip.Dispose() }
Write-Output "Prepared Vulkan loader $version (1.73 MB). No GPU driver or CUDA runtime installed."
