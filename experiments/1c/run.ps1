param([switch]$Test, [string]$Platform='C:\Program Files (x86)\1cv8\8.5.1.1522\bin\1cv8.exe')
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$dir='./local/' + [guid]::NewGuid().ToString('N')
New-Item -ItemType Directory $dir | Out-Null
function Invoke-PlatformStep($command,$name) {
    $log="$dir/$name.log"
    $process=Start-Process $Platform -ArgumentList "$command /DisableStartupDialogs /Out $log" -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(90000)) { throw "Timeout $name PID $($process.Id)" }
    Get-Content $log
    if ($process.ExitCode -ne 0) { throw $log }
}
Invoke-PlatformStep "CREATEINFOBASE `"File='$dir/db';`"" create
Invoke-PlatformStep "DESIGNER /F $dir/db /LoadConfigFromFiles ./src/cf /UpdateDBCfg" load
if ($Test) {
    Invoke-PlatformStep "DESIGNER /F $dir/db /CheckConfig -ThinClient -Server -ExtendedModulesCheck" check
    Invoke-PlatformStep "ENTERPRISE /F $dir/db /C GCtest /DisableStartupMessages" run
    if (!(Select-String -Path "$dir/run.log" -Pattern 'Кадры: 20 ' -Quiet)) { throw "Missing frame 20" }
} else {
    Start-Process $Platform -ArgumentList "ENTERPRISE /F $dir/db"
}
