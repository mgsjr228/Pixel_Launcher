param([switch]$Offline,[switch]$Scroll)
$ErrorActionPreference='Stop'
$previousPath=$env:Path
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $env:Path="$HOME\.cargo\bin;$env:Path"
    $opts=@('--locked','--bin','pixel-desktop')
    if($Offline){ $opts+='--offline' }
    $testOptions=@("--workspace","--locked")
    if($Offline){$testOptions+="--offline"}
    cargo test @testOptions
    if($LASTEXITCODE){throw 'Rust tests failed'}
    cargo build @opts --features qa
    if($LASTEXITCODE){throw 'QA build failed'}
    $target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
    $t=New-Item -ItemType Directory -Path ("tests/out-"+[Guid]::NewGuid().ToString("N"))
    Copy-Item "$target\debug\pixel-desktop.exe" "$t\Check.exe"
    $p=Start-Process -FilePath "$t\Check.exe" -PassThru -Wait -WindowStyle Hidden
    Get-Content "$t\checks.txt" -Encoding UTF8
    if($p.ExitCode){if(Test-Path "$t\panic.txt"){Get-Content "$t\panic.txt" -Encoding UTF8};throw 'Native test failed'}
    if ($Scroll){
        $p=Start-Process -FilePath "$t\Check.exe" -ArgumentList '--bench-start' -PassThru -Wait -WindowStyle Hidden
        Get-Content "$t\scroll.txt" -Encoding UTF8
        if($p.ExitCode){throw "Scroll check failed"}
    }
    $setup='installer\out\Pixel Launcher Setup.exe'
    if(Test-Path $setup) {
        $p=Start-Process -FilePath (Resolve-Path $setup).Path -ArgumentList '--test-install' -WindowStyle Hidden -Wait -PassThru
        if($p.ExitCode){throw 'Installer test failed'}
        Write-Output 'PASS isolated install, repeat, launch, preserved foreign files, Startup on/off and uninstall'
    }
} finally {
    $env:Path=$previousPath
    Pop-Location
}
