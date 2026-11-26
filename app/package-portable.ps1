# สร้างชุดพกพา Windows โดยไม่เขียน Registry หรือเพิ่ม PATH
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path $PSScriptRoot -Parent
Push-Location $projectRoot
try {
    cargo build --release --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'สร้างโปรแกรมไม่สำเร็จ' }
    $destination = Join-Path $PSScriptRoot 'dist\Branchlight-Windows-x64'
    New-Item -ItemType Directory -Force $destination | Out-Null
    Copy-Item -LiteralPath 'target\release\branchlight.exe' -Destination (Join-Path $destination 'Branchlight.exe') -Force
    Copy-Item -LiteralPath 'target\release\branchlight-cli.exe' -Destination $destination -Force
    Copy-Item -LiteralPath 'app\PORTABLE.md','app\LICENSE-GitHub-Desktop.txt' -Destination $destination -Force
    Copy-Item -LiteralPath 'target\release\branchlight.exe' -Destination 'Branchlight.exe' -Force
    $archive = Join-Path $PSScriptRoot 'dist\Branchlight-Windows-x64.zip'
    # แพ็กเฉพาะไฟล์แจกจ่าย ไม่รวมรายชื่อคลังหรือค่าตั้งส่วนตัวที่ผู้ใช้เก็บไว้
    $releaseFiles = @('Branchlight.exe', 'branchlight-cli.exe', 'PORTABLE.md', 'LICENSE-GitHub-Desktop.txt') | ForEach-Object { Join-Path $destination $_ }
    Compress-Archive -LiteralPath $releaseFiles -DestinationPath $archive -Force
    Get-FileHash -Algorithm SHA256 -LiteralPath $archive
}
finally { Pop-Location }
