param([switch]$Installer,[switch]$Offline)
$ErrorActionPreference='Stop'
$previousFlags=$env:CARGO_ENCODED_RUSTFLAGS
$previousPath=$env:Path
Push-Location $PSScriptRoot
try {
    $env:Path="$HOME\.cargo\bin;$env:Path"
    $sysroot=(& rustc --print sysroot)
    if ($LASTEXITCODE) { throw 'Install Rust stable for Windows MSVC' }
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Expected x86_64-pc-windows-msvc' }
    $env:CARGO_ENCODED_RUSTFLAGS=@('-Ctarget-feature=+crt-static',"--remap-path-prefix=$HOME=/user","--remap-path-prefix=$sysroot=/rust","--remap-path-prefix=$PWD=/pixel") -join [char]31
    $options=@('--release','--locked')
    if($Offline){ $options+='--offline' }
    $target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
    cargo build @options --bin pixel-desktop
    if ($LASTEXITCODE) { throw 'Launcher build failed' }
    New-Item -ItemType Directory -Force -Path bin | Out-Null
    Copy-Item "$target\release\pixel-desktop.exe" 'bin\Pixel Launcher.exe'
    Set-Content 'bin\Pixel.portable' -Value 'Pixel Launcher portable' -Encoding Ascii
    Copy-Item 'assets\restore.cmd' 'bin\Вернуть панель.cmd'
    if(Test-Path 'assets\Pixel Files.cmd'){Copy-Item 'assets\Pixel Files.cmd' 'bin\Pixel Files.cmd'}
    if(Test-Path 'assets\folders.cmd'){Copy-Item 'assets\folders.cmd' 'bin\Вернуть Проводник.cmd'}
    if($Installer) {
        cargo build @options --features setup --bin setup
        if ($LASTEXITCODE) { throw 'Setup build failed' }
        New-Item -ItemType Directory -Force -Path installer\out | Out-Null
        Copy-Item "$target\release\setup.exe" 'installer\out\Pixel Launcher Setup.exe'
        Copy-Item 'bin\Pixel Launcher.exe' 'installer\out\Pixel Launcher.exe'
    }
    Get-FileHash 'bin\Pixel Launcher.exe'
} finally {
    $env:Path=$previousPath
    $env:CARGO_ENCODED_RUSTFLAGS=$previousFlags
    Pop-Location
}
