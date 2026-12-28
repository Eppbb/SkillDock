param([string]$Version = '0.1.0')
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected X.Y.Z' }
Set-Location "$PSScriptRoot/.."
New-Item -ItemType Directory -Force target/dist | Out-Null
$out = "target/dist/SkillDock-$Version-windows-x64.msi"
function Sign-PackageFile([string]$Path) {
    if (!$env:WINDOWS_PFX_BASE64) { return }
    $tool = Get-ChildItem 'C:/Program Files (x86)/Windows Kits/10/bin/*/x64/signtool.exe' |
        Sort-Object FullName -Descending | Select-Object -First 1
    $pfx = New-TemporaryFile
    try {
        [IO.File]::WriteAllBytes($pfx.FullName, [Convert]::FromBase64String($env:WINDOWS_PFX_BASE64))
        & $tool.FullName sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $pfx.FullName /p $env:WINDOWS_PFX_PASSWORD $Path
        if ($LASTEXITCODE) { throw 'Authenticode signing failed' }
    } finally { Remove-Item -LiteralPath $pfx.FullName }
}
Sign-PackageFile 'target/release/skilldock.exe'
wix build -arch x64 -d "Version=$Version" -pdbtype none -o $out packaging/windows.wxs
if ($LASTEXITCODE) { throw 'WiX packaging failed' }
Sign-PackageFile $out
