# sync-harness.ps1 — push the repo's capture harness to the VM and prove it landed.
#
# WHY THIS EXISTS
# The verification scripts run on the VM out of /tmp, but they are SOURCE in this
# repo (tools/).  Nothing kept the two in step, so a stale /tmp copy silently
# became the thing every verifier measured against.  That actually happened:
# verifier K ran a pre-v1.1.44 /tmp/hovertest2.sh whose sidebar-row coordinate
# (150,360) hovers the Trash row and whose "+" coordinate (1470,36) lands in the
# 1-px gap between the + and sign-out circles - so it reported two "faults" in
# the committed harness that do not exist.  Measured with the repo's own file
# pushed fresh: the Archive row scores 1.389/2.596 (the Trash row 1.736/4.664),
# and the "+" hover really does paint #aecbfa -> #bcdbff with the glyph going
# #0b326e -> #0c3677.
#
# Run this before ANY verification loop, and after any VM reboot (the VM's /tmp
# is wiped on reboot, which also destroys every capture and reference).

$ErrorActionPreference = "Stop"
$key = "$HOME\.ssh\hs01_windows_key"
$host = "hs01@192.168.1.12"

$files = @(
    "tools/gcmp.py",
    "tools/webhover.py",
    "tools/weblogincap.py",
    "tools/webcap_editor2.py",
    "tools/login3x.sh",
    "tools/views.sh",
    "tools/states2.sh",
    "tools/hovertest2.sh",
    "tools/verG_loop.sh",
    "tools/hoverparity.sh",
    "tools/hovertest2.sh",
    "tools/launch_clean.py"
)

foreach ($f in $files) {
    if (-not (Test-Path $f)) { Write-Warning "missing $f - skipped"; continue }
    $name = Split-Path $f -Leaf
    scp -i $key $f "${host}:/tmp/$name" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "scp failed for $f" }
}

# prove the copies match, by hash, on both sides
Write-Host ""
Write-Host "harness pushed to /tmp on $host - verifying by md5"
foreach ($f in $files) {
    if (-not (Test-Path $f)) { continue }
    $name = Split-Path $f -Leaf
    $local = (Get-FileHash $f -Algorithm MD5).Hash.ToLower()
    $remote = (ssh -i $key $host "md5sum /tmp/$name 2>/dev/null" ) -split " " | Select-Object -First 1
    $remote = "$remote".Trim().ToLower()
    $ok = if ($local -eq $remote) { "OK " } else { "DIFF" }
    Write-Host ("  {0} {1,-24} local {2}  remote {3}" -f $ok, $name, $local, $remote)
}
Write-Host ""
Write-Host "SYNC-HARNESS-DONE"