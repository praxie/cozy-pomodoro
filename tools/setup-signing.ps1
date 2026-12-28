# Creates the key that signs the updates and saves it in the GitHub secrets. Run it once, in your own terminal.
# It needs Node and the GitHub CLI (gh), signed in. It never shows the key on screen.
$ErrorActionPreference = 'Stop'
# With a UTF-8 console, PowerShell 5 would add an invisible mark (BOM) before each secret.
[Console]::InputEncoding = New-Object Text.UTF8Encoding $false
Set-Location (Split-Path $PSScriptRoot)
$folder = Join-Path $HOME '.cozy-pomodoro'
$key = Join-Path $folder 'signing.key'
$note = Join-Path $folder 'signing-password.txt'

function New-Word([int]$length) {
    $bytes = New-Object byte[] $length
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    -join ($bytes | ForEach-Object { 'abcdefghijkmnpqrstuvwxyz23456789'[$_ % 32] })
}
# The value goes through standard input, so it is not left in the command history.
function Save-Secret([string]$name, [string]$value) {
    $start = New-Object Diagnostics.ProcessStartInfo 'gh', "secret set $name --repo $repo"
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $process = [Diagnostics.Process]::Start($start)
    # Raw bytes: the text writer of PowerShell 5 may add an invisible mark at the start.
    $bytes = [Text.Encoding]::ASCII.GetBytes($value)
    $process.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
    $process.StandardInput.BaseStream.Close()
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Could not save $name on GitHub" }
}

$repo = gh repo view --json nameWithOwner --jq .nameWithOwner
if ($LASTEXITCODE -ne 0 -or -not $repo) { throw 'GitHub does not answer. Check your session with: gh auth status' }
$saved = @(gh secret list --repo $repo --json name --jq '.[].name')
if ($LASTEXITCODE -ne 0) { throw "Could not read the secrets of $repo" }
if ($saved -contains 'SIGNING_KEY') { Write-Host "$repo already has a signing key. Nothing changed."; return }

if (-not (Test-Path node_modules)) { npm ci; if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' } }
New-Item -ItemType Directory -Force $folder | Out-Null
if (-not (Test-Path $key)) {
    [IO.File]::WriteAllText($note, (New-Word 32))
    npx tauri signer generate --ci -p ([IO.File]::ReadAllText($note)) -w $key | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $key)) { throw 'Could not create the signing key' }
}
Save-Secret 'UPDATE_PUBKEY' ([IO.File]::ReadAllText("$key.pub").Trim())
Save-Secret 'SIGNING_PASSWORD' ([IO.File]::ReadAllText($note))
Save-Secret 'SIGNING_KEY' ([IO.File]::ReadAllText($key).Trim())
Write-Host "Done. Keep a copy of $folder somewhere safe: without it, installed apps can never update again."
