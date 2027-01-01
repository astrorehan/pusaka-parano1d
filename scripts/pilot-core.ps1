# Windows x64 only. No service, scheduled task, key export or payment.
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position=0)]
    [ValidateSet('Start','Stop','Status','Addresses','NextAddress','SelectAddress')]
    [string] $Action,
    [ValidateSet('Owner','Family')]
    [string] $Role = 'Owner',
    [uint32] $Index
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'Pusaka'
$tools = Join-Path $root 'tools\core-2.1.0'
$folder = if ($Role -eq 'Owner') { 'mainnet-pilot' } else { 'family-pilot' }
$data = Join-Path $root $folder
$rpc = if ($Role -eq 'Owner') { 19601 } else { 19611 }
$p2p = $rpc - 1
$daemon = Join-Path $tools 'parano1d.exe'
$client = Join-Path $tools 'parano1d-cli.exe'
$archiveName = 'parano1d-core-v2.1.0-windows-x86_64.zip'
$archive = Join-Path $tools $archiveName

function Confirm-PusakaDigest([string] $Path, [string] $Hash) {
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Hash) {
        throw "Core checksum mismatch. Check the official release and the local tools directory."
    }
}

function Initialize-PusakaTools {
    if (!(Test-Path -LiteralPath $tools)) {
        New-Item -Path $tools -ItemType Directory -Force | Out-Null
    }
    if (!(Test-Path -LiteralPath $daemon) -or !(Test-Path -LiteralPath $client)) {
        if (!(Test-Path -LiteralPath $archive)) {
            $uri = "https://github.com/proof-native/parano1d/releases/download/v2.1.0/$archiveName"
            $partial = Join-Path $tools ("download-" + [guid]::NewGuid().ToString('N') + '.zip')
            Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile $partial -TimeoutSec 300
            Confirm-PusakaDigest $partial '5c6064842904990608680eae863ba7684e602d1c265e68fcc5d39bbf3aac0bc6'
            [IO.File]::Move($partial, $archive)
        }
        Confirm-PusakaDigest $archive '5c6064842904990608680eae863ba7684e602d1c265e68fcc5d39bbf3aac0bc6'
        & tar.exe -xkf $archive -C $tools parano1d.exe parano1d-cli.exe LICENSE NOTICE README.txt CONTRACTS.md
        if ($LASTEXITCODE -ne 0) { throw 'Core extraction failed. Check the tools directory.' }
    }
}

function Initialize-PusakaDirectory {
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User
    if (!(Test-Path -LiteralPath $data)) {
        New-Item -Path $data -ItemType Directory | Out-Null
        $acl = New-Object System.Security.AccessControl.DirectorySecurity
        $acl.SetOwner($sid)
        $acl.SetAccessRuleProtection($true, $false)
        $acl.AddAccessRule([System.Security.AccessControl.FileSystemAccessRule]::new(
            $sid, 'FullControl', 'ContainerInherit,ObjectInherit', 'None', 'Allow'))
        Set-Acl -LiteralPath $data -AclObject $acl
    }
    $acl = Get-Acl -LiteralPath $data
    $rules = @($acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]))
    if (!$acl.AreAccessRulesProtected -or $rules.Count -ne 1 -or $rules[0].IdentityReference -ne $sid -or
        $acl.GetOwner([Security.Principal.SecurityIdentifier]) -ne $sid) {
        throw 'Expected a private pilot profile for the current Windows account.'
    }
    foreach ($path in @($data, (Join-Path $data 'data'))) {
        if ((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Do not use a linked profile directory.'
        }
    }
}

if ($Action -eq 'Start') { Initialize-PusakaTools }
Confirm-PusakaDigest $daemon '6c4cca510ad9507ec152b0a03818bbc8faaa82c4764633a4bc0252d8e8cdf64b'
Confirm-PusakaDigest $client 'e203ab798e138bf1ac8bf46227d03542bba4064102e828049fb00ae6557707f0'
if ($Action -eq 'Start') {
    Initialize-PusakaDirectory
    $ports = [System.Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners().Port
    if ($rpc -in $ports -or $p2p -in $ports) { throw 'A pilot port is busy. Check Status first.' }
    & $daemon --check-hardware
    if ($LASTEXITCODE -ne 0) { throw 'The hardware check failed.' }
    $options = "--mode node --config pilot.toml --data-dir data --rpc-listen 127.0.0.1:$rpc --p2p-listen 127.0.0.1:$p2p --log info"
    $process = Start-Process -FilePath $daemon -WindowStyle Hidden -WorkingDirectory $data -ArgumentList $options -PassThru `
        -RedirectStandardError (Join-Path $data 'core.err.log') -RedirectStandardOutput (Join-Path $data 'core.log')
    Write-Output "Started $Role Core process $($process.Id) on 127.0.0.1 port $rpc. Wait for synchronization."
    return
}

$listener = @(Get-NetTCPConnection -State Listen -LocalPort $rpc -ErrorAction SilentlyContinue)
if ($listener.Count -ne 1 -or $listener[0].LocalAddress -ne '127.0.0.1' -or
    (Get-Process -Id $listener[0].OwningProcess).Path -ne $daemon) {
    throw "No verified $Role Core listener on port $rpc."
}
$endpoint = "http://127.0.0.1:$rpc"
switch ($Action) {
    'Status' { & $client --rpc $endpoint --json status }
    'Addresses' { & $client --rpc $endpoint --json address --list }
    'NextAddress' { & $client --rpc $endpoint --json address --new }
    'SelectAddress' {
        if (!$PSBoundParameters.ContainsKey('Index')) { throw 'Supply an existing address index.' }
        & $client --rpc $endpoint --json address --use $Index
    }
    'Stop' {
        & $client --rpc $endpoint stop
        if ($LASTEXITCODE -eq 0) {
            Get-Process -Id $listener[0].OwningProcess -ErrorAction SilentlyContinue | Wait-Process -Timeout 90
        }
    }
}
if ($LASTEXITCODE -ne 0) { throw 'The local Core command failed.' }
