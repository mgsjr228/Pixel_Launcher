# Sign only the published .update package. The private CSP blob is protected
# with the current user's Windows DPAPI credentials and never enters the repo.
param(
    [Parameter(Mandatory=$true)][string]$KeyFile,
    [switch]$Initialize,
    [string]$Output,
    [string]$Executable
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Security
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$key=[IO.Path]::GetFullPath($KeyFile)
if($key.StartsWith($root.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Store your key outside the repository.'}
$pub=Join-Path $root 'release\publisher.blob'
$component=[Security.Cryptography.CspParameters]::new(24)
$component.Flags=[Security.Cryptography.CspProviderFlags]::CreateEphemeralKey
$rsa=[Security.Cryptography.RSACryptoServiceProvider]::new(3072,$component)
$rsa.PersistKeyInCsp=$false
try {
    if($Initialize){
        if((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $pub)){throw 'Publisher already configured. Refusing to replace an existing key.'}
        $encrypted=[Security.Cryptography.ProtectedData]::Protect($rsa.ExportCspBlob($true),$null,'CurrentUser')
        $handle=[IO.File]::Open($key,[IO.FileMode]::CreateNew)
        try{$handle.Write($encrypted,0,$encrypted.Length)}finally{$handle.Dispose()}
        [IO.File]::WriteAllBytes($pub,$rsa.ExportCspBlob($false))
        Write-Host 'Publisher initialized'
        return
    }
    if(!$Executable){$Executable=Join-Path $root 'installer\out\Pixel Launcher.exe'}
    if(!$Output){$Output=Join-Path $root 'installer\out\PixelDesktop.update'}
    $rsa.ImportCspBlob([Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($key),$null,'CurrentUser'))
    if([Convert]::ToBase64String($rsa.ExportCspBlob($false)) -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($pub))){throw 'Publisher mismatch'}
    $info=[Diagnostics.FileVersionInfo]::GetVersionInfo($Executable)
    if($info.ProductName -ne 'Pixel Launcher' -or !$info.FileMajorPart){throw 'Expected a versioned Pixel Launcher executable'}
    $memory=[IO.MemoryStream]::new()
    $writer=[IO.BinaryWriter]::new($memory)
    $writer.Write([Text.Encoding]::ASCII.GetBytes("Pixel3U!"))
    foreach($v in $info.FileMajorPart,$info.FileMinorPart,$info.FileBuildPart){$writer.Write([uint16]$v)}
    $writer.Write([IO.File]::ReadAllBytes($Executable))
    $writer.Flush()
    $sig=$rsa.SignData($memory.ToArray(),'SHA256')
    $writer.Write($sig)
    $writer.Flush()
    [IO.File]::WriteAllBytes($Output,$memory.ToArray())
    $writer.Dispose()
    Get-FileHash -LiteralPath $Output -Algorithm SHA256
} finally { $rsa.Dispose() }
